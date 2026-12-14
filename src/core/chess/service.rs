// [LAYER: CORE]
//! Authoritative Pooled Chess ELO & Online Automated Matchmaking Arena Service.
//!
//! ## Formal Concurrency & State Guarantees
//! - **I1 (Single Active Match)**: Enforced atomically by `ArenaCoordinator`.
//! - **I2 (Mutual Exclusion)**: Every `account_id` belongs to at most one of
//!   `{ActiveMatch, Queued, OpenChallenge}` atomically.
//! - **I3 (Strict Lock Ordering / Deadlock Freedom)**: At most ONE `match_locks` stripe
//!   (Level 1) is ever held per thread, and `coordinator` (Level 2) is strictly a leaf lock
//!   never calling ledger I/O or acquiring `match_locks`.
//! - **I4 (Unified Timeout & Idempotent Settlement)**: First-move 30s auto-abort and live
//!   clock expiry are adjudicated uniformly across all match endpoints, with crash-safe
//!   per-side `history_id` deduplication in Glicko-2 settlement.

use std::sync::{Arc, Mutex};

use tokio::sync::broadcast;
use uuid::Uuid;

use crate::core::chess::coordinator::{ArenaCoordinator, EnqueueOutcome, HeartbeatOutcome};
use crate::core::chess::settlement::{build_match_view, load_or_default_rating};
use crate::core::chess::types::{
    now_ms_utc, ChessMatchView, ChessQueueStatusView, CHALLENGE_TTL_MS, MAX_RATING_DELTA_BOUND,
    MIN_RATING_DELTA_BOUND,
};
use crate::domain::{
    apply_inactivity_decay, preview_stakes, resolve_time_control, ChessArenaEvent,
    ChessChallengeRecord, ChessColor, ChessMatchRecord, ChessMatchStatus, ChessPlayerRating,
    ChessPool, ChessQueueTicket, ChessStakesPreview, ChessTimeControl, CreateChessChallengeRequest,
    Glicko2Rating, IReleaseLedger, JoinChessQueueRequest, StudioError, DEFAULT_INITIAL_FEN,
};
use crate::plumbing::StripedLocks;

#[derive(Clone)]
pub struct ChessArenaService {
    pub(crate) ledger: Arc<dyn IReleaseLedger>,
    pub(crate) coordinator: Arc<Mutex<ArenaCoordinator>>,
    pub(crate) match_locks: Arc<StripedLocks<32>>,
    event_tx: broadcast::Sender<ChessArenaEvent>,
}

impl ChessArenaService {
    pub fn new(ledger: Arc<dyn IReleaseLedger>) -> Self {
        let (event_tx, _) = broadcast::channel(512);
        let mut coord = ArenaCoordinator::new();
        let existing = ledger.list_chess_matches(None, None, 500);
        coord.hydrate_active_matches(&existing);
        Self {
            ledger,
            coordinator: Arc::new(Mutex::new(coord)),
            match_locks: Arc::new(StripedLocks::new()),
            event_tx,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ChessArenaEvent> {
        self.event_tx.subscribe()
    }

    /// Exposes formal invariant verification (I1 & I2) for acceptance and stress tests.
    pub fn verify_coordinator_invariants(&self) -> Result<(), String> {
        let coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
        coord.assert_invariants()
    }

    pub(crate) fn emit_event(
        &self,
        event_type: &str,
        match_id: Option<&str>,
        account_id: Option<&str>,
        pool: Option<ChessPool>,
        payload: serde_json::Value,
    ) {
        let _ = self.event_tx.send(ChessArenaEvent {
            event_type: event_type.to_string(),
            match_id: match_id.map(str::to_string),
            account_id: account_id.map(str::to_string),
            pool,
            server_now_ms: now_ms_utc(),
            payload,
        });
    }

    /// Checks whether `account_id` has a live active match, settling expired clocks if needed.
    /// Must NEVER be called while holding `match_locks` or `coordinator`.
    pub(crate) fn ensure_active_match(
        &self,
        account_id: &str,
        now_ms: u64,
    ) -> Result<Option<ChessMatchRecord>, StudioError> {
        let candidate_id = {
            let coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
            coord.active_match_id(account_id)
        };
        let (match_id, from_fallback) = match candidate_id {
            Some(id) => (id, false),
            None => match self
                .ledger
                .list_chess_matches(Some(account_id), None, 20)
                .into_iter()
                .find(|m| m.status == ChessMatchStatus::Active)
            {
                Some(m) => (m.match_id, true),
                None => return Ok(None),
            },
        };

        let settled = self.settle_clock_if_expired(&match_id, now_ms)?;
        if settled.status == ChessMatchStatus::Active {
            if from_fallback {
                let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
                coord.hydrate_active_matches(std::slice::from_ref(&settled));
            }
            Ok(Some(settled))
        } else {
            Ok(None)
        }
    }

    pub(crate) fn release_coordinator_reservation(
        &self,
        match_id: &str,
        white_id: &str,
        black_id: &str,
    ) {
        let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
        coord.release_match(match_id, white_id, black_id);
    }

    pub(crate) fn count_queued_in_pool(&self, pool: ChessPool, now_ms: u64) -> usize {
        let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
        coord.count_queued_in_pool(pool, now_ms)
    }

    /// Enqueues an authenticated player into a pooled time control and atomically attempts pairing.
    pub fn join_queue(
        &self,
        account_id: &str,
        display_name: &str,
        req: JoinChessQueueRequest,
    ) -> Result<ChessQueueStatusView, StudioError> {
        let now_ms = now_ms_utc();
        let pool_hint = req.pool.as_deref().and_then(ChessPool::parse);
        let tc = resolve_time_control(req.time_control.as_deref(), pool_hint).ok_or_else(|| {
            StudioError::BadRequest(
                "unsupported time_control (use bullet_1_0, bullet_2_1, blitz_3_0, blitz_3_2, blitz_5_0, rapid_10_0, rapid_15_10)".to_string(),
            )
        })?;
        if let Some(expected_pool) = pool_hint {
            if tc.pool != expected_pool {
                return Err(StudioError::BadRequest(format!(
                    "time_control '{}' belongs to pool '{}', not '{}'",
                    tc.id,
                    tc.pool.as_str(),
                    expected_pool.as_str()
                )));
            }
        }

        if let Some(active) = self.ensure_active_match(account_id, now_ms)? {
            let view = build_match_view(active, now_ms, Some(account_id));
            return Ok(ChessQueueStatusView {
                state: "matched".to_string(),
                server_now_ms: now_ms,
                ticket: None,
                wait_ms: 0,
                current_rating_window: None,
                pool_queued_players: self.count_queued_in_pool(tc.pool, now_ms),
                active_match: Some(view),
            });
        }

        let player_rating =
            load_or_default_rating(&self.ledger, account_id, display_name, tc.pool, now_ms);
        let min_delta = req
            .min_rating_delta
            .unwrap_or(100)
            .clamp(MIN_RATING_DELTA_BOUND, MAX_RATING_DELTA_BOUND);
        let max_delta = req
            .max_rating_delta
            .unwrap_or(600)
            .clamp(min_delta, MAX_RATING_DELTA_BOUND);

        let ticket = ChessQueueTicket {
            ticket_id: format!("q_{}", Uuid::new_v4().simple()),
            account_id: account_id.to_string(),
            display_name: player_rating.display_name.clone(),
            pool: tc.pool,
            time_control_id: tc.id.to_string(),
            rating: player_rating.rating,
            rd: player_rating.rd,
            min_rating_delta: min_delta,
            max_rating_delta: max_delta,
            color_balance: player_rating.color_balance,
            last_opponent_id: player_rating.last_opponent_id.clone(),
            enqueued_at_ms: now_ms,
            last_heartbeat_ms: now_ms,
        };

        let outcome = {
            let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
            coord.enqueue_and_try_pair(ticket, tc, now_ms)?
        };

        match outcome {
            EnqueueOutcome::AlreadyActive(existing_id) => {
                let view = self.get_match(&existing_id, Some(account_id))?;
                Ok(ChessQueueStatusView {
                    state: "matched".to_string(),
                    server_now_ms: now_ms,
                    ticket: None,
                    wait_ms: 0,
                    current_rating_window: None,
                    pool_queued_players: self.count_queued_in_pool(tc.pool, now_ms),
                    active_match: Some(view),
                })
            }
            EnqueueOutcome::Paired(paired) => {
                let match_rec = self.persist_match_from_tickets(
                    paired.match_id,
                    paired.a,
                    paired.b,
                    paired.tc,
                    now_ms,
                )?;
                let view = build_match_view(match_rec, now_ms, Some(account_id));
                Ok(ChessQueueStatusView {
                    state: "matched".to_string(),
                    server_now_ms: now_ms,
                    ticket: None,
                    wait_ms: 0,
                    current_rating_window: None,
                    pool_queued_players: paired.pool_queued,
                    active_match: Some(view),
                })
            }
            EnqueueOutcome::Queued {
                ticket,
                pool_queued,
            } => {
                self.emit_event(
                    "queue_updated",
                    None,
                    Some(account_id),
                    Some(tc.pool),
                    serde_json::json!({
                        "pool": tc.pool,
                        "time_control_id": tc.id,
                        "queued_players": pool_queued,
                    }),
                );
                Ok(ChessQueueStatusView {
                    state: "queued".to_string(),
                    server_now_ms: now_ms,
                    ticket: Some(*ticket),
                    wait_ms: 0,
                    current_rating_window: Some(min_delta),
                    pool_queued_players: pool_queued,
                    active_match: None,
                })
            }
        }
    }

    /// Heartbeats a waiting queue ticket, re-runs expanding-window matchmaking, or returns an active match.
    pub fn poll_queue_status(&self, account_id: &str) -> Result<ChessQueueStatusView, StudioError> {
        let now_ms = now_ms_utc();

        if let Some(active) = self.ensure_active_match(account_id, now_ms)? {
            let pool = active.pool;
            let view = build_match_view(active, now_ms, Some(account_id));
            return Ok(ChessQueueStatusView {
                state: "matched".to_string(),
                server_now_ms: now_ms,
                ticket: None,
                wait_ms: 0,
                current_rating_window: None,
                pool_queued_players: self.count_queued_in_pool(pool, now_ms),
                active_match: Some(view),
            });
        }

        let outcome = {
            let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
            coord.heartbeat_and_try_pair(account_id, now_ms)
        };

        match outcome {
            HeartbeatOutcome::AlreadyActive(existing_id) => {
                let view = self.get_match(&existing_id, Some(account_id))?;
                let pool = view.record.pool;
                Ok(ChessQueueStatusView {
                    state: "matched".to_string(),
                    server_now_ms: now_ms,
                    ticket: None,
                    wait_ms: 0,
                    current_rating_window: None,
                    pool_queued_players: self.count_queued_in_pool(pool, now_ms),
                    active_match: Some(view),
                })
            }
            HeartbeatOutcome::Paired(paired) => {
                let match_rec = self.persist_match_from_tickets(
                    paired.match_id,
                    paired.a,
                    paired.b,
                    paired.tc,
                    now_ms,
                )?;
                let view = build_match_view(match_rec, now_ms, Some(account_id));
                Ok(ChessQueueStatusView {
                    state: "matched".to_string(),
                    server_now_ms: now_ms,
                    ticket: None,
                    wait_ms: 0,
                    current_rating_window: None,
                    pool_queued_players: paired.pool_queued,
                    active_match: Some(view),
                })
            }
            HeartbeatOutcome::Queued {
                ticket,
                pool_queued,
            } => {
                let wait_ms = now_ms.saturating_sub(ticket.enqueued_at_ms);
                let win = ArenaCoordinator::effective_tolerance(&ticket, now_ms);
                Ok(ChessQueueStatusView {
                    state: "queued".to_string(),
                    server_now_ms: now_ms,
                    ticket: Some(*ticket),
                    wait_ms,
                    current_rating_window: Some(win),
                    pool_queued_players: pool_queued,
                    active_match: None,
                })
            }
            HeartbeatOutcome::Idle => Ok(ChessQueueStatusView {
                state: "idle".to_string(),
                server_now_ms: now_ms,
                ticket: None,
                wait_ms: 0,
                current_rating_window: None,
                pool_queued_players: 0,
                active_match: None,
            }),
        }
    }

    pub fn cancel_queue(&self, account_id: &str) -> bool {
        let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
        coord.cancel_queue(account_id)
    }

    fn generate_invite_code() -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
        let bytes = *Uuid::new_v4().as_bytes();
        (0..6)
            .map(|i| ALPHABET[(bytes[i] as usize) % ALPHABET.len()] as char)
            .collect()
    }

    /// Creates a shareable 6-character direct friend-challenge invite code.
    pub fn create_challenge(
        &self,
        account_id: &str,
        display_name: &str,
        req: CreateChessChallengeRequest,
    ) -> Result<ChessChallengeRecord, StudioError> {
        let now_ms = now_ms_utc();
        let pool_hint = req.pool.as_deref().and_then(ChessPool::parse);
        let tc = resolve_time_control(req.time_control.as_deref(), pool_hint).ok_or_else(|| {
            StudioError::BadRequest("unsupported time_control for challenge".to_string())
        })?;
        if let Some(expected_pool) = pool_hint {
            if tc.pool != expected_pool {
                return Err(StudioError::BadRequest(format!(
                    "time_control '{}' belongs to pool '{}', not '{}'",
                    tc.id,
                    tc.pool.as_str(),
                    expected_pool.as_str()
                )));
            }
        }
        if self.ensure_active_match(account_id, now_ms)?.is_some() {
            return Err(StudioError::Conflict(
                "finish or abort your active match before creating a new challenge".to_string(),
            ));
        }

        let rating =
            load_or_default_rating(&self.ledger, account_id, display_name, tc.pool, now_ms);
        let record = ChessChallengeRecord {
            code: Self::generate_invite_code(),
            creator_account_id: account_id.to_string(),
            creator_name: rating.display_name.clone(),
            creator_rating: rating.display_rating(),
            pool: tc.pool,
            time_control_id: tc.id.to_string(),
            time_control_label: tc.label.to_string(),
            rated: req.rated,
            preferred_color: req.preferred_color,
            created_at_ms: now_ms,
            expires_at_ms: now_ms.saturating_add(CHALLENGE_TTL_MS),
        };
        let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
        coord.create_challenge(record, now_ms)
    }

    /// Atomically accepts a friend's invite code and spawns the head-to-head match.
    pub fn accept_challenge(
        &self,
        raw_code: &str,
        account_id: &str,
        display_name: &str,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let code = raw_code.trim().to_ascii_uppercase();
        if code.len() < 4 || code.len() > 16 {
            return Err(StudioError::BadRequest(
                "invalid challenge invite code".to_string(),
            ));
        }
        if self.ensure_active_match(account_id, now_ms)?.is_some() {
            return Err(StudioError::Conflict(
                "you already have an active match in progress".to_string(),
            ));
        }

        let creator_hint = {
            let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
            coord.peek_challenge_creator(&code, now_ms)
        };
        if let Some(creator_id) = creator_hint {
            let _ = self.ensure_active_match(&creator_id, now_ms)?;
        }

        let (challenge, match_id) = {
            let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
            coord.accept_challenge_and_reserve(&code, account_id, now_ms)?
        };

        let tc = match resolve_time_control(Some(&challenge.time_control_id), Some(challenge.pool))
        {
            Some(tc) => tc,
            None => {
                self.release_coordinator_reservation(
                    &match_id,
                    &challenge.creator_account_id,
                    account_id,
                );
                return Err(StudioError::Internal(
                    "unknown challenge time control".to_string(),
                ));
            }
        };
        let creator_r = load_or_default_rating(
            &self.ledger,
            &challenge.creator_account_id,
            &challenge.creator_name,
            tc.pool,
            now_ms,
        );
        let acceptor_r =
            load_or_default_rating(&self.ledger, account_id, display_name, tc.pool, now_ms);

        let (white_r, black_r) = match challenge.preferred_color {
            Some(ChessColor::White) => (creator_r, acceptor_r),
            Some(ChessColor::Black) => (acceptor_r, creator_r),
            None => {
                if creator_r.color_balance <= acceptor_r.color_balance {
                    (creator_r, acceptor_r)
                } else {
                    (acceptor_r, creator_r)
                }
            }
        };

        let created =
            self.persist_reserved_match(match_id, white_r, black_r, tc, challenge.rated, now_ms)?;
        Ok(build_match_view(created, now_ms, Some(account_id)))
    }

    pub fn cancel_challenge(&self, raw_code: &str, account_id: &str) -> bool {
        let code = raw_code.trim().to_ascii_uppercase();
        let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
        coord.cancel_challenge(&code, account_id)
    }

    fn persist_match_from_tickets(
        &self,
        match_id: String,
        a: ChessQueueTicket,
        b: ChessQueueTicket,
        tc: ChessTimeControl,
        now_ms: u64,
    ) -> Result<ChessMatchRecord, StudioError> {
        let (white_t, black_t) = if a.color_balance < b.color_balance
            || (a.color_balance == b.color_balance && a.enqueued_at_ms <= b.enqueued_at_ms)
        {
            (a, b)
        } else {
            (b, a)
        };
        let white_r = load_or_default_rating(
            &self.ledger,
            &white_t.account_id,
            &white_t.display_name,
            tc.pool,
            now_ms,
        );
        let black_r = load_or_default_rating(
            &self.ledger,
            &black_t.account_id,
            &black_t.display_name,
            tc.pool,
            now_ms,
        );
        self.persist_reserved_match(match_id, white_r, black_r, tc, true, now_ms)
    }

    pub(crate) fn persist_reserved_match(
        &self,
        match_id: String,
        white_r: ChessPlayerRating,
        black_r: ChessPlayerRating,
        tc: ChessTimeControl,
        rated: bool,
        now_ms: u64,
    ) -> Result<ChessMatchRecord, StudioError> {
        let w_g = apply_inactivity_decay(
            Glicko2Rating::from(&white_r),
            white_r.last_match_at_ms,
            now_ms,
        );
        let b_g = apply_inactivity_decay(
            Glicko2Rating::from(&black_r),
            black_r.last_match_at_ms,
            now_ms,
        );
        let zero_stakes = ChessStakesPreview {
            win_delta: 0,
            draw_delta: 0,
            loss_delta: 0,
        };
        let white_stakes = if rated {
            preview_stakes(w_g, b_g)
        } else {
            zero_stakes
        };
        let black_stakes = if rated {
            preview_stakes(b_g, w_g)
        } else {
            zero_stakes
        };

        let record = ChessMatchRecord {
            match_id: match_id.clone(),
            pool: tc.pool,
            time_control_id: tc.id.to_string(),
            time_control_label: tc.label.to_string(),
            initial_ms: tc.initial_ms,
            increment_ms: tc.increment_ms,
            rated,
            white_account_id: white_r.account_id.clone(),
            black_account_id: black_r.account_id.clone(),
            white_name: white_r.display_name.clone(),
            black_name: black_r.display_name.clone(),
            white_rating_before: white_r.display_rating(),
            black_rating_before: black_r.display_rating(),
            white_rd_before: w_g.rd,
            black_rd_before: b_g.rd,
            white_provisional: white_r.is_provisional(),
            black_provisional: black_r.is_provisional(),
            white_rating_after: None,
            black_rating_after: None,
            white_delta: None,
            black_delta: None,
            white_stakes,
            black_stakes,
            status: ChessMatchStatus::Active,
            outcome: None,
            winner: None,
            termination: None,
            initial_fen: DEFAULT_INITIAL_FEN.to_string(),
            current_fen: DEFAULT_INITIAL_FEN.to_string(),
            turn: ChessColor::White,
            moves: Vec::new(),
            white_remaining_ms: tc.initial_ms,
            black_remaining_ms: tc.initial_ms,
            last_move_at_ms: now_ms,
            draw_offered_by: None,
            rematch_offered_by: None,
            rematch_match_id: None,
            rated_applied: false,
            created_at_ms: now_ms,
            finished_at_ms: None,
        };

        if let Err(err) = self.ledger.save_chess_match(record.clone()) {
            self.release_coordinator_reservation(
                &match_id,
                &white_r.account_id,
                &black_r.account_id,
            );
            return Err(err);
        }

        self.emit_event(
            "match_found",
            Some(&record.match_id),
            None,
            Some(record.pool),
            serde_json::json!({
                "match_id": record.match_id,
                "white_account_id": record.white_account_id,
                "black_account_id": record.black_account_id,
                "pool": record.pool,
                "time_control_id": record.time_control_id,
            }),
        );
        Ok(record)
    }
}
