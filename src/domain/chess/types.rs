// [LAYER: DOMAIN]
//! Pure domain types for the MEOW/ACC Pooled Chess ELO & Online Automated Matchmaking Arena.
//! Zero I/O; deterministic value types shared across core orchestration, ledger persistence, and HTTP/SSE APIs.

use serde::{Deserialize, Serialize};

pub const CHESS_ARENA_SCHEMA_V1: &str = "meowacc.chess/v1";

pub const DEFAULT_INITIAL_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
pub const DEFAULT_RATING: f64 = 1500.0;
pub const DEFAULT_RD: f64 = 350.0;
pub const DEFAULT_VOLATILITY: f64 = 0.06;
pub const RATING_FLOOR: f64 = 100.0;
pub const RATING_CEILING: f64 = 3500.0;
pub const PROVISIONAL_RD_THRESHOLD: f64 = 110.0;
pub const PROVISIONAL_MIN_GAMES: u32 = 10;

/// Competitive rating pool separated by time-control speed, matching Lichess & Chess.com conventions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChessPool {
    Bullet,
    Blitz,
    Rapid,
}

impl ChessPool {
    pub const ALL: [Self; 3] = [Self::Bullet, Self::Blitz, Self::Rapid];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bullet => "bullet",
            Self::Blitz => "blitz",
            Self::Rapid => "rapid",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Bullet => "Bullet",
            Self::Blitz => "Blitz",
            Self::Rapid => "Rapid",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "bullet" => Some(Self::Bullet),
            "blitz" => Some(Self::Blitz),
            "rapid" => Some(Self::Rapid),
            _ => None,
        }
    }

    /// Default preset when a user selects a pool without specifying an explicit time-control ID.
    pub fn default_time_control_id(self) -> &'static str {
        match self {
            Self::Bullet => "bullet_1_0",
            Self::Blitz => "blitz_3_2",
            Self::Rapid => "rapid_10_0",
        }
    }
}

/// Canonical preset time control mapped deterministically to a single competitive pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ChessTimeControl {
    pub id: &'static str,
    pub label: &'static str,
    pub pool: ChessPool,
    pub initial_ms: u64,
    pub increment_ms: u64,
}

pub const CHESS_TIME_CONTROLS: [ChessTimeControl; 7] = [
    ChessTimeControl {
        id: "bullet_1_0",
        label: "1+0",
        pool: ChessPool::Bullet,
        initial_ms: 60_000,
        increment_ms: 0,
    },
    ChessTimeControl {
        id: "bullet_2_1",
        label: "2+1",
        pool: ChessPool::Bullet,
        initial_ms: 120_000,
        increment_ms: 1_000,
    },
    ChessTimeControl {
        id: "blitz_3_0",
        label: "3+0",
        pool: ChessPool::Blitz,
        initial_ms: 180_000,
        increment_ms: 0,
    },
    ChessTimeControl {
        id: "blitz_3_2",
        label: "3+2",
        pool: ChessPool::Blitz,
        initial_ms: 180_000,
        increment_ms: 2_000,
    },
    ChessTimeControl {
        id: "blitz_5_0",
        label: "5+0",
        pool: ChessPool::Blitz,
        initial_ms: 300_000,
        increment_ms: 0,
    },
    ChessTimeControl {
        id: "rapid_10_0",
        label: "10+0",
        pool: ChessPool::Rapid,
        initial_ms: 600_000,
        increment_ms: 0,
    },
    ChessTimeControl {
        id: "rapid_15_10",
        label: "15+10",
        pool: ChessPool::Rapid,
        initial_ms: 900_000,
        increment_ms: 10_000,
    },
];

pub fn resolve_time_control(
    id_or_label: Option<&str>,
    pool_hint: Option<ChessPool>,
) -> Option<ChessTimeControl> {
    if let Some(raw) = id_or_label.map(str::trim).filter(|s| !s.is_empty()) {
        let lower = raw.to_ascii_lowercase();
        for tc in CHESS_TIME_CONTROLS {
            if tc.id == lower || tc.label == lower {
                return Some(tc);
            }
        }
        if let Some(p) = ChessPool::parse(&lower) {
            return resolve_time_control(Some(p.default_time_control_id()), Some(p));
        }
        return None;
    }
    let pool = pool_hint.unwrap_or(ChessPool::Blitz);
    let def_id = pool.default_time_control_id();
    CHESS_TIME_CONTROLS.into_iter().find(|tc| tc.id == def_id)
}

/// Public league tier derived from rating.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChessLeagueTier {
    Bronze,
    Silver,
    Gold,
    Platinum,
    Diamond,
    Master,
    Grandmaster,
    Sovereign,
}

impl ChessLeagueTier {
    pub fn from_rating(rating: f64) -> Self {
        let r = rating.round() as i32;
        match r {
            i32::MIN..=1099 => Self::Bronze,
            1100..=1299 => Self::Silver,
            1300..=1499 => Self::Gold,
            1500..=1699 => Self::Platinum,
            1700..=1899 => Self::Diamond,
            1900..=2099 => Self::Master,
            2100..=2299 => Self::Grandmaster,
            _ => Self::Sovereign,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Bronze => "Bronze",
            Self::Silver => "Silver",
            Self::Gold => "Gold",
            Self::Platinum => "Platinum",
            Self::Diamond => "Diamond",
            Self::Master => "Master",
            Self::Grandmaster => "Grandmaster",
            Self::Sovereign => "Nocturne Sovereign",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChessColor {
    White,
    Black,
}

impl ChessColor {
    pub fn opposite(self) -> Self {
        match self {
            Self::White => Self::Black,
            Self::Black => Self::White,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Black => "black",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChessMatchStatus {
    Active,
    Finished,
}

impl ChessMatchStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Finished => "finished",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChessOutcome {
    WhiteWin,
    BlackWin,
    Draw,
    Aborted,
}

impl ChessOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WhiteWin => "white_win",
            Self::BlackWin => "black_win",
            Self::Draw => "draw",
            Self::Aborted => "aborted",
        }
    }

    pub fn score_for(self, color: ChessColor) -> Option<f64> {
        match (self, color) {
            (Self::WhiteWin, ChessColor::White) | (Self::BlackWin, ChessColor::Black) => Some(1.0),
            (Self::WhiteWin, ChessColor::Black) | (Self::BlackWin, ChessColor::White) => Some(0.0),
            (Self::Draw, _) => Some(0.5),
            (Self::Aborted, _) => None,
        }
    }

    pub fn winner(self) -> Option<ChessColor> {
        match self {
            Self::WhiteWin => Some(ChessColor::White),
            Self::BlackWin => Some(ChessColor::Black),
            Self::Draw | Self::Aborted => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChessTermination {
    Checkmate,
    Stalemate,
    InsufficientMaterial,
    FiftyMoveRule,
    SeventyFiveMoveRule,
    ThreefoldRepetition,
    FivefoldRepetition,
    Timeout,
    TimeoutInsufficientMaterial,
    Resignation,
    DrawAgreement,
    Aborted,
}

impl ChessTermination {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Checkmate => "checkmate",
            Self::Stalemate => "stalemate",
            Self::InsufficientMaterial => "insufficient_material",
            Self::FiftyMoveRule => "fifty_move_rule",
            Self::SeventyFiveMoveRule => "seventy_five_move_rule",
            Self::ThreefoldRepetition => "threefold_repetition",
            Self::FivefoldRepetition => "fivefold_repetition",
            Self::Timeout => "timeout",
            Self::TimeoutInsufficientMaterial => "timeout_insufficient_material",
            Self::Resignation => "resignation",
            Self::DrawAgreement => "draw_agreement",
            Self::Aborted => "aborted",
        }
    }
}

/// Authoritative Glicko-2 player rating state for a single competitive pool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChessPlayerRating {
    pub account_id: String,
    pub display_name: String,
    pub pool: ChessPool,
    pub rating: f64,
    pub rd: f64,
    pub volatility: f64,
    pub games: u32,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub streak: i32,
    pub best_streak: u32,
    pub peak_rating: f64,
    /// White minus Black match count so matchmaking balances colors fairly across games.
    #[serde(default)]
    pub color_balance: i32,
    #[serde(default)]
    pub last_opponent_id: Option<String>,
    #[serde(default)]
    pub last_match_at_ms: Option<u64>,
    pub updated_at_ms: u64,
}

impl ChessPlayerRating {
    pub fn new_unrated(
        account_id: String,
        display_name: String,
        pool: ChessPool,
        now_ms: u64,
    ) -> Self {
        Self {
            account_id,
            display_name,
            pool,
            rating: DEFAULT_RATING,
            rd: DEFAULT_RD,
            volatility: DEFAULT_VOLATILITY,
            games: 0,
            wins: 0,
            draws: 0,
            losses: 0,
            streak: 0,
            best_streak: 0,
            peak_rating: DEFAULT_RATING,
            color_balance: 0,
            last_opponent_id: None,
            last_match_at_ms: None,
            updated_at_ms: now_ms,
        }
    }

    pub fn display_rating(&self) -> i32 {
        self.rating.round() as i32
    }

    pub fn is_provisional(&self) -> bool {
        self.rd > PROVISIONAL_RD_THRESHOLD || self.games < PROVISIONAL_MIN_GAMES
    }

    pub fn league(&self) -> ChessLeagueTier {
        ChessLeagueTier::from_rating(self.rating)
    }

    pub fn win_rate_pct(&self) -> f64 {
        if self.games == 0 {
            0.0
        } else {
            ((self.wins as f64) / (self.games as f64)) * 100.0
        }
    }
}

/// Projected Glicko-2 ELO delta preview for Win / Draw / Loss before match completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChessStakesPreview {
    pub win_delta: i32,
    pub draw_delta: i32,
    pub loss_delta: i32,
}

/// Single verified ply stored in an online match's authoritative move log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChessMoveEntry {
    pub ply: u32,
    pub uci: String,
    pub san: String,
    pub fen_after: String,
    pub played_by: ChessColor,
    pub played_at_ms: u64,
    pub white_remaining_ms: u64,
    pub black_remaining_ms: u64,
}

/// Complete server-authoritative online match record persisted via D1Ledger WAL + D1 SQL.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChessMatchRecord {
    pub match_id: String,
    pub pool: ChessPool,
    pub time_control_id: String,
    pub time_control_label: String,
    pub initial_ms: u64,
    pub increment_ms: u64,
    pub rated: bool,
    pub white_account_id: String,
    pub black_account_id: String,
    pub white_name: String,
    pub black_name: String,
    pub white_rating_before: i32,
    pub black_rating_before: i32,
    pub white_rd_before: f64,
    pub black_rd_before: f64,
    pub white_provisional: bool,
    pub black_provisional: bool,
    pub white_rating_after: Option<i32>,
    pub black_rating_after: Option<i32>,
    pub white_delta: Option<i32>,
    pub black_delta: Option<i32>,
    pub white_stakes: ChessStakesPreview,
    pub black_stakes: ChessStakesPreview,
    pub status: ChessMatchStatus,
    pub outcome: Option<ChessOutcome>,
    pub winner: Option<ChessColor>,
    pub termination: Option<ChessTermination>,
    pub initial_fen: String,
    pub current_fen: String,
    pub turn: ChessColor,
    pub moves: Vec<ChessMoveEntry>,
    pub white_remaining_ms: u64,
    pub black_remaining_ms: u64,
    pub last_move_at_ms: u64,
    pub draw_offered_by: Option<ChessColor>,
    pub rematch_offered_by: Option<String>,
    pub rematch_match_id: Option<String>,
    /// Idempotency guard ensuring Glicko-2 updates execute at most once per match.
    pub rated_applied: bool,
    pub created_at_ms: u64,
    pub finished_at_ms: Option<u64>,
}

/// Immutable per-match rating ledger entry for rating progression charts and audit trails.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChessRatingHistoryEntry {
    pub history_id: String,
    pub account_id: String,
    pub pool: ChessPool,
    pub match_id: String,
    pub opponent_account_id: String,
    pub opponent_name: String,
    pub opponent_rating: i32,
    pub rating_before: i32,
    pub rating_after: i32,
    pub delta: i32,
    pub outcome: ChessOutcome,
    pub termination: ChessTermination,
    pub created_at_ms: u64,
}

/// Ephemeral automated matchmaking ticket held in memory with heartbeat expiration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChessQueueTicket {
    pub ticket_id: String,
    pub account_id: String,
    pub display_name: String,
    pub pool: ChessPool,
    pub time_control_id: String,
    pub rating: f64,
    pub rd: f64,
    pub min_rating_delta: i32,
    pub max_rating_delta: i32,
    pub color_balance: i32,
    pub last_opponent_id: Option<String>,
    pub enqueued_at_ms: u64,
    pub last_heartbeat_ms: u64,
}

/// Public leaderboard row for a specific competitive pool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChessLeaderboardEntry {
    pub rank: usize,
    pub account_id: String,
    pub display_name: String,
    pub pool: ChessPool,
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
    pub last_match_at_ms: Option<u64>,
}

/// Live pool summary (waiting players, active games, rated players, median ELO).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChessPoolSummary {
    pub pool: ChessPool,
    pub label: String,
    pub queued_players: usize,
    pub active_matches: usize,
    pub ranked_players: usize,
    pub completed_matches: usize,
    pub average_rating: i32,
    pub top_rating: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct JoinChessQueueRequest {
    pub pool: Option<String>,
    pub time_control: Option<String>,
    pub min_rating_delta: Option<i32>,
    pub max_rating_delta: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SubmitChessMoveRequest {
    pub uci: String,
    #[serde(default)]
    pub claim_draw: bool,
    #[serde(default)]
    pub expected_ply: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RespondDrawRequest {
    pub accept: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateChessChallengeRequest {
    pub pool: Option<String>,
    pub time_control: Option<String>,
    #[serde(default = "default_true")]
    pub rated: bool,
    pub preferred_color: Option<ChessColor>,
}

fn default_true() -> bool {
    true
}

/// Ephemeral direct-invite challenge code (Lichess / Chess.com friend-challenge ergonomics).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChessChallengeRecord {
    pub code: String,
    pub creator_account_id: String,
    pub creator_name: String,
    pub creator_rating: i32,
    pub pool: ChessPool,
    pub time_control_id: String,
    pub time_control_label: String,
    pub rated: bool,
    pub preferred_color: Option<ChessColor>,
    pub created_at_ms: u64,
    pub expires_at_ms: u64,
}

/// Realtime SSE envelope emitted on match and queue updates.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChessArenaEvent {
    pub event_type: String,
    pub match_id: Option<String>,
    pub account_id: Option<String>,
    pub pool: Option<ChessPool>,
    pub server_now_ms: u64,
    pub payload: serde_json::Value,
}
