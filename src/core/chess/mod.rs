// [LAYER: CORE]
//! Pooled Chess ELO & Automated Matchmaking Arena orchestration module.

pub mod service;

pub use self::service::{
    ChessArenaOverview, ChessArenaService, ChessMatchView, ChessPlayerProfileView,
    ChessQueueStatusView,
};
