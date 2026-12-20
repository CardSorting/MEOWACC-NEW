// [LAYER: DOMAIN]
//! Pure domain contracts for backend & admin-only sovereign telemetry bucket storage (0% I/O).

use serde::{Deserialize, Serialize};

/// Metadata stored alongside each synced sovereign telemetry vault object in private R2 storage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SovereignBucketObjectMeta {
    pub key: String,
    pub sha256: String,
    pub byte_size: usize,
    pub schema: String,
    pub target_class: String,
    pub compression_ratio: String,
    pub synced_at_ms: u64,
}

/// Receipt emitted by `POST /api/admin/sovereign-telemetry/sync`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SovereignBucketSyncReceipt {
    pub bucket: String,
    pub key: String,
    pub sha256: String,
    pub byte_size: usize,
    pub deduplicated: bool,
    pub synced_at_ms: u64,
}

/// Admin-only bucket inventory response (`GET /api/admin/sovereign-telemetry/objects`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SovereignBucketListResponse {
    pub bucket: String,
    pub scope: String,
    pub total_objects: usize,
    pub total_bytes: usize,
    pub objects: Vec<SovereignBucketObjectMeta>,
}
