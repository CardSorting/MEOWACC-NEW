// [LAYER: CORE]
//! Formal `CW-METH-2026.1` six-pillar non-linear credit rating methodology,
//! behavioral volatility penalty engine (with anti-double-counting correlation dampener),
//! evidence sufficiency gates, and automated surveillance trigger detection.

mod aggregation;
mod pillars;
mod scoring;
mod spec;
mod types;

pub use self::aggregation::aggregate_provider_telemetry;
pub use self::scoring::{collect_unique_triggers, evaluate_provider_credit};
pub use self::spec::{build_methodology_spec, default_separation_note};
pub use self::types::{AlgorithmicProviderAssessment, ProviderTelemetryEvidence};
