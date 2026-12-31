// [LAYER: DOMAIN]
//! Canonical AI Coding Harness Factory for MEOW/ACC Ecosystem Telemetry.
//!
//! Mirrors `providers::RankingProviderFactory` (`IRankingHarnessAdapter` +
//! `RankingHarnessFactory` + granular family submodules) and embeds auto-identification
//! fingerprints (`client_signatures`, `extension_ids`, `tool_fingerprints`, `env_markers`,
//! `match_priority`) directly on every adapter so adding a harness to the Factory
//! automatically wires its auto-classifier, provider inference, MCP setup, and UI pages.

pub mod ai_ides;
pub mod classifier;
pub mod cli_agents;
pub mod cloud_custom;
pub mod factory;
pub mod ide_extensions;
pub mod native;
pub mod provider_classifier;
pub mod types;

pub use self::classifier::{
    classify_harness, extract_os_and_arch, extract_semver_from_token, HarnessCandidateMatch,
    HarnessClassification, HarnessClassificationSignals, HarnessClassificationSource,
};
pub use self::factory::{
    global_ranking_harness_factory, is_placeholder_harness, RankingHarnessFactory,
};
pub use self::provider_classifier::{
    classify_provider_and_model, infer_billing_kind, sanitize_api_host, ProviderClassification,
    ProviderClassificationSignals, ProviderClassificationSource,
};
pub use self::types::{
    descriptor_from_spec, HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec,
    HarnessSyncTransport, IRankingHarnessAdapter, RankingHarnessDescriptor, ResolvedHarness,
    StaticHarnessAdapter,
};
