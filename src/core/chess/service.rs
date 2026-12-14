// [LAYER: CORE]
//! Authoritative Pooled Chess ELO & Online Automated Matchmaking Arena Service.
//!
//! Guarantees:
//! - Server-authoritative FIDE move validation & live clock adjudication (never trusts client winner claims)
//! - Expanding-window automated matchmaking with anti-self-match, stale-ticket eviction, recent-opponent
//!   diversity scoring, and color-balance fairness
//! - Atomic, idempotent Mark Glickman Glicko-2 ELO settlement per competitive pool (`bullet`, `blitz`, `rapid`)
//! - Realtime SSE event broadcasting (`tokio::sync::broadcast`) alongside deterministic polling views.

use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::domain::{
    apply_inactivity_decay, preview_stakes, resolve_head_to_head_match, resolve_time_control,
    ChessArenaEvent, ChessChallengeRecord, ChessColor, ChessLeaderboardEntry, ChessLeagueTier,
    ChessMatchRecord, ChessMatchStatus, ChessMoveEntry, ChessOutcome, ChessPlayerRating, ChessPool,
    ChessPoolSummary, ChessPosition, ChessQueueTicket, ChessRatingHistoryEntry, ChessTermination,
    ChessTimeControl, CreateChessChallengeRequest, Glicko2Rating, IReleaseLedger,
    JoinChessQueueRequest, PositionStatus, StudioError, CHESS_TIME_CONTROLS, DEFAULT_INITIAL_FEN,
    DEFAULT_RATING,
};
use crate::plumbing::StripedLocks;

const QUEUE_STALE_TIMEOUT_MS: u64 = 45_000;
const FIRST_MOVE_ABORT_GRACE_MS: u64 = 30_000;
const CHALLENGE_TTL_MS: u64 = 10 * 60 * 1000;
const MOVE_LAG_GRACE_MS: u64 = 120;
const RECENT_OPPONENT_PENALTY: f64 = 180.0;
const MAX_QUEUE_TICKETS: usize = 4_096;
const MAX_OPEN_CHALLENGES: usize = 1_024;
const MAX_RATING_DELTA_BOUND: i32 = 1200;
const MIN_RATING_DELTA_BOUND: i32 = 50;

fn now_ms_utc() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn expanding_window_for_wait(wait_ms: u64) -> i32 {
    match wait_ms {
        0..=4_999 => 100,
        5_000..=11_999 => 200,
        12_000..=21_999 => 350,
        22_000..=34_999 => 550,
        _ => 900,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChessMatchView {
    #[serde(flatten)]
    pub record: ChessMatchRecord,
    pub server_now_ms: u64,
    pub effective_white_remaining_ms: u64,
    pub effective_black_remaining_ms: u64,
    pub can_abort: bool,
    pub can_claim_draw: bool,
    pub legal_uci_moves: Vec<String>,
    pub in_check: bool,
    pub viewer_color: Option<ChessColor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChessQueueStatusView {
    pub state: String,
    pub server_now_ms: u64,
    pub ticket: Option<ChessQueueTicket>,
    pub wait_ms: u64,
    pub current_rating_window: Option<i32>,
    pub pool_queued_players: usize,
    pub active_match: Option<ChessMatchView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChessPoolRatingSnapshot {
    pub pool: ChessPool,
    pub label: String,
    pub rating: i32,
    pub rd: i32,
    pub provisional: bool,
    pub league: ChessLeagueTier,
    pub league_label: String,
    pub peak_rating: i32,
    pub games: u32,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub win_rate_pct: f64,
    pub streak: i32,
    pub best_streak: u32,
    pub rank: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChessPlayerProfileView {
    pub account_id: String,
    pub display_name: String,
    pub overall_rating: i32,
    pub overall_league: ChessLeagueTier,
    pub overall_league_label: String,
    pub total_games: u32,
    pub total_wins: u32,
    pub total_draws: u32,
    pub total_losses: u32,
    pub pools: Vec<ChessPoolRatingSnapshot>,
    pub active_match: Option<ChessMatchView>,
    pub queue: Option<ChessQueueStatusView>,
    pub active_challenge: Option<ChessChallengeRecord>,
    pub recent_history: Vec<ChessRatingHistoryEntry>,
    pub recent_matches: Vec<ChessMatchRecord>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChessArenaOverview {
    pub schema: String,
    pub server_now_ms: u64,
    pub time_controls: Vec<ChessTimeControl>,
    pub pools: Vec<ChessPoolSummary>,
    pub recent_matches: Vec<ChessMatchRecord>,
}

#[derive(Clone)]
pub struct ChessArenaService {
    ledger: Arc<dyn IReleaseLedger>,
    queue: Arc<Mutex<Vec<ChessQueueTicket>>>,
    challenges: Arc<Mutex<Vec<ChessChallengeRecord>>>,
    match_locks: Arc<StripedLocks<32>>,
    event_tx: broadcast::Sender<ChessArenaEvent>,
}

impl ChessArenaService {
    pub fn new(ledger: Arc<dyn IReleaseLedger>) -> Self {
        let (event_tx, _) = broadcast::channel(512);
        Self {
            ledger,
            queue: Arc::new(Mutex::new(Vec::new())),
            challenges: Arc::new(Mutex::new(Vec::new())),
            match_locks: Arc::new(StripedLocks::new()),
            event_tx,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ChessArenaEvent> {
        self.event_tx.subscribe()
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

    fn load_or_default_rating(
        &self,
        account_id: &str,
        display_name: &str,
        pool: ChessPool,
        now_ms: u64,
    ) -> ChessPlayerRating {
        let mut rec = self
            .ledger
            .get_chess_player_rating(account_id, pool)
            .unwrap_or_else(|| {
                ChessPlayerRating::new_unrated(
                    account_id.to_string(),
                    display_name.to_string(),
                    pool,
                    now_ms,
                )
            });
        if !display_name.trim().is_empty() {
            rec.display_name = display_name.trim().to_string();
        }
        rec
    }

    fn find_active_match_for_account(&self, account_id: &str) -> Option<ChessMatchRecord> {
        self.ledger
            .list_chess_matches(Some(account_id), None, 20)
            .into_iter()
            .find(|m| m.status == ChessMatchStatus::Active)
    }

    /// Computes live remaining clocks without mutating state.
    fn compute_live_clocks(record: &ChessMatchRecord, now_ms: u64) -> (u64, u64) {
        if record.status != ChessMatchStatus::Active || record.moves.len() < 2 {
            return (record.white_remaining_ms, record.black_remaining_ms);
        }
        let elapsed = now_ms.saturating_sub(record.last_move_at_ms);
        match record.turn {
            ChessColor::White => (
                record.white_remaining_ms.saturating_sub(elapsed),
                record.black_remaining_ms,
            ),
            ChessColor::Black => (
                record.white_remaining_ms,
                record.black_remaining_ms.saturating_sub(elapsed),
            ),
        }
    }

    fn build_match_view(
        &self,
        record: ChessMatchRecord,
        now_ms: u64,
        viewer_account_id: Option<&str>,
    ) -> ChessMatchView {
        let (eff_w, eff_b) = Self::compute_live_clocks(&record, now_ms);
        let uci_moves: Vec<String> = record.moves.iter().map(|m| m.uci.clone()).collect();
        let pos = ChessPosition::replay_uci(&record.initial_fen, &uci_moves)
            .or_else(|_| ChessPosition::from_fen(&record.current_fen))
            .unwrap_or_default();
        let legal_uci_moves = if record.status == ChessMatchStatus::Active {
            pos.legal_moves().into_iter().map(|m| m.to_uci()).collect()
        } else {
            Vec::new()
        };
        let in_check = pos.is_in_check(pos.turn);
        let can_abort = record.status == ChessMatchStatus::Active && record.moves.len() < 2;
        let can_claim_draw = record.status == ChessMatchStatus::Active && pos.can_claim_draw();
        let viewer_color = viewer_account_id.and_then(|aid| {
            if record.white_account_id == aid {
                Some(ChessColor::White)
            } else if record.black_account_id == aid {
                Some(ChessColor::Black)
            } else {
                None
            }
        });

        ChessMatchView {
            record,
            server_now_ms: now_ms,
            effective_white_remaining_ms: eff_w,
            effective_black_remaining_ms: eff_b,
            can_abort,
            can_claim_draw,
            legal_uci_moves,
            in_check,
            viewer_color,
        }
    }

    /// Enqueues an authenticated player into a pooled time control and immediately runs the
    /// automated expanding-window matcher. If an active match already exists, returns it cleanly.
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

        // 1. Reconnect recovery: if caller is already in an active match, settle clocks & return it.
        if let Some(existing) = self.find_active_match_for_account(account_id) {
            let settled = self.settle_clock_if_expired(&existing.match_id, now_ms)?;
            if settled.status == ChessMatchStatus::Active {
                let view = self.build_match_view(settled, now_ms, Some(account_id));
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
        }

        let player_rating = self.load_or_default_rating(account_id, display_name, tc.pool, now_ms);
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

        let matched_pair = {
            // Cancel any pending private challenge owned by this player so they cannot double-pair.
            {
                let mut ch = self.challenges.lock().unwrap_or_else(|p| p.into_inner());
                ch.retain(|c| c.expires_at_ms > now_ms && c.creator_account_id != account_id);
            }
            let mut q = self.queue.lock().unwrap_or_else(|p| p.into_inner());
            Self::prune_stale_tickets(&mut q, now_ms);
            q.retain(|t| t.account_id != account_id);
            if q.len() >= MAX_QUEUE_TICKETS {
                return Err(StudioError::Conflict(
                    "matchmaking queue is temporarily at capacity; retry shortly".to_string(),
                ));
            }
            q.push(ticket.clone());
            Self::try_pop_best_pair(&mut q, account_id, tc, now_ms)
        };

        if let Some((a, b)) = matched_pair {
            let match_rec = self.create_match_from_tickets(a, b, tc, now_ms)?;
            let view = self.build_match_view(match_rec, now_ms, Some(account_id));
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

        let pool_count = self.count_queued_in_pool(tc.pool, now_ms);
        self.emit_event(
            "queue_updated",
            None,
            Some(account_id),
            Some(tc.pool),
            serde_json::json!({
                "pool": tc.pool,
                "time_control_id": tc.id,
                "queued_players": pool_count,
            }),
        );

        Ok(ChessQueueStatusView {
            state: "queued".to_string(),
            server_now_ms: now_ms,
            ticket: Some(ticket),
            wait_ms: 0,
            current_rating_window: Some(min_delta),
            pool_queued_players: pool_count,
            active_match: None,
        })
    }

    /// Heartbeats a waiting queue ticket, re-runs expanding-window matchmaking, or returns an active match.
    pub fn poll_queue_status(&self, account_id: &str) -> Result<ChessQueueStatusView, StudioError> {
        let now_ms = now_ms_utc();

        if let Some(existing) = self.find_active_match_for_account(account_id) {
            let settled = self.settle_clock_if_expired(&existing.match_id, now_ms)?;
            if settled.status == ChessMatchStatus::Active {
                let view = self.build_match_view(settled, now_ms, Some(account_id));
                return Ok(ChessQueueStatusView {
                    state: "matched".to_string(),
                    server_now_ms: now_ms,
                    ticket: None,
                    wait_ms: 0,
                    current_rating_window: None,
                    pool_queued_players: self.count_queued_in_pool(view.record.pool, now_ms),
                    active_match: Some(view),
                });
            }
        }

        let (matched_pair, current_ticket, pool_count) = {
            let mut q = self.queue.lock().unwrap_or_else(|p| p.into_inner());
            Self::prune_stale_tickets(&mut q, now_ms);
            if let Some(t) = q.iter_mut().find(|t| t.account_id == account_id) {
                t.last_heartbeat_ms = now_ms;
                let tc_id = t.time_control_id.clone();
                let pool = t.pool;
                let tc = resolve_time_control(Some(&tc_id), Some(pool));
                let pair = tc.and_then(|c| Self::try_pop_best_pair(&mut q, account_id, c, now_ms));
                let updated_ticket = q.iter().find(|x| x.account_id == account_id).cloned();
                let cnt = q.iter().filter(|x| x.pool == pool).count();
                (pair.zip(tc), updated_ticket, cnt)
            } else {
                (None, None, 0)
            }
        };

        if let Some(((a, b), tc)) = matched_pair {
            let match_rec = self.create_match_from_tickets(a, b, tc, now_ms)?;
            let view = self.build_match_view(match_rec, now_ms, Some(account_id));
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

        if let Some(ticket) = current_ticket {
            let wait_ms = now_ms.saturating_sub(ticket.enqueued_at_ms);
            let win = Self::effective_tolerance(&ticket, now_ms);
            return Ok(ChessQueueStatusView {
                state: "queued".to_string(),
                server_now_ms: now_ms,
                ticket: Some(ticket),
                wait_ms,
                current_rating_window: Some(win),
                pool_queued_players: pool_count,
                active_match: None,
            });
        }

        Ok(ChessQueueStatusView {
            state: "idle".to_string(),
            server_now_ms: now_ms,
            ticket: None,
            wait_ms: 0,
            current_rating_window: None,
            pool_queued_players: 0,
            active_match: None,
        })
    }

    pub fn cancel_queue(&self, account_id: &str) -> bool {
        let mut q = self.queue.lock().unwrap_or_else(|p| p.into_inner());
        let before = q.len();
        q.retain(|t| t.account_id != account_id);
        q.len() != before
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
        if let Some(existing) = self.find_active_match_for_account(account_id) {
            let settled = self.settle_clock_if_expired(&existing.match_id, now_ms)?;
            if settled.status == ChessMatchStatus::Active {
                return Err(StudioError::Conflict(
                    "finish or abort your active match before creating a new challenge".to_string(),
                ));
            }
        }
        let rating = self.load_or_default_rating(account_id, display_name, tc.pool, now_ms);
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
        let mut guard = self.challenges.lock().unwrap_or_else(|p| p.into_inner());
        guard.retain(|c| c.expires_at_ms > now_ms && c.creator_account_id != account_id);
        if guard.len() >= MAX_OPEN_CHALLENGES {
            return Err(StudioError::Conflict(
                "too many open challenges right now; retry shortly".to_string(),
            ));
        }
        guard.push(record.clone());
        Ok(record)
    }

    /// Accepts a friend's invite code and spawns the head-to-head match immediately.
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
        if let Some(existing) = self.find_active_match_for_account(account_id) {
            let settled = self.settle_clock_if_expired(&existing.match_id, now_ms)?;
            if settled.status == ChessMatchStatus::Active {
                return Err(StudioError::Conflict(
                    "you already have an active match in progress".to_string(),
                ));
            }
        }

        let challenge = {
            let mut guard = self.challenges.lock().unwrap_or_else(|p| p.into_inner());
            guard.retain(|c| c.expires_at_ms > now_ms);
            let idx = guard.iter().position(|c| c.code == code).ok_or_else(|| {
                StudioError::NotFound("challenge code not found or expired".to_string())
            })?;
            if guard[idx].creator_account_id == account_id {
                return Err(StudioError::Conflict(
                    "cannot accept your own chess challenge".to_string(),
                ));
            }
            guard.remove(idx)
        };

        if let Some(creator_live) =
            self.find_active_match_for_account(&challenge.creator_account_id)
        {
            let settled = self.settle_clock_if_expired(&creator_live.match_id, now_ms)?;
            if settled.status == ChessMatchStatus::Active {
                return Err(StudioError::Conflict(
                    "challenger is already playing another live match".to_string(),
                ));
            }
        }

        let tc = resolve_time_control(Some(&challenge.time_control_id), Some(challenge.pool))
            .ok_or_else(|| StudioError::Internal("unknown challenge time control".to_string()))?;
        let creator_r = self.load_or_default_rating(
            &challenge.creator_account_id,
            &challenge.creator_name,
            tc.pool,
            now_ms,
        );
        let acceptor_r = self.load_or_default_rating(account_id, display_name, tc.pool, now_ms);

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

        let created = self.spawn_match(white_r, black_r, tc, challenge.rated, now_ms)?;
        Ok(self.build_match_view(created, now_ms, Some(account_id)))
    }

    pub fn cancel_challenge(&self, raw_code: &str, account_id: &str) -> bool {
        let code = raw_code.trim().to_ascii_uppercase();
        let mut guard = self.challenges.lock().unwrap_or_else(|p| p.into_inner());
        let before = guard.len();
        guard.retain(|c| !(c.code == code && c.creator_account_id == account_id));
        guard.len() != before
    }

    fn prune_stale_tickets(queue: &mut Vec<ChessQueueTicket>, now_ms: u64) {
        queue.retain(|t| now_ms.saturating_sub(t.last_heartbeat_ms) <= QUEUE_STALE_TIMEOUT_MS);
    }

    fn effective_tolerance(ticket: &ChessQueueTicket, now_ms: u64) -> i32 {
        let wait_ms = now_ms.saturating_sub(ticket.enqueued_at_ms);
        let expanded = expanding_window_for_wait(wait_ms);
        expanded
            .max(ticket.min_rating_delta)
            .min(ticket.max_rating_delta)
    }

    fn try_pop_best_pair(
        queue: &mut Vec<ChessQueueTicket>,
        focus_account_id: &str,
        tc: ChessTimeControl,
        now_ms: u64,
    ) -> Option<(ChessQueueTicket, ChessQueueTicket)> {
        let focus_idx = queue.iter().position(|t| {
            t.account_id == focus_account_id && t.pool == tc.pool && t.time_control_id == tc.id
        })?;
        let focus = &queue[focus_idx];
        let focus_tol = Self::effective_tolerance(focus, now_ms) as f64;

        let mut best_idx: Option<usize> = None;
        let mut best_score = f64::INFINITY;

        for (idx, cand) in queue.iter().enumerate() {
            if idx == focus_idx
                || cand.account_id == focus.account_id
                || cand.pool != tc.pool
                || cand.time_control_id != tc.id
            {
                continue;
            }
            let diff = (focus.rating - cand.rating).abs();
            let cand_tol = Self::effective_tolerance(cand, now_ms) as f64;
            if diff > focus_tol || diff > cand_tol {
                continue;
            }
            let repeat_penalty = if focus.last_opponent_id.as_deref()
                == Some(cand.account_id.as_str())
                || cand.last_opponent_id.as_deref() == Some(focus.account_id.as_str())
            {
                RECENT_OPPONENT_PENALTY
            } else {
                0.0
            };
            let score = diff + repeat_penalty;
            if score < best_score {
                best_score = score;
                best_idx = Some(idx);
            }
        }

        let partner_idx = best_idx?;
        let (hi, lo) = if focus_idx > partner_idx {
            (focus_idx, partner_idx)
        } else {
            (partner_idx, focus_idx)
        };
        let second = queue.remove(hi);
        let first = queue.remove(lo);
        Some((first, second))
    }

    fn create_match_from_tickets(
        &self,
        a: ChessQueueTicket,
        b: ChessQueueTicket,
        tc: ChessTimeControl,
        now_ms: u64,
    ) -> Result<ChessMatchRecord, StudioError> {
        // Assign White to the player with lower color_balance (White - Black) for long-run 50/50 parity.
        let (white_t, black_t) = if a.color_balance < b.color_balance
            || (a.color_balance == b.color_balance && a.enqueued_at_ms <= b.enqueued_at_ms)
        {
            (a, b)
        } else {
            (b, a)
        };

        let white_rating = self.load_or_default_rating(
            &white_t.account_id,
            &white_t.display_name,
            tc.pool,
            now_ms,
        );
        let black_rating = self.load_or_default_rating(
            &black_t.account_id,
            &black_t.display_name,
            tc.pool,
            now_ms,
        );
        self.spawn_rated_match(white_rating, black_rating, tc, now_ms)
    }

    fn spawn_rated_match(
        &self,
        white_r: ChessPlayerRating,
        black_r: ChessPlayerRating,
        tc: ChessTimeControl,
        now_ms: u64,
    ) -> Result<ChessMatchRecord, StudioError> {
        self.spawn_match(white_r, black_r, tc, true, now_ms)
    }

    fn spawn_match(
        &self,
        white_r: ChessPlayerRating,
        black_r: ChessPlayerRating,
        tc: ChessTimeControl,
        rated: bool,
        now_ms: u64,
    ) -> Result<ChessMatchRecord, StudioError> {
        {
            let mut q = self.queue.lock().unwrap_or_else(|p| p.into_inner());
            q.retain(|t| t.account_id != white_r.account_id && t.account_id != black_r.account_id);
        }
        {
            let mut ch = self.challenges.lock().unwrap_or_else(|p| p.into_inner());
            ch.retain(|c| {
                c.expires_at_ms > now_ms
                    && c.creator_account_id != white_r.account_id
                    && c.creator_account_id != black_r.account_id
            });
        }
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
        let white_stakes = if rated {
            preview_stakes(w_g, b_g)
        } else {
            crate::domain::ChessStakesPreview {
                win_delta: 0,
                draw_delta: 0,
                loss_delta: 0,
            }
        };
        let black_stakes = if rated {
            preview_stakes(b_g, w_g)
        } else {
            crate::domain::ChessStakesPreview {
                win_delta: 0,
                draw_delta: 0,
                loss_delta: 0,
            }
        };

        let record = ChessMatchRecord {
            match_id: format!("cm_{}", Uuid::new_v4().simple()),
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

        self.ledger.save_chess_match(record.clone())?;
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
        Ok(self.build_match_view(settled, now_ms, viewer_account_id))
    }

    /// Exports an authoritative FIDE PGN document for any online match.
    pub fn export_match_pgn(&self, match_id: &str) -> Result<String, StudioError> {
        let now_ms = now_ms_utc();
        let rec = self.settle_clock_if_expired(match_id, now_ms)?;
        let result_token = match rec.outcome {
            Some(ChessOutcome::WhiteWin) => "1-0",
            Some(ChessOutcome::BlackWin) => "0-1",
            Some(ChessOutcome::Draw) => "1/2-1/2",
            _ => "*",
        };
        let tc_header = format!("{}+{}", rec.initial_ms / 1000, rec.increment_ms / 1000);
        let term = rec
            .termination
            .map(ChessTermination::as_str)
            .unwrap_or("unterminated");
        let rated_tag = if rec.rated { "Rated" } else { "Casual" };
        let mut pgn = format!(
            "[Event \"MEOW/ACC {rated_tag} {} {}\"]\n\
             [Site \"https://meowacc.com/chess\"]\n\
             [White \"{}\"]\n\
             [Black \"{}\"]\n\
             [WhiteElo \"{}\"]\n\
             [BlackElo \"{}\"]\n\
             [TimeControl \"{}\"]\n\
             [Termination \"{}\"]\n\
             [Result \"{}\"]\n\n",
            rec.pool.label(),
            rec.time_control_label,
            rec.white_name.replace('"', "'"),
            rec.black_name.replace('"', "'"),
            rec.white_rating_before,
            rec.black_rating_before,
            tc_header,
            term,
            result_token
        );

        let mut tokens: Vec<String> = Vec::new();
        for (idx, mv) in rec.moves.iter().enumerate() {
            if idx % 2 == 0 {
                tokens.push(format!("{}. {}", (idx / 2) + 1, mv.san));
            } else {
                tokens.push(mv.san.clone());
            }
        }
        tokens.push(result_token.to_string());
        pgn.push_str(&tokens.join(" "));
        pgn.push('\n');
        Ok(pgn)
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
            return Ok(record);
        }

        // First-move abandonment protection: auto-abort with 0 ELO change if no move within grace.
        if record.moves.len() < 2
            && now_ms.saturating_sub(record.last_move_at_ms) >= FIRST_MOVE_ABORT_GRACE_MS
        {
            self.finalize_match_locked(
                &mut record,
                ChessOutcome::Aborted,
                ChessTermination::Aborted,
                now_ms,
            )?;
            return Ok(record);
        }

        let (eff_w, eff_b) = Self::compute_live_clocks(&record, now_ms);
        if record.moves.len() >= 2 && (eff_w == 0 || eff_b == 0) {
            record.white_remaining_ms = eff_w;
            record.black_remaining_ms = eff_b;
            let flagged = if eff_w == 0 {
                ChessColor::White
            } else {
                ChessColor::Black
            };
            let claimant = flagged.opposite();
            let pos = ChessPosition::from_fen(&record.current_fen).unwrap_or_default();
            let (outcome, termination) = if pos.has_mating_material(claimant) {
                let win = match claimant {
                    ChessColor::White => ChessOutcome::WhiteWin,
                    ChessColor::Black => ChessOutcome::BlackWin,
                };
                (win, ChessTermination::Timeout)
            } else {
                (
                    ChessOutcome::Draw,
                    ChessTermination::TimeoutInsufficientMaterial,
                )
            };
            self.finalize_match_locked(&mut record, outcome, termination, now_ms)?;
        }
        Ok(record)
    }

    /// Server-authoritative move execution with strict turn ownership, FIDE legality validation,
    /// increment application, automatic termination detection, and idempotent Glicko-2 settlement.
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

        // Check live clock BEFORE accepting move (with bounded 120ms transit lag grace per Lichess).
        let (eff_w, eff_b) = if record.moves.len() >= 2 {
            let elapsed = now_ms
                .saturating_sub(record.last_move_at_ms)
                .saturating_sub(MOVE_LAG_GRACE_MS);
            match record.turn {
                ChessColor::White => (
                    record.white_remaining_ms.saturating_sub(elapsed),
                    record.black_remaining_ms,
                ),
                ChessColor::Black => (
                    record.white_remaining_ms,
                    record.black_remaining_ms.saturating_sub(elapsed),
                ),
            }
        } else {
            (record.white_remaining_ms, record.black_remaining_ms)
        };
        if record.moves.len() >= 2
            && ((caller_color == ChessColor::White && eff_w == 0)
                || (caller_color == ChessColor::Black && eff_b == 0))
        {
            record.white_remaining_ms = eff_w;
            record.black_remaining_ms = eff_b;
            let claimant = caller_color.opposite();
            let pos = ChessPosition::from_fen(&record.current_fen).unwrap_or_default();
            let (outcome, termination) = if pos.has_mating_material(claimant) {
                (
                    match claimant {
                        ChessColor::White => ChessOutcome::WhiteWin,
                        ChessColor::Black => ChessOutcome::BlackWin,
                    },
                    ChessTermination::Timeout,
                )
            } else {
                (
                    ChessOutcome::Draw,
                    ChessTermination::TimeoutInsufficientMaterial,
                )
            };
            self.finalize_match_locked(&mut record, outcome, termination, now_ms)?;
            return Ok(self.build_match_view(record, now_ms, Some(account_id)));
        }

        let prior_uci: Vec<String> = record.moves.iter().map(|m| m.uci.clone()).collect();
        let mut pos = ChessPosition::replay_uci(&record.initial_fen, &prior_uci)
            .map_err(|e| StudioError::Internal(format!("corrupt match replay: {e}")))?;

        let (canonical_uci, san) = pos.apply_uci(uci).map_err(StudioError::BadRequest)?;

        // Update clocks with increment (increment applies once clocks have started).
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

        Ok(self.build_match_view(record, now_ms, Some(account_id)))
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
            return Ok(self.build_match_view(record, now_ms, Some(account_id)));
        }
        let caller = self.resolve_participant_color(&record, account_id)?;
        let (eff_w, eff_b) = Self::compute_live_clocks(&record, now_ms);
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
        Ok(self.build_match_view(record, now_ms, Some(account_id)))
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
            return Ok(self.build_match_view(record, now_ms, Some(account_id)));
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
        Ok(self.build_match_view(record, now_ms, Some(account_id)))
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

        // Check if caller can claim a FIDE draw outright (50-move or 3-fold repetition).
        let uci_moves: Vec<String> = record.moves.iter().map(|m| m.uci.clone()).collect();
        if let Ok(pos) = ChessPosition::replay_uci(&record.initial_fen, &uci_moves) {
            if pos.can_claim_draw() {
                let term = if pos.halfmove_clock >= 100 {
                    ChessTermination::FiftyMoveRule
                } else {
                    ChessTermination::ThreefoldRepetition
                };
                self.finalize_match_locked(&mut record, ChessOutcome::Draw, term, now_ms)?;
                return Ok(self.build_match_view(record, now_ms, Some(account_id)));
            }
        }

        // If opponent already offered a draw, offering back accepts immediately.
        if record.draw_offered_by == Some(caller.opposite()) {
            self.finalize_match_locked(
                &mut record,
                ChessOutcome::Draw,
                ChessTermination::DrawAgreement,
                now_ms,
            )?;
            return Ok(self.build_match_view(record, now_ms, Some(account_id)));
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
        Ok(self.build_match_view(record, now_ms, Some(account_id)))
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
        Ok(self.build_match_view(record, now_ms, Some(account_id)))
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
        Ok(self.build_match_view(settled, now_ms, Some(account_id)))
    }

    /// Two-player rematch handshake on a completed match: swaps White/Black colors in the same pool.
    pub fn request_rematch(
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
        if record.status != ChessMatchStatus::Finished {
            return Err(StudioError::Conflict(
                "rematch is only available after the match finishes".to_string(),
            ));
        }
        if let Some(ref existing_rematch_id) = record.rematch_match_id {
            if let Some(rematch) = self.ledger.get_chess_match(existing_rematch_id) {
                return Ok(self.build_match_view(rematch, now_ms, Some(account_id)));
            }
        }

        if let Some(ref offeror) = record.rematch_offered_by {
            if offeror != account_id {
                for pid in [&record.white_account_id, &record.black_account_id] {
                    if let Some(other) = self.find_active_match_for_account(pid) {
                        let settled = self.settle_clock_if_expired(&other.match_id, now_ms)?;
                        if settled.status == ChessMatchStatus::Active {
                            return Err(StudioError::Conflict(
                                "cannot start rematch while a player is already in another active match"
                                    .to_string(),
                            ));
                        }
                    }
                }
                let tc = resolve_time_control(Some(&record.time_control_id), Some(record.pool))
                    .ok_or_else(|| {
                        StudioError::Internal("unknown match time control".to_string())
                    })?;
                // Color swap: previous Black becomes new White!
                let new_white = self.load_or_default_rating(
                    &record.black_account_id,
                    &record.black_name,
                    record.pool,
                    now_ms,
                );
                let new_black = self.load_or_default_rating(
                    &record.white_account_id,
                    &record.white_name,
                    record.pool,
                    now_ms,
                );
                let next_match =
                    self.spawn_match(new_white, new_black, tc, record.rated, now_ms)?;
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
                return Ok(self.build_match_view(next_match, now_ms, Some(account_id)));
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
        Ok(self.build_match_view(record, now_ms, Some(account_id)))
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
            return Ok(());
        }

        record.status = ChessMatchStatus::Finished;
        record.outcome = Some(outcome);
        record.winner = outcome.winner();
        record.termination = Some(termination);
        record.draw_offered_by = None;
        record.finished_at_ms = Some(now_ms);

        let should_rate = record.rated
            && !record.rated_applied
            && outcome != ChessOutcome::Aborted
            && record.moves.len() >= 2;

        if should_rate {
            let mut w_rec = self.load_or_default_rating(
                &record.white_account_id,
                &record.white_name,
                record.pool,
                now_ms,
            );
            let mut b_rec = self.load_or_default_rating(
                &record.black_account_id,
                &record.black_name,
                record.pool,
                now_ms,
            );

            let w_before_i32 = w_rec.display_rating();
            let b_before_i32 = b_rec.display_rating();

            let w_decayed =
                apply_inactivity_decay(Glicko2Rating::from(&w_rec), w_rec.last_match_at_ms, now_ms);
            let b_decayed =
                apply_inactivity_decay(Glicko2Rating::from(&b_rec), b_rec.last_match_at_ms, now_ms);

            if let Some(settled) = resolve_head_to_head_match(w_decayed, b_decayed, outcome) {
                Self::apply_player_settlement(
                    &mut w_rec,
                    settled.white_after,
                    outcome.score_for(ChessColor::White).unwrap_or(0.5),
                    1,
                    &b_rec.account_id,
                    now_ms,
                );
                Self::apply_player_settlement(
                    &mut b_rec,
                    settled.black_after,
                    outcome.score_for(ChessColor::Black).unwrap_or(0.5),
                    -1,
                    &w_rec.account_id,
                    now_ms,
                );

                let w_after_i32 = w_rec.display_rating();
                let b_after_i32 = b_rec.display_rating();

                record.white_rating_before = w_before_i32;
                record.black_rating_before = b_before_i32;
                record.white_rating_after = Some(w_after_i32);
                record.black_rating_after = Some(b_after_i32);
                record.white_delta = Some(w_after_i32 - w_before_i32);
                record.black_delta = Some(b_after_i32 - b_before_i32);
                record.rated_applied = true;

                self.ledger.save_chess_player_rating(w_rec.clone())?;
                self.ledger.save_chess_player_rating(b_rec.clone())?;

                self.ledger
                    .record_chess_rating_history(ChessRatingHistoryEntry {
                        history_id: format!("crh_{}_w", record.match_id),
                        account_id: w_rec.account_id.clone(),
                        pool: record.pool,
                        match_id: record.match_id.clone(),
                        opponent_account_id: b_rec.account_id.clone(),
                        opponent_name: b_rec.display_name.clone(),
                        opponent_rating: b_before_i32,
                        rating_before: w_before_i32,
                        rating_after: w_after_i32,
                        delta: w_after_i32 - w_before_i32,
                        outcome,
                        termination,
                        created_at_ms: now_ms,
                    })?;
                self.ledger
                    .record_chess_rating_history(ChessRatingHistoryEntry {
                        history_id: format!("crh_{}_b", record.match_id),
                        account_id: b_rec.account_id.clone(),
                        pool: record.pool,
                        match_id: record.match_id.clone(),
                        opponent_account_id: w_rec.account_id.clone(),
                        opponent_name: w_rec.display_name.clone(),
                        opponent_rating: w_before_i32,
                        rating_before: b_before_i32,
                        rating_after: b_after_i32,
                        delta: b_after_i32 - b_before_i32,
                        outcome,
                        termination,
                        created_at_ms: now_ms,
                    })?;
            }
        } else {
            record.rated_applied = true;
            record.white_rating_after = Some(record.white_rating_before);
            record.black_rating_after = Some(record.black_rating_before);
            record.white_delta = Some(0);
            record.black_delta = Some(0);
        }

        self.ledger.save_chess_match(record.clone())?;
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

    fn apply_player_settlement(
        rec: &mut ChessPlayerRating,
        after: Glicko2Rating,
        score: f64,
        color_delta: i32,
        opponent_id: &str,
        now_ms: u64,
    ) {
        rec.rating = after.rating;
        rec.rd = after.rd;
        rec.volatility = after.volatility;
        rec.games = rec.games.saturating_add(1);
        if score > 0.75 {
            rec.wins = rec.wins.saturating_add(1);
            rec.streak = if rec.streak > 0 { rec.streak + 1 } else { 1 };
            rec.best_streak = rec.best_streak.max(rec.streak as u32);
        } else if score < 0.25 {
            rec.losses = rec.losses.saturating_add(1);
            rec.streak = if rec.streak < 0 { rec.streak - 1 } else { -1 };
        } else {
            rec.draws = rec.draws.saturating_add(1);
            rec.streak = 0;
        }
        if rec.rating > rec.peak_rating {
            rec.peak_rating = rec.rating;
        }
        rec.color_balance = (rec.color_balance + color_delta).clamp(-10, 10);
        rec.last_opponent_id = Some(opponent_id.to_string());
        rec.last_match_at_ms = Some(now_ms);
        rec.updated_at_ms = now_ms;
    }

    fn count_queued_in_pool(&self, pool: ChessPool, now_ms: u64) -> usize {
        let mut q = self.queue.lock().unwrap_or_else(|p| p.into_inner());
        Self::prune_stale_tickets(&mut q, now_ms);
        q.iter().filter(|t| t.pool == pool).count()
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

        rows.sort_by(|a, b| {
            b.rating
                .total_cmp(&a.rating)
                .then_with(|| a.rd.total_cmp(&b.rd))
                .then_with(|| b.games.cmp(&a.games))
                .then_with(|| a.account_id.cmp(&b.account_id))
        });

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
                        let (eff_w, eff_b) = Self::compute_live_clocks(m, now_ms);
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
            schema: crate::domain::CHESS_ARENA_SCHEMA_V1.to_string(),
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
            let rec = self.load_or_default_rating(account_id, display_name, pool, now_ms);
            let rank = if rec.games > 0 {
                let better = self
                    .ledger
                    .list_chess_player_ratings(Some(pool))
                    .into_iter()
                    .filter(|r| {
                        r.games > 0
                            && r.account_id != account_id
                            && (r.rating > rec.rating
                                || ((r.rating - rec.rating).abs() < 1e-9
                                    && (r.rd < rec.rd
                                        || ((r.rd - rec.rd).abs() < 1e-9 && r.games > rec.games))))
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

        let active_match = if let Some(m) = self.find_active_match_for_account(account_id) {
            let settled = self.settle_clock_if_expired(&m.match_id, now_ms)?;
            if settled.status == ChessMatchStatus::Active {
                Some(self.build_match_view(settled, now_ms, Some(account_id)))
            } else {
                None
            }
        } else {
            None
        };

        let queue_status = self.poll_queue_status(account_id).ok();
        let queue = queue_status.filter(|q| q.state == "queued");
        let active_challenge = {
            let mut ch = self.challenges.lock().unwrap_or_else(|p| p.into_inner());
            ch.retain(|c| c.expires_at_ms > now_ms);
            ch.iter()
                .find(|c| c.creator_account_id == account_id)
                .cloned()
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
