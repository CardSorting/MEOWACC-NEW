// [LAYER: CORE]
//! Pooled Chess ELO & Automated Matchmaking Arena orchestration module.

pub mod coordinator;
pub mod match_ops;
pub mod queries;
pub mod service;
pub mod settlement;
pub mod types;

pub use self::service::ChessArenaService;
pub use self::types::{
    ChessArenaOverview, ChessMatchView, ChessPlayerProfileView, ChessPoolRatingSnapshot,
    ChessQueueStatusView,
};
