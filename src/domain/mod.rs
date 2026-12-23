// [LAYER: DOMAIN]
//! Pure domain layer (0% I/O).
//! Contains entities, value objects, domain errors, 6-pillar telemetry contracts/codec, and formal `I*` interfaces.

pub mod auth;
pub mod billing;
pub mod chess;
pub mod creditwatch;
pub mod cua_vod;
pub mod errors;
pub mod interfaces;
pub mod orgs;
pub mod sovereign_bucket;
pub mod telemetry;
pub mod types;

pub use self::auth::*;
pub use self::billing::*;
pub use self::chess::*;
pub use self::creditwatch::*;
pub use self::cua_vod::*;
pub use self::errors::StudioError;
pub use self::interfaces::{
    D1GlxbShardCatalogRecord, D1ParityReport, D1PersistenceStats, D1TableParityRow, IObjectStore,
    IRateLimitCoordinator, IReleaseLedger, IUpstreamReleaseClient, ObjectCacheStats,
    ReleaseBoxFuture,
};
pub use self::orgs::*;
pub use self::sovereign_bucket::*;
pub use self::telemetry::*;
pub use self::types::{
    Arch, CatalogEntry, HealthSnapshot, RateLimitDecision, ReleaseAsset, ReleaseAuditEvent,
    ReleaseManifestRecord, ReleaseStatus, VerificationRequest, VerificationResult,
};
