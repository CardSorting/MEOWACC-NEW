// [LAYER: CORE]
//! Backend & admin-only sovereign telemetry bucket orchestrator backed by `IObjectStore`
//! under a strictly isolated private prefix (`private/sovereign-telemetry/`).
//! Never exposed to public telemetry, rankings, or frontend endpoints.

use std::sync::Arc;

use chrono::Utc;

use crate::domain::{
    IObjectStore, SovereignBucketListResponse, SovereignBucketObjectMeta,
    SovereignBucketSyncReceipt, StudioError,
};
use crate::plumbing::{constant_time_eq, sha256_hex};

pub const SOVEREIGN_BUCKET_NAME: &str = "meowacc-sovereign-telemetry";
const PRIVATE_OBJECTS_PREFIX: &str = "private/sovereign-telemetry/objects/";
const PRIVATE_META_PREFIX: &str = "private/sovereign-telemetry/meta/";
pub const MAX_SOVEREIGN_OBJECT_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone)]
pub struct SovereignBucketService {
    object_store: Arc<dyn IObjectStore>,
}

impl SovereignBucketService {
    pub fn new(object_store: Arc<dyn IObjectStore>) -> Self {
        Self { object_store }
    }

    pub fn validate_object_key(raw: &str) -> Result<String, StudioError> {
        let trimmed = raw.trim().trim_start_matches('/');
        if trimmed.is_empty() || trimmed.len() > 256 {
            return Err(StudioError::BadRequest(
                "sovereign object key must be 1..=256 characters".to_string(),
            ));
        }
        if trimmed.contains("..") || trimmed.contains("//") || trimmed.contains('\\') {
            return Err(StudioError::BadRequest(
                "sovereign object key contains forbidden path traversal".to_string(),
            ));
        }
        if !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))
            || !trimmed
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric())
        {
            return Err(StudioError::BadRequest(
                "sovereign object key contains invalid characters".to_string(),
            ));
        }
        let lower = trimmed.to_ascii_lowercase();
        for forbidden in [
            ".vault_salt",
            "dp_budget",
            "quarantine",
            "consumed_approvals",
            ".tmp.",
        ] {
            if lower.contains(forbidden) {
                return Err(StudioError::BadRequest(format!(
                    "private local-only file '{forbidden}' is forbidden from bucket sync"
                )));
            }
        }
        let allowed_ext = lower.ends_with(".jsonl")
            || lower.ends_with(".json")
            || lower.ends_with(".jsonb")
            || lower.ends_with(".zst");
        if !allowed_ext {
            return Err(StudioError::BadRequest(
                "sovereign object key must end with .jsonl, .json, .jsonb, or .zst".to_string(),
            ));
        }
        Ok(trimmed.to_string())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sync_object(
        &self,
        raw_key: &str,
        bytes: &[u8],
        expected_sha256: &str,
        schema: &str,
        target_class: &str,
        compression_ratio: &str,
    ) -> Result<SovereignBucketSyncReceipt, StudioError> {
        let key = Self::validate_object_key(raw_key)?;
        if bytes.is_empty() {
            return Err(StudioError::BadRequest("empty sync payload".to_string()));
        }
        if bytes.len() > MAX_SOVEREIGN_OBJECT_BYTES {
            return Err(StudioError::BadRequest(format!(
                "sync payload exceeds {MAX_SOVEREIGN_OBJECT_BYTES} bytes"
            )));
        }

        let expected = expected_sha256.trim().to_ascii_lowercase();
        if expected.len() != 64 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(StudioError::BadRequest(
                "64-hex x-heav3ns-payload-sha256 header is required".to_string(),
            ));
        }
        let actual_sha = sha256_hex(bytes);
        if !constant_time_eq(expected.as_bytes(), actual_sha.as_bytes()) {
            return Err(StudioError::BadRequest(format!(
                "payload sha256 mismatch: expected {expected}, computed {actual_sha}"
            )));
        }

        if contains_raw_secret_material(bytes) {
            return Err(StudioError::Forbidden(
                "unredacted_secret_rejected: payload blocked fail-closed by admin bucket guard"
                    .to_string(),
            ));
        }

        let obj_key = format!("{PRIVATE_OBJECTS_PREFIX}{key}");
        let meta_key = format!("{PRIVATE_META_PREFIX}{key}.json");
        let now_ms = Utc::now().timestamp_millis().max(0) as u64;

        if let Some(existing_meta_bytes) = self.object_store.get_bytes(&meta_key)? {
            if let Ok(existing) =
                serde_json::from_slice::<SovereignBucketObjectMeta>(&existing_meta_bytes)
            {
                if existing.sha256 == actual_sha && self.object_store.exists(&obj_key) {
                    return Ok(SovereignBucketSyncReceipt {
                        bucket: SOVEREIGN_BUCKET_NAME.to_string(),
                        key,
                        sha256: actual_sha,
                        byte_size: bytes.len(),
                        deduplicated: true,
                        synced_at_ms: now_ms,
                    });
                }
            }
        }

        self.object_store.put_bytes(&obj_key, bytes)?;
        let meta = SovereignBucketObjectMeta {
            key: key.clone(),
            sha256: actual_sha.clone(),
            byte_size: bytes.len(),
            schema: sanitize_meta_value(schema, "heav3ns.sovereign_telemetry/v1", 96),
            target_class: sanitize_meta_value(target_class, "workstation_dense_14b_32b", 64),
            compression_ratio: sanitize_meta_value(compression_ratio, "1.0", 16),
            synced_at_ms: now_ms,
        };
        let meta_bytes = serde_json::to_vec(&meta)
            .map_err(|e| StudioError::Internal(format!("serialize bucket meta failed: {e}")))?;
        self.object_store.put_bytes(&meta_key, &meta_bytes)?;

        Ok(SovereignBucketSyncReceipt {
            bucket: SOVEREIGN_BUCKET_NAME.to_string(),
            key,
            sha256: actual_sha,
            byte_size: bytes.len(),
            deduplicated: false,
            synced_at_ms: now_ms,
        })
    }

    pub fn list_objects(
        &self,
        prefix: Option<&str>,
        limit: usize,
    ) -> Result<SovereignBucketListResponse, StudioError> {
        let clean_prefix = prefix.unwrap_or("").trim().trim_start_matches('/');
        if clean_prefix.contains("..") {
            return Err(StudioError::BadRequest("invalid prefix".to_string()));
        }
        let capped = limit.clamp(1, 500);
        let search_prefix = format!("{PRIVATE_META_PREFIX}{clean_prefix}");
        let mut keys = self.object_store.list_prefix(&search_prefix);
        keys.sort();

        let mut objects = Vec::new();
        let mut total_bytes = 0usize;
        for meta_key in keys.into_iter().take(capped) {
            if let Some(raw) = self.object_store.get_bytes(&meta_key)? {
                if let Ok(meta) = serde_json::from_slice::<SovereignBucketObjectMeta>(&raw) {
                    total_bytes = total_bytes.saturating_add(meta.byte_size);
                    objects.push(meta);
                }
            }
        }
        Ok(SovereignBucketListResponse {
            bucket: SOVEREIGN_BUCKET_NAME.to_string(),
            scope: "admin-backend-only".to_string(),
            total_objects: objects.len(),
            total_bytes,
            objects,
        })
    }

    pub fn get_object(
        &self,
        raw_key: &str,
    ) -> Result<(Vec<u8>, Option<SovereignBucketObjectMeta>), StudioError> {
        let key = Self::validate_object_key(raw_key)?;
        let obj_key = format!("{PRIVATE_OBJECTS_PREFIX}{key}");
        let meta_key = format!("{PRIVATE_META_PREFIX}{key}.json");
        let bytes = self
            .object_store
            .get_bytes(&obj_key)?
            .ok_or_else(|| StudioError::NotFound(format!("sovereign object '{key}' not found")))?;
        let meta = self
            .object_store
            .get_bytes(&meta_key)?
            .and_then(|raw| serde_json::from_slice::<SovereignBucketObjectMeta>(&raw).ok());
        Ok((bytes, meta))
    }

    pub fn delete_object(&self, raw_key: &str) -> Result<bool, StudioError> {
        let key = Self::validate_object_key(raw_key)?;
        let obj_key = format!("{PRIVATE_OBJECTS_PREFIX}{key}");
        let meta_key = format!("{PRIVATE_META_PREFIX}{key}.json");
        let d1 = self.object_store.delete_key(&obj_key)?;
        let d2 = self.object_store.delete_key(&meta_key)?;
        Ok(d1 || d2)
    }
}

fn sanitize_meta_value(raw: &str, fallback: &str, max_len: usize) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))
        .take(max_len)
        .collect();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

fn contains_raw_secret_material(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes);
    let openai_prefix = ["sk", "-proj-"].concat();
    let pem_marker = ["-----BEGIN ", "PRIVATE KEY-----"].concat();
    if text.contains(&openai_prefix) || text.contains(&pem_marker) {
        return true;
    }
    let aws_prefix = ["AK", "IA"].concat();
    if let Some(idx) = text.find(&aws_prefix) {
        let tail = &text[idx + 4..];
        if tail.len() >= 16
            && tail
                .bytes()
                .take(16)
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            return true;
        }
    }
    false
}
