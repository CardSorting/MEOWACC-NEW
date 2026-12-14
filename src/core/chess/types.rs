// [LAYER: CORE]
//! View DTOs, timing constants, and matchmaking window helpers for `ChessArenaService`.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::domain::{
    ChessChallengeRecord, ChessColor, ChessLeagueTier, ChessMatchRecord, ChessPool,
    ChessPoolSummary, ChessQueueTicket, ChessRatingHistoryEntry, ChessTimeControl,
};

pub const QUEUE_STALE_TIMEOUT_MS: u64 = 45_000;
pub const FIRST_MOVE_ABORT_GRACE_MS: u64 = 30_000;
pub const CHALLENGE_TTL_MS: u64 = 10 * 60 * 1000;
pub const MOVE_LAG_GRACE_MS: u64 = 120;
pub const RECENT_OPPONENT_PENALTY: f64 = 180.0;
pub const MAX_QUEUE_TICKETS: usize = 4_096;
pub const MAX_OPEN_CHALLENGES: usize = 1_024;
pub const MAX_RATING_DELTA_BOUND: i32 = 1200;
pub const MIN_RATING_DELTA_BOUND: i32 = 50;

pub fn now_ms_utc() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn expanding_window_for_wait(wait_ms: u64) -> i32 {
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
