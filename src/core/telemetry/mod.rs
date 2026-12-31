// [LAYER: CORE]
//! Modular Telemetry Core (`src/core/telemetry/`).
//!
//! Structured following MEOW/ACC Joyzoning Layer 4 (`CORE`) conventions:
//! - `kernel/`: streaming kernel, dedup/overlay, live rollups, striped/pooled ingest & GLXB queries
//! - `market/`: CoinMarketCap snapshot, harnesses, categories, attribution methods & analytics
//! - `rankings/`: 6-pillar Empirical Bayes scoring, trends, economics & curated views
//! - `sharded_export`: 11-shard GLXB v2 curated + category-clustered event bundle exporter

pub mod error_extractors;
pub mod kernel;
mod market;
mod rankings;
pub mod session_insights;
pub mod sharded_export;

pub use self::error_extractors::{
    extract_canonical_error_codes, infer_crash_stage_from_event, resolve_crash_report,
};
pub use self::kernel::{TelemetryKernel, TelemetryKernelConfig};
pub use self::market::is_valid_harness_trend_slug;
pub use self::sharded_export::{
    CuratedShardDescriptor, CuratedShardedBundleManifest, TelemetryShardIngestSummary,
    CURATED_SHARDED_JSONB_SCHEMA_V1,
};
