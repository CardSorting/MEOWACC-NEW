// [LAYER: CORE]
//! Backend & admin-only private CUA Session VOD orchestrator backed by `IObjectStore`
//! under an isolated `private/cua-vods/` prefix. Mirrors Cloudflare Worker `CUA_VOD_BUCKET`
//! (`meowacc-cua-vods`) with chunked resumable upload, fail-closed MP4/fMP4/WebM validation,
//! synchronized scrubbed JSONL timelines, RFC 7233 range reads, and TTL sweeping.

use std::sync::Arc;

use chrono::Utc;
use serde_json::{json, Value};

use crate::domain::{
    CompleteCuaVodSessionRequest, CreateCuaVodSessionRequest, CuaVodBucketManifest,
    CuaVodBucketStatus, IObjectStore, StudioError,
};
use crate::plumbing::cua_vod_codec::{
    contains_raw_cua_vod_secret, decompress_gzip_bounded, normalize_cua_vod_container_format,
    parse_cua_vod_range_header, validate_cua_vod_container_bytes, validate_cua_vod_session_id,
    MAX_CUA_VOD_BYTES, MAX_CUA_VOD_PARTS, MAX_CUA_VOD_PART_BYTES, MAX_CUA_VOD_TIMELINE_BYTES,
};
use crate::plumbing::{constant_time_eq, sha256_hex, StripedLocks};

pub const CUA_VOD_BUCKET_NAME: &str = "meowacc-cua-vods";
const META_PREFIX: &str = "private/cua-vods/meta/";
const MEDIA_PREFIX: &str = "private/cua-vods/media/";
const TIMELINE_PREFIX: &str = "private/cua-vods/timelines/";
const STAGING_PREFIX: &str = "private/cua-vods/staging/";
const STALE_STAGING_TTL_MS: u64 = 4 * 60 * 60 * 1000;

/// Byte-range media slice returned by `CuaVodBucketService::read_media_slice`.
#[derive(Debug, Clone)]
pub struct CuaVodMediaSlice {
    pub bytes: Vec<u8>,
    pub content_type: String,
    pub sha256: Option<String>,
    pub range: Option<(usize, usize)>,
    pub total_size: usize,
}

#[derive(Clone)]
pub struct CuaVodBucketService {
    object_store: Arc<dyn IObjectStore>,
    locks: Arc<StripedLocks<32>>,
}

impl CuaVodBucketService {
    pub fn new(object_store: Arc<dyn IObjectStore>) -> Self {
        Self {
            object_store,
            locks: Arc::new(StripedLocks::new()),
        }
    }

    fn meta_key(session_id: &str) -> String {
        format!("{META_PREFIX}{session_id}.json")
    }

    fn media_key(session_id: &str, container_format: &str) -> String {
        let ext = if container_format.starts_with("video/webm") {
            "webm"
        } else {
            "mp4"
        };
        format!("{MEDIA_PREFIX}{session_id}.{ext}")
    }

    fn timeline_key(session_id: &str) -> String {
        format!("{TIMELINE_PREFIX}{session_id}.jsonl")
    }

    fn staging_prefix(session_id: &str) -> String {
        format!("{STAGING_PREFIX}{session_id}/")
    }

    fn staging_part_key(session_id: &str, part_number: u32) -> String {
        format!("{STAGING_PREFIX}{session_id}/part_{part_number:06}.bin")
    }

    fn load_manifest(&self, session_id: &str) -> Result<Option<CuaVodBucketManifest>, StudioError> {
        let Some(raw) = self.object_store.get_bytes(&Self::meta_key(session_id))? else {
            return Ok(None);
        };
        let manifest = serde_json::from_slice(&raw)
            .map_err(|e| StudioError::Internal(format!("corrupt CUA VOD manifest: {e}")))?;
        Ok(Some(manifest))
    }

    fn save_manifest(&self, manifest: &CuaVodBucketManifest) -> Result<(), StudioError> {
        let bytes = serde_json::to_vec(manifest)
            .map_err(|e| StudioError::Internal(format!("serialize CUA VOD manifest: {e}")))?;
        self.object_store
            .put_bytes(&Self::meta_key(&manifest.session_id), &bytes)
    }

    pub fn list_staged_parts(&self, session_id: &str) -> Result<(Vec<u32>, usize), StudioError> {
        let prefix = Self::staging_prefix(session_id);
        let keys = self.object_store.list_prefix(&prefix);
        let mut parts = Vec::new();
        let mut total_bytes = 0usize;
        for key in keys {
            if let Some(num_str) = key
                .rsplit('/')
                .next()
                .and_then(|n| n.strip_prefix("part_"))
                .and_then(|r| r.strip_suffix(".bin"))
            {
                if let Ok(n) = num_str.parse::<u32>() {
                    if let Some(b) = self.object_store.get_bytes(&key)? {
                        total_bytes = total_bytes.saturating_add(b.len());
                    }
                    parts.push(n);
                }
            }
        }
        parts.sort_unstable();
        Ok((parts, total_bytes))
    }

    fn delete_staged_parts(&self, session_id: &str) -> Result<usize, StudioError> {
        let prefix = Self::staging_prefix(session_id);
        let keys = self.object_store.list_prefix(&prefix);
        let mut deleted = 0usize;
        for key in keys {
            if self.object_store.delete_key(&key)? {
                deleted += 1;
            }
        }
        Ok(deleted)
    }

    pub fn create_or_resume_session(
        &self,
        req: CreateCuaVodSessionRequest,
    ) -> Result<(Value, bool), StudioError> {
        let session_id =
            validate_cua_vod_session_id(&req.session_id).map_err(StudioError::BadRequest)?;
        let container_format = normalize_cua_vod_container_format(
            req.container_format.as_deref().unwrap_or("video/mp4"),
        )
        .map_err(StudioError::BadRequest)?
        .to_string();

        if let Some(existing) = self.load_manifest(&session_id)? {
            if existing.status == CuaVodBucketStatus::Available {
                return Ok((
                    json!({
                        "bucket": CUA_VOD_BUCKET_NAME,
                        "session": existing,
                        "uploadedParts": [],
                        "partSizeBytes": MAX_CUA_VOD_PART_BYTES,
                        "maxSizeBytes": MAX_CUA_VOD_BYTES,
                        "alreadyAvailable": true
                    }),
                    false,
                ));
            }
            let (parts, _) = self.list_staged_parts(&session_id)?;
            return Ok((
                json!({
                    "bucket": CUA_VOD_BUCKET_NAME,
                    "session": existing,
                    "uploadedParts": parts,
                    "partSizeBytes": MAX_CUA_VOD_PART_BYTES,
                    "maxSizeBytes": MAX_CUA_VOD_BYTES,
                    "alreadyAvailable": false
                }),
                false,
            ));
        }

        let now_ms = Utc::now().timestamp_millis().max(0) as u64;
        let retention_days = req.retention_days.unwrap_or(30).clamp(1, 90);
        let manifest = CuaVodBucketManifest {
            schema_version: 1,
            session_id: session_id.clone(),
            scope_key: req
                .scope_key
                .unwrap_or_else(|| "workspace:global".to_string())
                .chars()
                .take(128)
                .collect(),
            status: CuaVodBucketStatus::RecordingPending,
            container_format,
            capture_source: req
                .capture_source
                .unwrap_or_else(|| "heav3ns_cua_lightweight".to_string())
                .chars()
                .take(64)
                .collect(),
            fps: req.fps.unwrap_or(2).clamp(1, 15),
            width: req.width.unwrap_or(1280).clamp(160, 3840),
            height: req.height.unwrap_or(800).clamp(120, 2160),
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
            retention_days,
            expires_at_ms: now_ms.saturating_add(u64::from(retention_days) * 86_400_000),
            size_bytes: None,
            sha256: None,
            duration_ms: None,
            timeline_bytes: None,
            timeline_sha256: None,
            timeline_event_count: None,
            diagnostics_summary: None,
            failure_reason: None,
        };
        self.save_manifest(&manifest)?;
        Ok((
            json!({
                "bucket": CUA_VOD_BUCKET_NAME,
                "session": manifest,
                "uploadedParts": [],
                "partSizeBytes": MAX_CUA_VOD_PART_BYTES,
                "maxSizeBytes": MAX_CUA_VOD_BYTES,
                "alreadyAvailable": false
            }),
            true,
        ))
    }

    pub fn upload_part(
        &self,
        raw_session_id: &str,
        part_number: u32,
        bytes: &[u8],
        declared_sha256: Option<&str>,
    ) -> Result<Value, StudioError> {
        let session_id =
            validate_cua_vod_session_id(raw_session_id).map_err(StudioError::BadRequest)?;
        let _guard = self.locks.lock_key(&session_id);
        if part_number == 0 || part_number > MAX_CUA_VOD_PARTS {
            return Err(StudioError::BadRequest(format!(
                "part_number must be 1..={MAX_CUA_VOD_PARTS}"
            )));
        }
        if bytes.is_empty() || bytes.len() > MAX_CUA_VOD_PART_BYTES {
            return Err(StudioError::BadRequest(format!(
                "part size must be 1..={MAX_CUA_VOD_PART_BYTES} bytes"
            )));
        }
        let mut manifest = self
            .load_manifest(&session_id)?
            .ok_or_else(|| StudioError::NotFound(format!("session '{session_id}' not found")))?;
        if manifest.status == CuaVodBucketStatus::Available {
            return Err(StudioError::BadRequest(
                "session already completed".to_string(),
            ));
        }

        let actual_sha = sha256_hex(bytes);
        if let Some(expected) = declared_sha256.map(str::trim).filter(|s| !s.is_empty()) {
            let exp_lower = expected.to_ascii_lowercase();
            if exp_lower.len() != 64
                || !exp_lower.chars().all(|c| c.is_ascii_hexdigit())
                || !constant_time_eq(exp_lower.as_bytes(), actual_sha.as_bytes())
            {
                return Err(StudioError::BadRequest("part sha256 mismatch".to_string()));
            }
        }

        let (_, staged_bytes) = self.list_staged_parts(&session_id)?;
        if staged_bytes.saturating_add(bytes.len()) > MAX_CUA_VOD_BYTES {
            return Err(StudioError::BadRequest(format!(
                "cumulative session size exceeds {MAX_CUA_VOD_BYTES} bytes"
            )));
        }

        self.object_store
            .put_bytes(&Self::staging_part_key(&session_id, part_number), bytes)?;
        manifest.status = CuaVodBucketStatus::Uploading;
        manifest.updated_at_ms = Utc::now().timestamp_millis().max(0) as u64;
        self.save_manifest(&manifest)?;

        let (uploaded_parts, _) = self.list_staged_parts(&session_id)?;
        Ok(json!({
            "sessionId": session_id,
            "partNumber": part_number,
            "partBytes": bytes.len(),
            "partSha256": actual_sha,
            "uploadedParts": uploaded_parts
        }))
    }

    pub fn complete_session(
        &self,
        raw_session_id: &str,
        req: CompleteCuaVodSessionRequest,
    ) -> Result<(Value, bool), StudioError> {
        let session_id =
            validate_cua_vod_session_id(raw_session_id).map_err(StudioError::BadRequest)?;
        let _guard = self.locks.lock_key(&session_id);
        let expected_sha = req.expected_sha256.trim().to_ascii_lowercase();
        if expected_sha.len() != 64 || !expected_sha.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(StudioError::BadRequest(
                "64-hex expectedSha256 is required".to_string(),
            ));
        }
        if req.expected_size_bytes < 32 || req.expected_size_bytes > MAX_CUA_VOD_BYTES {
            return Err(StudioError::BadRequest(
                "expectedSizeBytes out of bounds".to_string(),
            ));
        }
        let mut manifest = self
            .load_manifest(&session_id)?
            .ok_or_else(|| StudioError::NotFound(format!("session '{session_id}' not found")))?;

        if manifest.status == CuaVodBucketStatus::Available {
            if manifest.sha256.as_deref() == Some(expected_sha.as_str())
                && manifest.size_bytes == Some(req.expected_size_bytes)
            {
                return Ok((
                    json!({
                        "bucket": CUA_VOD_BUCKET_NAME,
                        "session": manifest,
                        "deduplicated": true
                    }),
                    false,
                ));
            }
            return Err(StudioError::BadRequest(
                "session already completed with different digest".to_string(),
            ));
        }

        let (parts, preflight_bytes) = self.list_staged_parts(&session_id)?;
        if parts.is_empty() {
            return Err(StudioError::BadRequest("zero parts uploaded".to_string()));
        }
        for (idx, part_num) in parts.iter().enumerate() {
            if *part_num != (idx as u32 + 1) {
                return Err(StudioError::BadRequest(format!(
                    "missing contiguous upload part {} before part {part_num}",
                    idx + 1
                )));
            }
        }
        if preflight_bytes != req.expected_size_bytes {
            let _ = self.delete_staged_parts(&session_id);
            return Err(StudioError::BadRequest(format!(
                "size mismatch: assembled {preflight_bytes} bytes, expected {}",
                req.expected_size_bytes
            )));
        }

        let mut assembled = Vec::with_capacity(req.expected_size_bytes);
        for part_num in &parts {
            let key = Self::staging_part_key(&session_id, *part_num);
            let chunk = self.object_store.get_bytes(&key)?.ok_or_else(|| {
                StudioError::BadRequest(format!("staged part {part_num} missing"))
            })?;
            assembled.extend_from_slice(&chunk);
        }

        let actual_sha = sha256_hex(&assembled);
        if !constant_time_eq(expected_sha.as_bytes(), actual_sha.as_bytes()) {
            let _ = self.delete_staged_parts(&session_id);
            return Err(StudioError::BadRequest(format!(
                "sha256 mismatch: expected {expected_sha}, actual {actual_sha}"
            )));
        }
        if let Err(err) = validate_cua_vod_container_bytes(&manifest.container_format, &assembled) {
            let _ = self.delete_staged_parts(&session_id);
            manifest.status = CuaVodBucketStatus::Failed;
            manifest.failure_reason = Some(err.clone());
            manifest.updated_at_ms = Utc::now().timestamp_millis().max(0) as u64;
            let _ = self.save_manifest(&manifest);
            return Err(StudioError::BadRequest(err));
        }

        let target_key = Self::media_key(&session_id, &manifest.container_format);
        self.object_store.put_bytes(&target_key, &assembled)?;
        let _ = self.delete_staged_parts(&session_id);

        manifest.status = CuaVodBucketStatus::Available;
        manifest.size_bytes = Some(assembled.len());
        manifest.sha256 = Some(actual_sha);
        manifest.duration_ms = req.duration_ms;
        manifest.failure_reason = None;
        manifest.updated_at_ms = Utc::now().timestamp_millis().max(0) as u64;
        self.save_manifest(&manifest)?;

        Ok((
            json!({
                "bucket": CUA_VOD_BUCKET_NAME,
                "session": manifest,
                "deduplicated": false
            }),
            true,
        ))
    }

    pub fn upload_timeline(
        &self,
        raw_session_id: &str,
        wire_bytes: &[u8],
        expected_sha256: &str,
        is_gzip: bool,
    ) -> Result<Value, StudioError> {
        let session_id =
            validate_cua_vod_session_id(raw_session_id).map_err(StudioError::BadRequest)?;
        let _guard = self.locks.lock_key(&session_id);
        if wire_bytes.is_empty() || wire_bytes.len() > MAX_CUA_VOD_TIMELINE_BYTES {
            return Err(StudioError::BadRequest(format!(
                "timeline size must be 1..={MAX_CUA_VOD_TIMELINE_BYTES} bytes"
            )));
        }
        let expected = expected_sha256.trim().to_ascii_lowercase();
        if expected.len() != 64 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(StudioError::BadRequest(
                "64-hex x-heav3ns-payload-sha256 required".to_string(),
            ));
        }
        let wire_sha = sha256_hex(wire_bytes);
        if !constant_time_eq(expected.as_bytes(), wire_sha.as_bytes()) {
            return Err(StudioError::BadRequest(
                "timeline sha256 mismatch".to_string(),
            ));
        }
        let owned_inflated: Vec<u8>;
        let bytes: &[u8] = if is_gzip {
            owned_inflated = decompress_gzip_bounded(wire_bytes, MAX_CUA_VOD_TIMELINE_BYTES)
                .map_err(StudioError::BadRequest)?;
            &owned_inflated
        } else {
            wire_bytes
        };
        if contains_raw_cua_vod_secret(bytes) {
            return Err(StudioError::Forbidden(
                "unredacted_secret_rejected: CUA VOD timeline blocked fail-closed".to_string(),
            ));
        }
        let text = std::str::from_utf8(bytes).map_err(|_| {
            StudioError::BadRequest("timeline must be valid UTF-8 JSONL".to_string())
        })?;
        let mut event_count = 0usize;
        let mut diagnostics_summary: Option<Value> = None;
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let parsed: Value = serde_json::from_str(trimmed).map_err(|_| {
                StudioError::BadRequest("invalid JSONL line in timeline".to_string())
            })?;
            if parsed.get("kind").and_then(Value::as_str) == Some("diagnostics_summary") {
                if let Some(summary) = parsed.get("summary") {
                    diagnostics_summary = Some(summary.clone());
                }
            }
            event_count += 1;
        }

        let stored_sha = if is_gzip { sha256_hex(bytes) } else { wire_sha };
        let mut manifest = self
            .load_manifest(&session_id)?
            .ok_or_else(|| StudioError::NotFound(format!("session '{session_id}' not found")))?;
        self.object_store
            .put_bytes(&Self::timeline_key(&session_id), bytes)?;
        manifest.timeline_bytes = Some(bytes.len());
        manifest.timeline_sha256 = Some(stored_sha.clone());
        manifest.timeline_event_count = Some(event_count);
        if let Some(summary) = diagnostics_summary {
            manifest.diagnostics_summary = Some(summary);
        }
        manifest.updated_at_ms = Utc::now().timestamp_millis().max(0) as u64;
        self.save_manifest(&manifest)?;

        Ok(json!({
            "bucket": CUA_VOD_BUCKET_NAME,
            "sessionId": session_id,
            "timelineSha256": stored_sha,
            "wireBytes": wire_bytes.len(),
            "timelineBytes": bytes.len(),
            "compressed": is_gzip,
            "eventCount": event_count
        }))
    }

    pub fn get_session(&self, raw_session_id: &str) -> Result<CuaVodBucketManifest, StudioError> {
        let session_id =
            validate_cua_vod_session_id(raw_session_id).map_err(StudioError::BadRequest)?;
        self.load_manifest(&session_id)?
            .ok_or_else(|| StudioError::NotFound(format!("session '{session_id}' not found")))
    }

    pub fn list_sessions(
        &self,
        status_filter: Option<&str>,
        limit: usize,
    ) -> Result<Value, StudioError> {
        let cap = limit.clamp(1, 200);
        let filter = status_filter.map(|s| s.trim().to_ascii_lowercase());
        let keys = self.object_store.list_prefix(META_PREFIX);
        let mut sessions = Vec::new();
        let mut total_bytes = 0usize;
        for key in keys {
            if let Some(raw) = self.object_store.get_bytes(&key)? {
                if let Ok(m) = serde_json::from_slice::<CuaVodBucketManifest>(&raw) {
                    if let Some(ref f) = filter {
                        let status_json = serde_json::to_string(&m.status).unwrap_or_default();
                        if !f.is_empty() && status_json.trim_matches('"') != f {
                            continue;
                        }
                    }
                    total_bytes = total_bytes
                        .saturating_add(m.size_bytes.unwrap_or(0))
                        .saturating_add(m.timeline_bytes.unwrap_or(0));
                    sessions.push(m);
                }
            }
        }
        sessions.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
        sessions.truncate(cap);
        Ok(json!({
            "bucket": CUA_VOD_BUCKET_NAME,
            "scope": "admin-backend-only",
            "totalSessions": sessions.len(),
            "totalBytes": total_bytes,
            "sessions": sessions
        }))
    }

    pub fn get_timeline(
        &self,
        raw_session_id: &str,
    ) -> Result<(Vec<u8>, Option<String>), StudioError> {
        let session_id =
            validate_cua_vod_session_id(raw_session_id).map_err(StudioError::BadRequest)?;
        let now_ms = Utc::now().timestamp_millis().max(0) as u64;
        if let Some(m) = self.load_manifest(&session_id)? {
            if m.status == CuaVodBucketStatus::Expired || now_ms >= m.expires_at_ms {
                return Err(StudioError::NotFound("vod_expired".to_string()));
            }
        }
        let bytes = self
            .object_store
            .get_bytes(&Self::timeline_key(&session_id))?
            .ok_or_else(|| StudioError::NotFound("timeline not found".to_string()))?;
        let sha = self
            .load_manifest(&session_id)?
            .and_then(|m| m.timeline_sha256);
        Ok((bytes, sha))
    }

    pub fn read_media_slice(
        &self,
        raw_session_id: &str,
        range_header: Option<&str>,
    ) -> Result<CuaVodMediaSlice, StudioError> {
        let manifest = self.get_session(raw_session_id)?;
        let now_ms = Utc::now().timestamp_millis().max(0) as u64;
        if manifest.status == CuaVodBucketStatus::Expired || now_ms >= manifest.expires_at_ms {
            return Err(StudioError::NotFound("vod_expired".to_string()));
        }
        if manifest.status != CuaVodBucketStatus::Available {
            return Err(StudioError::NotFound("VOD not available".to_string()));
        }
        let bytes = self
            .object_store
            .get_bytes(&Self::media_key(
                &manifest.session_id,
                &manifest.container_format,
            ))?
            .ok_or_else(|| StudioError::NotFound("VOD media object missing".to_string()))?;
        let total = bytes.len();
        if let Some(rh) = range_header {
            let (start, end) = parse_cua_vod_range_header(rh, total)
                .ok_or_else(|| StudioError::BadRequest(format!("invalid_range:{total}")))?;
            return Ok(CuaVodMediaSlice {
                bytes: bytes[start..=end].to_vec(),
                content_type: manifest.container_format,
                sha256: manifest.sha256,
                range: Some((start, end)),
                total_size: total,
            });
        }
        Ok(CuaVodMediaSlice {
            bytes,
            content_type: manifest.container_format,
            sha256: manifest.sha256,
            range: None,
            total_size: total,
        })
    }

    pub fn delete_session(&self, raw_session_id: &str) -> Result<bool, StudioError> {
        let session_id =
            validate_cua_vod_session_id(raw_session_id).map_err(StudioError::BadRequest)?;
        let _guard = self.locks.lock_key(&session_id);
        let existed = self.load_manifest(&session_id)?.is_some();
        let _ = self.delete_staged_parts(&session_id);
        let _ = self
            .object_store
            .delete_key(&Self::media_key(&session_id, "video/mp4"));
        let _ = self
            .object_store
            .delete_key(&Self::media_key(&session_id, "video/webm"));
        let _ = self
            .object_store
            .delete_key(&Self::timeline_key(&session_id));
        let _ = self.object_store.delete_key(&Self::meta_key(&session_id));
        Ok(existed)
    }

    pub fn sweep_expired(&self) -> Result<Value, StudioError> {
        let now_ms = Utc::now().timestamp_millis().max(0) as u64;
        let keys = self.object_store.list_prefix(META_PREFIX);
        let mut expired_sessions = 0usize;
        let mut cleaned_staging_parts = 0usize;
        for key in keys {
            if let Some(raw) = self.object_store.get_bytes(&key)? {
                if let Ok(mut m) = serde_json::from_slice::<CuaVodBucketManifest>(&raw) {
                    let is_expired = now_ms >= m.expires_at_ms;
                    let is_stale = matches!(
                        m.status,
                        CuaVodBucketStatus::RecordingPending | CuaVodBucketStatus::Uploading
                    ) && now_ms.saturating_sub(m.updated_at_ms)
                        >= STALE_STAGING_TTL_MS;
                    if is_expired {
                        let _ = self
                            .object_store
                            .delete_key(&Self::media_key(&m.session_id, &m.container_format));
                        let _ = self
                            .object_store
                            .delete_key(&Self::timeline_key(&m.session_id));
                        cleaned_staging_parts += self.delete_staged_parts(&m.session_id)?;
                        m.status = CuaVodBucketStatus::Expired;
                        m.updated_at_ms = now_ms;
                        self.save_manifest(&m)?;
                        expired_sessions += 1;
                    } else if is_stale {
                        cleaned_staging_parts += self.delete_staged_parts(&m.session_id)?;
                        m.status = CuaVodBucketStatus::Failed;
                        m.failure_reason = Some("stale_upload_expired".to_string());
                        m.updated_at_ms = now_ms;
                        self.save_manifest(&m)?;
                    }
                }
            }
        }
        Ok(json!({
            "bucket": CUA_VOD_BUCKET_NAME,
            "swept": true,
            "expiredSessions": expired_sessions,
            "cleanedStagingParts": cleaned_staging_parts
        }))
    }
}
