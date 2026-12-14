// [LAYER: DOMAIN]
//! Pure domain layer for MEOW/ACC Pooled Chess ELO, Glicko-2 rating engine, and FIDE chess rules.

pub mod engine;
pub mod glicko2;
pub mod types;

pub use self::engine::{
    CastlingRights, ChessPosition, LegalMove, Piece, PieceKind, PositionStatus, Square,
};
pub use self::glicko2::{
    apply_inactivity_decay, expected_score, preview_stakes, resolve_head_to_head_match,
    update_glicko2, Glicko2Rating, Glicko2Result, MatchRatingOutcome,
};
pub use self::types::{
    resolve_time_control, ChessArenaEvent, ChessChallengeRecord, ChessColor, ChessLeaderboardEntry,
    ChessLeagueTier, ChessMatchRecord, ChessMatchStatus, ChessMoveEntry, ChessOutcome,
    ChessPlayerRating, ChessPool, ChessPoolSummary, ChessQueueTicket, ChessRatingHistoryEntry,
    ChessStakesPreview, ChessTermination, ChessTimeControl, CreateChessChallengeRequest,
    JoinChessQueueRequest, RespondDrawRequest, SubmitChessMoveRequest, CHESS_ARENA_SCHEMA_V1,
    CHESS_TIME_CONTROLS, DEFAULT_INITIAL_FEN, DEFAULT_RATING, DEFAULT_RD, DEFAULT_VOLATILITY,
    PROVISIONAL_MIN_GAMES, PROVISIONAL_RD_THRESHOLD, RATING_CEILING, RATING_FLOOR,
};
