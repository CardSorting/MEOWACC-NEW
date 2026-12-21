// [LAYER: DOMAIN]
//! Pure domain contracts for private backend/admin-only CUA Session VOD storage (0% I/O).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Lifecycle state of one private CUA Session VOD stored in `meowacc-cua-vods`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CuaVodBucketStatus {
    RecordingPending,
    Uploading,
    Available,
    Failed,
    Expired,
}

/// Persisted private manifest for one lightweight CUA Session VOD + synchronized action timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CuaVodBucketManifest {
    pub schema_version: u32,
    pub session_id: String,
    pub scope_key: String,
    pub status: CuaVodBucketStatus,
    pub container_format: String,
    pub capture_source: String,
    pub fps: u8,
    pub width: u32,
    pub height: u32,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub retention_days: u32,
    pub expires_at_ms: u64,
    pub size_bytes: Option<usize>,
    pub sha256: Option<String>,
    pub duration_ms: Option<u64>,
    pub timeline_bytes: Option<usize>,
    pub timeline_sha256: Option<String>,
    pub timeline_event_count: Option<usize>,
    pub diagnostics_summary: Option<Value>,
    pub failure_reason: Option<String>,
}

/// Request payload to initiate or idempotently resume a CUA Session VOD upload.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCuaVodSessionRequest {
    #[serde(alias = "session_id")]
    pub session_id: String,
    #[serde(default, alias = "scope_key")]
    pub scope_key: Option<String>,
    #[serde(default, alias = "container_format")]
    pub container_format: Option<String>,
    #[serde(default, alias = "capture_source")]
    pub capture_source: Option<String>,
    #[serde(default)]
    pub fps: Option<u8>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default, alias = "retention_days")]
    pub retention_days: Option<u32>,
}

/// Request payload to finalize a chunked CUA Session VOD upload after SHA-256 & container checks.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompleteCuaVodSessionRequest {
    #[serde(alias = "expected_size_bytes")]
    pub expected_size_bytes: usize,
    #[serde(alias = "expected_sha256")]
    pub expected_sha256: String,
    #[serde(default, alias = "duration_ms")]
    pub duration_ms: Option<u64>,
}
