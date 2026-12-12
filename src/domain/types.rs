// [LAYER: DOMAIN]
//! Pure domain value objects and aggregates for MEOW/ACC releases.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arch {
    Arm64,
    #[serde(rename = "x86_64")]
    X86_64,
}

impl Arch {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Arm64 => "arm64",
            Self::X86_64 => "x86_64",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReleaseStatus {
    OutNow,
    InTheLab,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub catalog: String,
    pub slug: String,
    pub name: String,
    pub line: String,
    pub status: ReleaseStatus,
    pub platform: String,
    pub href: String,
    pub field: String,
    pub ink: String,
    pub icon: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub filename: String,
    pub url: String,
    pub sha256: Option<String>,
    pub size: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReleaseManifestRecord {
    pub slug: String,
    pub tag: String,
    pub version: String,
    pub build: u64,
    pub payload: serde_json::Value,
    pub source: String,
    pub fetched_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseAuditEvent {
    pub id: String,
    pub slug: String,
    pub event_type: String,
    pub detail: String,
    pub request_id: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateLimitDecision {
    pub allowed: bool,
    pub remaining: usize,
    pub retry_after_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct VerificationRequest {
    pub arch: Option<Arch>,
    pub sha256: String,
    pub artifact: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationResult {
    pub slug: String,
    pub tag: String,
    pub arch: Arch,
    pub artifact: String,
    pub valid: bool,
    pub expected_sha256: Option<String>,
    pub provided_sha256: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthSnapshot {
    pub status: String,
    pub service: String,
    pub ledger_ready: bool,
    pub object_store_ready: bool,
    pub catalog_count: usize,
    pub cached_manifests: usize,
}
