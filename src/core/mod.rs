// [LAYER: CORE]
//! Application use-case orchestration layer.
//! Coordinates `domain` contracts and `infrastructure` adapters. Never imports `ui`.

mod auth_service;
mod billing_service;
pub mod chess;
pub mod creditwatch;
mod device_auth;
mod org_ops;
pub mod studio_service;
pub mod telemetry;

pub use self::chess::{
    ChessArenaOverview, ChessArenaService, ChessMatchView, ChessPlayerProfileView,
    ChessQueueStatusView,
};
pub use self::creditwatch::CreditWatchService;
pub use self::studio_service::StudioService;
pub use self::telemetry::kernel as telemetry_kernel;
pub use self::telemetry::sharded_export as telemetry_sharded_export;
pub use self::telemetry::{
    extract_canonical_error_codes, infer_crash_stage_from_event, is_valid_harness_trend_slug,
    resolve_crash_report, CuratedShardDescriptor, CuratedShardedBundleManifest, TelemetryKernel,
    TelemetryKernelConfig, TelemetryShardIngestSummary, CURATED_SHARDED_JSONB_SCHEMA_V1,
};
