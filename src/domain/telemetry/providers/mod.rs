// [LAYER: DOMAIN]
//! Canonical Provider & Model Factory for MEOW/ACC Telemetry Rankings.
//!
//! Mirrors the `dreambees-alpha` factory architecture (`IRankingProviderAdapter` +
//! `RankingProviderFactory` + per-provider modules) so every provider and model
//! entering `HEAV3NS-MICRO` ingestion, curated ranking projections, economics
//! frontiers, and frontend charts shares a single authoritative registry.

pub mod anthropic;
pub mod coding_gateways;
pub mod deepseek;
pub mod factory;
pub mod frontier_labs;
pub mod gemini;
pub mod hubs;
pub mod local;
pub mod mistral;
pub mod openai;
pub mod qwen;
pub mod types;
pub mod xai;

pub use self::factory::{global_ranking_provider_factory, RankingProviderFactory};
pub use self::types::{
    humanize_model_slug, IRankingProviderAdapter, RankingModelDescriptor,
    RankingProviderDescriptor, RankingProviderTier, RankingWireProtocol, ResolvedRankingModel,
};
