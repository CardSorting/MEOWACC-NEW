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

use std::cmp::Ordering;
use std::sync::{Arc, Mutex};

use tokio::sync::broadcast;
use uuid::Uuid;

use crate::core::chess::coordinator::{ArenaCoordinator, EnqueueOutcome, HeartbeatOutcome};
use crate::core::chess::settlement::{
    apply_idempotent_glicko2_settlement, build_match_view, compare_leaderboard_order,
    compute_live_clocks, compute_move_clocks_with_grace, evaluate_active_timeout,
    load_or_default_rating, render_pgn_document,
};
use crate::core::chess::types::{
    now_ms_utc, ChessArenaOverview, ChessMatchView, ChessPlayerProfileView,
    ChessPoolRatingSnapshot, ChessQueueStatusView, CHALLENGE_TTL_MS, FIRST_MOVE_ABORT_GRACE_MS,
    MAX_RATING_DELTA_BOUND, MIN_RATING_DELTA_BOUND,
};
use crate::domain::{
    apply_inactivity_decay, preview_stakes, resolve_time_control, ChessArenaEvent,
    ChessChallengeRecord, ChessColor, ChessLeaderboardEntry, ChessLeagueTier, ChessMatchRecord,
    ChessMatchStatus, ChessMoveEntry, ChessOutcome, ChessPlayerRating, ChessPool, ChessPoolSummary,
    ChessPosition, ChessQueueTicket, ChessStakesPreview, ChessTermination, ChessTimeControl,
    CreateChessChallengeRequest, Glicko2Rating, IReleaseLedger, JoinChessQueueRequest,
    PositionStatus, StudioError, CHESS_ARENA_SCHEMA_V1, CHESS_TIME_CONTROLS, DEFAULT_INITIAL_FEN,
    DEFAULT_RATING,
};
use crate::plumbing::StripedLocks;

#[derive(Clone)]
pub struct ChessArenaService {
    ledger: Arc<dyn IReleaseLedger>,
    coordinator: Arc<Mutex<ArenaCoordinator>>,
    match_locks: Arc<StripedLocks<32>>,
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

    fn emit_event(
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
    fn ensure_active_match(
        &self,
        account_id: &str,
        now_ms: u64,
    ) -> Result<Option<ChessMatchRecord>, StudioError> {
        let candidate_id = {
            let coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
            coord.active_match_id(account_id)
        };
        let match_id = match candidate_id {
            Some(id) => id,
            None => {
                // Fallback reconciliation for any active match written to ledger out-of-band.
                match self
                    .ledger
                    .list_chess_matches(Some(account_id), None, 20)
                    .into_iter()
                    .find(|m| m.status == ChessMatchStatus::Active)
                {
                    Some(m) => m.match_id,
                    None => return Ok(None),
                }
            }
        };

        let settled = self.settle_clock_if_expired(&match_id, now_ms)?;
        if settled.status == ChessMatchStatus::Active {
            Ok(Some(settled))
        } else {
            Ok(None)
        }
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

        // Pre-settle any expired active match held by the challenge creator outside coordinator lock.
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

    fn release_coordinator_reservation(&self, match_id: &str, white_id: &str, black_id: &str) {
        let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
        coord.release_match(match_id, white_id, black_id);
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

    fn persist_reserved_match(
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

    pub fn get_match(
        &self,
        match_id: &str,
        viewer_account_id: Option<&str>,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let settled = self.settle_clock_if_expired(match_id, now_ms)?;
        Ok(build_match_view(settled, now_ms, viewer_account_id))
    }

    pub fn export_match_pgn(&self, match_id: &str) -> Result<String, StudioError> {
        let now_ms = now_ms_utc();
        let rec = self.settle_clock_if_expired(match_id, now_ms)?;
        Ok(render_pgn_document(&rec))
    }

    fn settle_clock_if_expired(
        &self,
        match_id: &str,
        now_ms: u64,
    ) -> Result<ChessMatchRecord, StudioError> {
        let _guard = self.match_locks.lock_key(match_id);
        let mut record = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        if record.status != ChessMatchStatus::Active {
            self.release_coordinator_reservation(
                &record.match_id,
                &record.white_account_id,
                &record.black_account_id,
            );
            return Ok(record);
        }
        let _ = self.check_and_settle_timeout_locked(&mut record, now_ms, false)?;
        Ok(record)
    }

    fn check_and_settle_timeout_locked(
        &self,
        record: &mut ChessMatchRecord,
        now_ms: u64,
        with_move_lag_grace: bool,
    ) -> Result<bool, StudioError> {
        if let Some((outcome, termination, eff_w, eff_b)) =
            evaluate_active_timeout(record, now_ms, with_move_lag_grace)
        {
            record.white_remaining_ms = eff_w;
            record.black_remaining_ms = eff_b;
            self.finalize_match_locked(record, outcome, termination, now_ms)?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Server-authoritative move execution with strict turn ownership, FIDE legality validation,
    /// unified timeout adjudication, increment application, and idempotent Glicko-2 settlement.
    pub fn submit_move(
        &self,
        match_id: &str,
        account_id: &str,
        uci: &str,
        claim_draw: bool,
        expected_ply: Option<u32>,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let _guard = self.match_locks.lock_key(match_id);

        let mut record = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        if record.status != ChessMatchStatus::Active {
            return Err(StudioError::Conflict(
                "match has already finished".to_string(),
            ));
        }

        let caller_color = self.resolve_participant_color(&record, account_id)?;
        if let Some(exp) = expected_ply {
            if exp != record.moves.len() as u32 {
                return Err(StudioError::Conflict(format!(
                    "stale move ply: expected {}, server is at {}",
                    exp,
                    record.moves.len()
                )));
            }
        }
        if caller_color != record.turn {
            return Err(StudioError::Conflict("it is not your turn".to_string()));
        }

        // Unified timeout enforcement (covers BOTH 30s first-move auto-abort AND live clock flag).
        if self.check_and_settle_timeout_locked(&mut record, now_ms, true)? {
            return Ok(build_match_view(record, now_ms, Some(account_id)));
        }

        let (eff_w, eff_b) = compute_move_clocks_with_grace(&record, now_ms);
        let prior_uci: Vec<String> = record.moves.iter().map(|m| m.uci.clone()).collect();
        let mut pos = ChessPosition::replay_uci(&record.initial_fen, &prior_uci)
            .map_err(|e| StudioError::Internal(format!("corrupt match replay: {e}")))?;

        let (canonical_uci, san) = pos.apply_uci(uci).map_err(StudioError::BadRequest)?;

        let (mut next_w, mut next_b) = (eff_w, eff_b);
        if record.moves.len() >= 2 {
            match caller_color {
                ChessColor::White => next_w = next_w.saturating_add(record.increment_ms),
                ChessColor::Black => next_b = next_b.saturating_add(record.increment_ms),
            }
        }
        record.white_remaining_ms = next_w;
        record.black_remaining_ms = next_b;
        record.last_move_at_ms = now_ms;
        record.current_fen = pos.to_fen();
        record.turn = pos.turn;
        record.draw_offered_by = None;

        let ply = (record.moves.len() as u32) + 1;
        record.moves.push(ChessMoveEntry {
            ply,
            uci: canonical_uci.clone(),
            san: san.clone(),
            fen_after: record.current_fen.clone(),
            played_by: caller_color,
            played_at_ms: now_ms,
            white_remaining_ms: next_w,
            black_remaining_ms: next_b,
        });

        match pos.evaluate_status() {
            PositionStatus::Finished {
                outcome,
                termination,
            } => {
                self.finalize_match_locked(&mut record, outcome, termination, now_ms)?;
            }
            _ if claim_draw && pos.can_claim_draw() => {
                let term = if pos.halfmove_clock >= 100 {
                    ChessTermination::FiftyMoveRule
                } else {
                    ChessTermination::ThreefoldRepetition
                };
                self.finalize_match_locked(&mut record, ChessOutcome::Draw, term, now_ms)?;
            }
            _ => {
                self.ledger.save_chess_match(record.clone())?;
                self.emit_event(
                    "move_played",
                    Some(&record.match_id),
                    None,
                    Some(record.pool),
                    serde_json::json!({
                        "match_id": record.match_id,
                        "ply": ply,
                        "uci": canonical_uci,
                        "san": san,
                        "turn": record.turn,
                        "white_remaining_ms": next_w,
                        "black_remaining_ms": next_b,
                    }),
                );
            }
        }

        Ok(build_match_view(record, now_ms, Some(account_id)))
    }

    pub fn resign_match(
        &self,
        match_id: &str,
        account_id: &str,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let _guard = self.match_locks.lock_key(match_id);
        let mut record = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        if record.status != ChessMatchStatus::Active {
            return Ok(build_match_view(record, now_ms, Some(account_id)));
        }
        let caller = self.resolve_participant_color(&record, account_id)?;
        if self.check_and_settle_timeout_locked(&mut record, now_ms, false)? {
            return Ok(build_match_view(record, now_ms, Some(account_id)));
        }

        let (eff_w, eff_b) = compute_live_clocks(&record, now_ms);
        record.white_remaining_ms = eff_w;
        record.black_remaining_ms = eff_b;

        if record.moves.len() < 2 {
            self.finalize_match_locked(
                &mut record,
                ChessOutcome::Aborted,
                ChessTermination::Aborted,
                now_ms,
            )?;
        } else {
            let outcome = match caller.opposite() {
                ChessColor::White => ChessOutcome::WhiteWin,
                ChessColor::Black => ChessOutcome::BlackWin,
            };
            self.finalize_match_locked(
                &mut record,
                outcome,
                ChessTermination::Resignation,
                now_ms,
            )?;
        }
        Ok(build_match_view(record, now_ms, Some(account_id)))
    }

    pub fn abort_match(
        &self,
        match_id: &str,
        account_id: &str,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let _guard = self.match_locks.lock_key(match_id);
        let mut record = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        let _ = self.resolve_participant_color(&record, account_id)?;
        if record.status != ChessMatchStatus::Active {
            return Ok(build_match_view(record, now_ms, Some(account_id)));
        }
        if record.moves.len() >= 2 {
            return Err(StudioError::Conflict(
                "cannot abort after both players have moved; resign or offer draw instead"
                    .to_string(),
            ));
        }
        self.finalize_match_locked(
            &mut record,
            ChessOutcome::Aborted,
            ChessTermination::Aborted,
            now_ms,
        )?;
        Ok(build_match_view(record, now_ms, Some(account_id)))
    }

    pub fn offer_draw(
        &self,
        match_id: &str,
        account_id: &str,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let _guard = self.match_locks.lock_key(match_id);
        let mut record = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        if record.status != ChessMatchStatus::Active {
            return Err(StudioError::Conflict(
                "match has already finished".to_string(),
            ));
        }
        let caller = self.resolve_participant_color(&record, account_id)?;
        if self.check_and_settle_timeout_locked(&mut record, now_ms, false)? {
            return Ok(build_match_view(record, now_ms, Some(account_id)));
        }

        let uci_moves: Vec<String> = record.moves.iter().map(|m| m.uci.clone()).collect();
        if let Ok(pos) = ChessPosition::replay_uci(&record.initial_fen, &uci_moves) {
            if pos.can_claim_draw() {
                let term = if pos.halfmove_clock >= 100 {
                    ChessTermination::FiftyMoveRule
                } else {
                    ChessTermination::ThreefoldRepetition
                };
                self.finalize_match_locked(&mut record, ChessOutcome::Draw, term, now_ms)?;
                return Ok(build_match_view(record, now_ms, Some(account_id)));
            }
        }

        if record.draw_offered_by == Some(caller.opposite()) {
            self.finalize_match_locked(
                &mut record,
                ChessOutcome::Draw,
                ChessTermination::DrawAgreement,
                now_ms,
            )?;
            return Ok(build_match_view(record, now_ms, Some(account_id)));
        }

        record.draw_offered_by = Some(caller);
        self.ledger.save_chess_match(record.clone())?;
        self.emit_event(
            "draw_offered",
            Some(&record.match_id),
            None,
            Some(record.pool),
            serde_json::json!({ "match_id": record.match_id, "offered_by": caller }),
        );
        Ok(build_match_view(record, now_ms, Some(account_id)))
    }

    pub fn respond_draw(
        &self,
        match_id: &str,
        account_id: &str,
        accept: bool,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let _guard = self.match_locks.lock_key(match_id);
        let mut record = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        if record.status != ChessMatchStatus::Active {
            return Err(StudioError::Conflict(
                "match has already finished".to_string(),
            ));
        }
        let caller = self.resolve_participant_color(&record, account_id)?;
        if self.check_and_settle_timeout_locked(&mut record, now_ms, false)? {
            return Ok(build_match_view(record, now_ms, Some(account_id)));
        }
        if record.draw_offered_by != Some(caller.opposite()) {
            return Err(StudioError::Conflict(
                "no pending draw offer from opponent".to_string(),
            ));
        }

        if accept {
            self.finalize_match_locked(
                &mut record,
                ChessOutcome::Draw,
                ChessTermination::DrawAgreement,
                now_ms,
            )?;
        } else {
            record.draw_offered_by = None;
            self.ledger.save_chess_match(record.clone())?;
            self.emit_event(
                "draw_declined",
                Some(&record.match_id),
                None,
                Some(record.pool),
                serde_json::json!({ "match_id": record.match_id, "declined_by": caller }),
            );
        }
        Ok(build_match_view(record, now_ms, Some(account_id)))
    }

    pub fn claim_timeout(
        &self,
        match_id: &str,
        account_id: &str,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();
        let existing = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        let _ = self.resolve_participant_color(&existing, account_id)?;
        let settled = self.settle_clock_if_expired(match_id, now_ms)?;
        Ok(build_match_view(settled, now_ms, Some(account_id)))
    }

    /// Two-player rematch handshake on a completed match: swaps White/Black colors in the same pool.
    /// Strict I3 lock discipline: pre-settles any other active match for either player BEFORE
    /// acquiring `match_locks.lock_key(match_id)`, then reserves atomically via `coordinator`.
    pub fn request_rematch(
        &self,
        match_id: &str,
        account_id: &str,
    ) -> Result<ChessMatchView, StudioError> {
        let now_ms = now_ms_utc();

        // Phase 1 (unlocked): pre-settle any expired external active matches for both players
        // so we NEVER nest `match_locks` across two different match IDs (deadlock-free by construction).
        if let Some(preview) = self.ledger.get_chess_match(match_id) {
            if preview.status == ChessMatchStatus::Finished
                && preview
                    .rematch_offered_by
                    .as_deref()
                    .is_some_and(|o| o != account_id)
            {
                let _ = self.ensure_active_match(&preview.white_account_id, now_ms)?;
                let _ = self.ensure_active_match(&preview.black_account_id, now_ms)?;
            }
        }

        // Phase 2 (Level 1 lock on `match_id` only, strictly Level 1 -> Level 2 coordinator).
        let _guard = self.match_locks.lock_key(match_id);
        let mut record = self
            .ledger
            .get_chess_match(match_id)
            .ok_or_else(|| StudioError::NotFound(format!("chess match '{match_id}' not found")))?;
        let _ = self.resolve_participant_color(&record, account_id)?;
        if record.status != ChessMatchStatus::Finished {
            return Err(StudioError::Conflict(
                "rematch is only available after the match finishes".to_string(),
            ));
        }
        if let Some(ref existing_rematch_id) = record.rematch_match_id {
            if let Some(rematch) = self.ledger.get_chess_match(existing_rematch_id) {
                return Ok(build_match_view(rematch, now_ms, Some(account_id)));
            }
        }

        if let Some(ref offeror) = record.rematch_offered_by {
            if offeror != account_id {
                let tc = resolve_time_control(Some(&record.time_control_id), Some(record.pool))
                    .ok_or_else(|| {
                        StudioError::Internal("unknown match time control".to_string())
                    })?;

                let next_match_id = {
                    let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
                    coord.reserve_rematch(
                        &record.white_account_id,
                        &record.black_account_id,
                        now_ms,
                    )?
                };

                // Color swap: previous Black becomes new White.
                let new_white = load_or_default_rating(
                    &self.ledger,
                    &record.black_account_id,
                    &record.black_name,
                    record.pool,
                    now_ms,
                );
                let new_black = load_or_default_rating(
                    &self.ledger,
                    &record.white_account_id,
                    &record.white_name,
                    record.pool,
                    now_ms,
                );
                let next_match = self.persist_reserved_match(
                    next_match_id,
                    new_white,
                    new_black,
                    tc,
                    record.rated,
                    now_ms,
                )?;
                record.rematch_match_id = Some(next_match.match_id.clone());
                self.ledger.save_chess_match(record.clone())?;
                self.emit_event(
                    "rematch_started",
                    Some(&record.match_id),
                    None,
                    Some(record.pool),
                    serde_json::json!({
                        "previous_match_id": record.match_id,
                        "rematch_match_id": next_match.match_id,
                    }),
                );
                return Ok(build_match_view(next_match, now_ms, Some(account_id)));
            }
        }

        record.rematch_offered_by = Some(account_id.to_string());
        self.ledger.save_chess_match(record.clone())?;
        self.emit_event(
            "rematch_offered",
            Some(&record.match_id),
            Some(account_id),
            Some(record.pool),
            serde_json::json!({
                "match_id": record.match_id,
                "offered_by": account_id,
            }),
        );
        Ok(build_match_view(record, now_ms, Some(account_id)))
    }

    fn resolve_participant_color(
        &self,
        record: &ChessMatchRecord,
        account_id: &str,
    ) -> Result<ChessColor, StudioError> {
        if record.white_account_id == account_id {
            Ok(ChessColor::White)
        } else if record.black_account_id == account_id {
            Ok(ChessColor::Black)
        } else {
            Err(StudioError::Forbidden(
                "you are not a participant in this chess match".to_string(),
            ))
        }
    }

    fn finalize_match_locked(
        &self,
        record: &mut ChessMatchRecord,
        outcome: ChessOutcome,
        termination: ChessTermination,
        now_ms: u64,
    ) -> Result<(), StudioError> {
        if record.status == ChessMatchStatus::Finished && record.rated_applied {
            self.release_coordinator_reservation(
                &record.match_id,
                &record.white_account_id,
                &record.black_account_id,
            );
            return Ok(());
        }

        record.status = ChessMatchStatus::Finished;
        record.outcome = Some(outcome);
        record.winner = outcome.winner();
        record.termination = Some(termination);
        record.draw_offered_by = None;
        record.finished_at_ms = Some(now_ms);

        apply_idempotent_glicko2_settlement(&self.ledger, record, outcome, termination, now_ms)?;
        self.ledger.save_chess_match(record.clone())?;
        self.release_coordinator_reservation(
            &record.match_id,
            &record.white_account_id,
            &record.black_account_id,
        );

        self.emit_event(
            "match_finished",
            Some(&record.match_id),
            None,
            Some(record.pool),
            serde_json::json!({
                "match_id": record.match_id,
                "outcome": outcome,
                "termination": termination,
                "white_delta": record.white_delta,
                "black_delta": record.black_delta,
            }),
        );
        Ok(())
    }

    fn count_queued_in_pool(&self, pool: ChessPool, now_ms: u64) -> usize {
        let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
        coord.count_queued_in_pool(pool, now_ms)
    }

    pub fn get_leaderboard(
        &self,
        pool: ChessPool,
        include_provisional: bool,
        limit: usize,
    ) -> Vec<ChessLeaderboardEntry> {
        let mut rows: Vec<ChessPlayerRating> = self
            .ledger
            .list_chess_player_ratings(Some(pool))
            .into_iter()
            .filter(|r| r.games > 0 && (include_provisional || !r.is_provisional()))
            .collect();

        rows.sort_by(compare_leaderboard_order);

        rows.into_iter()
            .take(limit.clamp(1, 200))
            .enumerate()
            .map(|(i, r)| {
                let league = r.league();
                ChessLeaderboardEntry {
                    rank: i + 1,
                    account_id: r.account_id.clone(),
                    display_name: r.display_name.clone(),
                    pool: r.pool,
                    rating: r.display_rating(),
                    rd: r.rd.round() as i32,
                    provisional: r.is_provisional(),
                    league,
                    league_label: league.label().to_string(),
                    peak_rating: r.peak_rating.round() as i32,
                    games: r.games,
                    wins: r.wins,
                    draws: r.draws,
                    losses: r.losses,
                    win_rate_pct: (r.win_rate_pct() * 10.0).round() / 10.0,
                    streak: r.streak,
                    best_streak: r.best_streak,
                    last_match_at_ms: r.last_match_at_ms,
                }
            })
            .collect()
    }

    pub fn get_arena_overview(&self) -> ChessArenaOverview {
        let now_ms = now_ms_utc();
        let all_matches = self.ledger.list_chess_matches(None, None, 200);

        let pools = ChessPool::ALL
            .into_iter()
            .map(|pool| {
                let ratings: Vec<ChessPlayerRating> = self
                    .ledger
                    .list_chess_player_ratings(Some(pool))
                    .into_iter()
                    .filter(|r| r.games > 0)
                    .collect();
                let ranked_players = ratings.len();
                let average_rating = if ranked_players == 0 {
                    DEFAULT_RATING as i32
                } else {
                    (ratings.iter().map(|r| r.rating).sum::<f64>() / ranked_players as f64).round()
                        as i32
                };
                let top_rating = ratings.iter().map(ChessPlayerRating::display_rating).max();
                let active_matches = all_matches
                    .iter()
                    .filter(|m| {
                        if m.pool != pool || m.status != ChessMatchStatus::Active {
                            return false;
                        }
                        if m.moves.len() < 2 {
                            return now_ms.saturating_sub(m.last_move_at_ms)
                                < FIRST_MOVE_ABORT_GRACE_MS;
                        }
                        let (eff_w, eff_b) = compute_live_clocks(m, now_ms);
                        eff_w > 0 && eff_b > 0
                    })
                    .count();
                let completed_matches = all_matches
                    .iter()
                    .filter(|m| m.pool == pool && m.status == ChessMatchStatus::Finished)
                    .count();

                ChessPoolSummary {
                    pool,
                    label: pool.label().to_string(),
                    queued_players: self.count_queued_in_pool(pool, now_ms),
                    active_matches,
                    ranked_players,
                    completed_matches,
                    average_rating,
                    top_rating,
                }
            })
            .collect();

        let recent_matches: Vec<ChessMatchRecord> = all_matches
            .into_iter()
            .filter(|m| m.status == ChessMatchStatus::Finished)
            .take(20)
            .collect();

        ChessArenaOverview {
            schema: CHESS_ARENA_SCHEMA_V1.to_string(),
            server_now_ms: now_ms,
            time_controls: CHESS_TIME_CONTROLS.to_vec(),
            pools,
            recent_matches,
        }
    }

    pub fn get_player_profile(
        &self,
        account_id: &str,
        display_name: &str,
    ) -> Result<ChessPlayerProfileView, StudioError> {
        let now_ms = now_ms_utc();
        let mut pools = Vec::with_capacity(3);
        let mut total_games = 0u32;
        let mut total_wins = 0u32;
        let mut total_draws = 0u32;
        let mut total_losses = 0u32;
        let mut weighted_rating_sum = 0.0f64;
        let mut weight_sum = 0.0f64;

        for pool in ChessPool::ALL {
            let rec = load_or_default_rating(&self.ledger, account_id, display_name, pool, now_ms);
            let rank = if rec.games > 0 {
                // Uses identical `compare_leaderboard_order` total ordering so rank matches `/leaderboard` 100%.
                let better = self
                    .ledger
                    .list_chess_player_ratings(Some(pool))
                    .into_iter()
                    .filter(|r| {
                        r.games > 0
                            && r.account_id != account_id
                            && compare_leaderboard_order(r, &rec) == Ordering::Less
                    })
                    .count();
                Some(better + 1)
            } else {
                None
            };
            let league = rec.league();
            total_games = total_games.saturating_add(rec.games);
            total_wins = total_wins.saturating_add(rec.wins);
            total_draws = total_draws.saturating_add(rec.draws);
            total_losses = total_losses.saturating_add(rec.losses);
            if rec.games > 0 {
                let w = (rec.games as f64).sqrt();
                weighted_rating_sum += rec.rating * w;
                weight_sum += w;
            }
            pools.push(ChessPoolRatingSnapshot {
                pool,
                label: pool.label().to_string(),
                rating: rec.display_rating(),
                rd: rec.rd.round() as i32,
                provisional: rec.is_provisional(),
                league,
                league_label: league.label().to_string(),
                peak_rating: rec.peak_rating.round() as i32,
                games: rec.games,
                wins: rec.wins,
                draws: rec.draws,
                losses: rec.losses,
                win_rate_pct: (rec.win_rate_pct() * 10.0).round() / 10.0,
                streak: rec.streak,
                best_streak: rec.best_streak,
                rank,
            });
        }

        let overall_rating = if weight_sum > 0.0 {
            (weighted_rating_sum / weight_sum).round() as i32
        } else {
            DEFAULT_RATING as i32
        };
        let overall_league = ChessLeagueTier::from_rating(overall_rating as f64);

        let active_match = self
            .ensure_active_match(account_id, now_ms)?
            .map(|m| build_match_view(m, now_ms, Some(account_id)));

        let queue_status = self.poll_queue_status(account_id).ok();
        let queue = queue_status.filter(|q| q.state == "queued");
        let active_challenge = {
            let mut coord = self.coordinator.lock().unwrap_or_else(|p| p.into_inner());
            coord.active_challenge_for(account_id, now_ms)
        };
        let recent_history = self.ledger.list_chess_rating_history(account_id, None, 40);
        let recent_matches = self.ledger.list_chess_matches(Some(account_id), None, 20);

        Ok(ChessPlayerProfileView {
            account_id: account_id.to_string(),
            display_name: display_name.to_string(),
            overall_rating,
            overall_league,
            overall_league_label: overall_league.label().to_string(),
            total_games,
            total_wins,
            total_draws,
            total_losses,
            pools,
            active_match,
            queue,
            active_challenge,
            recent_history,
            recent_matches,
        })
    }
}
