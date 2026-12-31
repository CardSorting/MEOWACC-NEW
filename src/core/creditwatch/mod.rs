// [LAYER: CORE]
//! **MEOW/ACC CreditWatch** — Independent Provider Ratings Agency orchestrator.
//!
//! Coordinates six-pillar non-linear credit evaluation (`CW-METH-2026.1`),
//! Rating Committee actions, independent CreditWatch surveillance, external evidence
//! dockets, and auditable institutional publications.

mod committee;
pub mod methodology;
pub mod publications;
mod queries;
mod service;

pub use self::service::CreditWatchService;
