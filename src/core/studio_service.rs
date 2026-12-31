// [LAYER: CORE]
//! StudioService orchestrator for MEOW/ACC catalog, manifest caching, verification, and telemetry.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::core::chess::ChessArenaService;
use crate::core::creditwatch::CreditWatchService;
use crate::core::sovereign_bucket_service::SovereignBucketService;
use crate::core::telemetry::kernel::{DeduplicationRing, TelemetryKernel, TelemetryKernelConfig};
use crate::domain::{
    Arch, CatalogEntry, DataTier, DeviceBindingManifest, HealthSnapshot, Heav3nsSyncReport,
    IHeav3nsReceiptSyncer, IObjectStore, IRateLimitCoordinator, IReleaseLedger,
    IUpstreamReleaseClient, RateLimitDecision, ReleaseAuditEvent, ReleaseManifestRecord,
    ReleaseStatus, StudioError, VerificationRequest, VerificationResult,
};
use crate::plumbing::{constant_time_eq, sha256_hex, SharedState, StripedLocks};

const DEFAULT_MANIFEST_TTL_SECS: u64 = 60;

#[derive(Debug, Clone)]
pub(crate) struct PendingDeviceAuth {
    pub device_code: String,
    pub user_code: String,
    pub device_label: String,
    pub expires_at: DateTime<Utc>,
    pub approved_binding: Option<DeviceBindingManifest>,
}

#[derive(Clone)]
pub struct StudioService {
    ledger: Arc<dyn IReleaseLedger>,
    object_store: Arc<dyn IObjectStore>,
    upstream: Arc<dyn IUpstreamReleaseClient>,
    rate_limiter: Arc<dyn IRateLimitCoordinator>,
    telemetry: TelemetryKernel,
    creditwatch: CreditWatchService,
    chess: ChessArenaService,
    sovereign_bucket: SovereignBucketService,
    heav3ns_syncer: Option<Arc<dyn IHeav3nsReceiptSyncer>>,
    ui_dist_dir: Option<PathBuf>,
    manifest_ttl: Duration,
    pro_desk_key: Option<String>,
    admin_telemetry_secret: Option<String>,
    pending_devices: Arc<Mutex<HashMap<String, PendingDeviceAuth>>>,
    account_insights_locks: Arc<StripedLocks<32>>,
    account_insights_dedup: SharedState<DeduplicationRing>,
}

impl StudioService {
    pub fn new(
        ledger: Arc<dyn IReleaseLedger>,
        object_store: Arc<dyn IObjectStore>,
        upstream: Arc<dyn IUpstreamReleaseClient>,
        rate_limiter: Arc<dyn IRateLimitCoordinator>,
    ) -> Self {
        Self::with_telemetry_config(
            ledger,
            object_store,
            upstream,
            rate_limiter,
            TelemetryKernelConfig::default(),
        )
    }

    pub fn with_telemetry_config(
        ledger: Arc<dyn IReleaseLedger>,
        object_store: Arc<dyn IObjectStore>,
        upstream: Arc<dyn IUpstreamReleaseClient>,
        rate_limiter: Arc<dyn IRateLimitCoordinator>,
        telemetry_config: TelemetryKernelConfig,
    ) -> Self {
        let telemetry = TelemetryKernel::new(
            Arc::clone(&ledger),
            Arc::clone(&object_store),
            telemetry_config,
        );
        let creditwatch = CreditWatchService::new(Arc::clone(&ledger), telemetry.clone());
        let chess = ChessArenaService::new(Arc::clone(&ledger));
        let sovereign_bucket = SovereignBucketService::new(Arc::clone(&object_store));
        let admin_telemetry_secret = std::env::var("MEOWACC_INTERNAL_SECRET")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let pro_desk_key = std::env::var("MEOWACC_PRO_API_KEY")
            .ok()
            .or_else(|| admin_telemetry_secret.clone())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let svc = Self {
            ledger,
            object_store,
            upstream,
            rate_limiter,
            telemetry,
            creditwatch,
            chess,
            sovereign_bucket,
            heav3ns_syncer: None,
            ui_dist_dir: None,
            manifest_ttl: Duration::from_secs(DEFAULT_MANIFEST_TTL_SECS),
            pro_desk_key,
            admin_telemetry_secret,
            pending_devices: Arc::new(Mutex::new(HashMap::new())),
            account_insights_locks: Arc::new(StripedLocks::new()),
            account_insights_dedup: SharedState::new(DeduplicationRing::new(65_536)),
        };
        let _ = svc.seed_default_catalog();
        svc
    }

    pub(crate) fn pending_devices(&self) -> &Arc<Mutex<HashMap<String, PendingDeviceAuth>>> {
        &self.pending_devices
    }

    pub(crate) fn account_insights_locks(&self) -> &StripedLocks<32> {
        &self.account_insights_locks
    }

    pub(crate) fn account_insights_dedup(&self) -> &SharedState<DeduplicationRing> {
        &self.account_insights_dedup
    }

    pub fn telemetry(&self) -> &TelemetryKernel {
        &self.telemetry
    }

    pub fn creditwatch(&self) -> &CreditWatchService {
        &self.creditwatch
    }

    pub fn chess(&self) -> &ChessArenaService {
        &self.chess
    }

    pub fn sovereign_bucket(&self) -> &SovereignBucketService {
        &self.sovereign_bucket
    }

    pub fn with_heav3ns_syncer(mut self, syncer: Arc<dyn IHeav3nsReceiptSyncer>) -> Self {
        self.heav3ns_syncer = Some(syncer);
        self
    }

    pub fn sync_heav3ns_receipts(&self) -> Result<Option<Heav3nsSyncReport>, StudioError> {
        let Some(syncer) = &self.heav3ns_syncer else {
            return Ok(None);
        };
        syncer.sync_default_workspaces()
    }

    /// Configures an explicit backend/admin-only secret (used in tests and isolated admin mode).
    pub fn with_admin_telemetry_secret(mut self, secret: impl Into<String>) -> Self {
        let trimmed = secret.into().trim().to_string();
        self.admin_telemetry_secret = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        self
    }

    /// Fail-closed verification of `MEOWACC_INTERNAL_SECRET` (>= 16 non-placeholder chars).
    pub fn verify_admin_backend_secret(&self, provided: Option<&str>) -> Result<(), StudioError> {
        let expected = self
            .admin_telemetry_secret
            .as_deref()
            .map(str::trim)
            .unwrap_or("");
        let lower = expected.to_ascii_lowercase();
        if expected.len() < 16
            || lower.contains("replace-with")
            || lower.contains("changeme")
            || expected.bytes().all(|b| b == b'0')
        {
            return Err(StudioError::Forbidden(
                "admin_secret_not_configured: MEOWACC_INTERNAL_SECRET (>= 16 chars) required"
                    .to_string(),
            ));
        }
        let supplied = provided.map(str::trim).unwrap_or("");
        if supplied.is_empty() || !constant_time_eq(expected.as_bytes(), supplied.as_bytes()) {
            return Err(StudioError::Unauthorized);
        }
        Ok(())
    }

    pub(crate) fn ledger(&self) -> &Arc<dyn IReleaseLedger> {
        &self.ledger
    }

    pub fn with_ui_dist_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.ui_dist_dir = Some(dir.into());
        self
    }

    pub fn ui_dist_dir(&self) -> Option<&PathBuf> {
        self.ui_dist_dir.as_ref()
    }

    pub fn with_manifest_ttl(mut self, ttl: Duration) -> Self {
        self.manifest_ttl = ttl;
        self
    }

    /// Configures an explicit Pro Desk API key (used by brokered-data tier enforcement and tests).
    pub fn with_pro_desk_key(mut self, key: impl Into<String>) -> Self {
        let trimmed = key.into().trim().to_string();
        self.pro_desk_key = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        self
    }

    /// Resolves caller entitlement (`PublicTape` vs. `ProDesk`) using constant-time key verification.
    /// Returns `(tier, strictly_enforced)`.
    pub fn resolve_data_tier(
        &self,
        provided_key: Option<&str>,
        requested_tier: Option<&str>,
    ) -> (DataTier, bool) {
        // Any provisioned Organization Desk Key (`meow_org_...`), active User Session (`meow_sess_...`),
        // or Scoped API Token (`meow_tok_...`) with `rankings:pro` automatically unlocks Pro Desk.
        if let Some(raw_key) = provided_key.map(str::trim).filter(|k| !k.is_empty()) {
            let key_hash = sha256_hex(raw_key.as_bytes());
            if self.ledger.find_org_by_desk_key_hash(&key_hash).is_some() {
                return (DataTier::ProDesk, self.pro_desk_key.is_some());
            }
            if let Ok(principal) = self.authenticate_token(raw_key, false) {
                if principal.permissions.iter().any(|p| p == "rankings:pro") {
                    return (DataTier::ProDesk, self.pro_desk_key.is_some());
                }
            }
        }

        if let Some(ref expected) = self.pro_desk_key {
            let valid = provided_key
                .map(str::trim)
                .filter(|k| !k.is_empty())
                .is_some_and(|k| constant_time_eq(expected.as_bytes(), k.as_bytes()));
            let tier = if valid {
                DataTier::ProDesk
            } else {
                DataTier::PublicTape
            };
            return (tier, true);
        }

        // Open local-studio mode: honor explicit `tier=public` preview requests so callers
        // can verify real server-side redaction without configuring a production desk key.
        let want_public = requested_tier
            .map(|t| t.trim().to_ascii_lowercase())
            .is_some_and(|t| t == "public" || t == "public_tape" || t == "free");
        if want_public {
            (DataTier::PublicTape, false)
        } else {
            (DataTier::ProDesk, false)
        }
    }

    fn seed_default_catalog(&self) -> Result<(), StudioError> {
        if self.ledger.get_catalog_entry("heav3ns-code").is_err() {
            self.ledger.upsert_catalog_entry(CatalogEntry {
                catalog: "MA-001".to_string(),
                slug: "heav3ns-code".to_string(),
                name: "HEAV3NS-CODE".to_string(),
                line: "A native workspace for LUMI. Tell it what you want, watch every step, approve before anything ships.".to_string(),
                status: ReleaseStatus::OutNow,
                platform: "macOS 14+".to_string(),
                href: "/code".to_string(),
                field: "#2849bc".to_string(),
                ink: "#f7faff".to_string(),
                icon: "/releases/heav3ns-code/app-icon.svg".to_string(),
            })?;
        }
        Ok(())
    }

    pub fn check_rate_limit(&self, client_key: &str) -> RateLimitDecision {
        self.rate_limiter.check_rate_limit(client_key)
    }

    pub fn list_catalog(&self) -> Vec<CatalogEntry> {
        self.ledger.list_catalog()
    }

    pub fn get_catalog_entry(&self, slug: &str) -> Result<CatalogEntry, StudioError> {
        self.ledger.get_catalog_entry(slug)
    }

    pub fn list_audit_events(&self, slug: &str, limit: usize) -> Vec<ReleaseAuditEvent> {
        self.ledger.list_audit_events(slug, limit)
    }

    pub fn health_snapshot(&self) -> HealthSnapshot {
        let ledger_ready = self.ledger.ping().is_ok();
        let object_store_ready = self.object_store.ping().is_ok();
        let catalog_count = self.ledger.list_catalog().len();
        let cached_manifests = self.ledger.count_cached_manifests();
        HealthSnapshot {
            status: if ledger_ready && object_store_ready {
                "ok".to_string()
            } else {
                "degraded".to_string()
            },
            service: "meowacc".to_string(),
            ledger_ready,
            object_store_ready,
            catalog_count,
            cached_manifests,
        }
    }

    pub async fn get_latest_manifest(
        &self,
        slug: &str,
        request_id: &str,
    ) -> Result<(serde_json::Value, bool), StudioError> {
        // Ensure the release exists in the catalog
        let _ = self.ledger.get_catalog_entry(slug)?;

        if let Some(cached) = self.ledger.get_manifest_snapshot(slug) {
            let age = Utc::now().signed_duration_since(cached.fetched_at);
            if age.num_seconds() >= 0 && (age.num_seconds() as u64) < self.manifest_ttl.as_secs() {
                return Ok((cached.payload, true));
            }
        }

        match self.upstream.fetch_latest_manifest(slug).await {
            Ok(payload) => {
                if validate_manifest_payload(&payload) {
                    let tag = payload
                        .get("tag")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unknown")
                        .to_string();
                    let version = payload
                        .get("version")
                        .and_then(|v| v.as_str())
                        .unwrap_or("0.0.0")
                        .to_string();
                    let build = payload.get("build").and_then(|v| v.as_u64()).unwrap_or(0);

                    let record = ReleaseManifestRecord {
                        slug: slug.to_string(),
                        tag: tag.clone(),
                        version,
                        build,
                        payload: payload.clone(),
                        source: "upstream".to_string(),
                        fetched_at: Utc::now(),
                    };
                    let _ = self.ledger.save_manifest_snapshot(record);
                    if let Ok(bytes) = serde_json::to_vec(&payload) {
                        let _ = self
                            .object_store
                            .put_bytes(&format!("manifests/{slug}/latest.json"), &bytes);
                    }
                    let _ = self.ledger.record_audit_event(ReleaseAuditEvent {
                        id: Uuid::new_v4().to_string(),
                        slug: slug.to_string(),
                        event_type: "manifest_refreshed".to_string(),
                        detail: format!("refreshed live manifest {tag}"),
                        request_id: request_id.to_string(),
                        created_at: Utc::now(),
                    });
                    return Ok((payload, false));
                }
                self.fallback_or_stale(slug, request_id, "invalid upstream manifest schema")
            }
            Err(err) => self.fallback_or_stale(slug, request_id, &err.to_string()),
        }
    }

    fn fallback_or_stale(
        &self,
        slug: &str,
        request_id: &str,
        reason: &str,
    ) -> Result<(serde_json::Value, bool), StudioError> {
        if let Some(stale) = self.ledger.get_manifest_snapshot(slug) {
            return Ok((stale.payload, true));
        }
        if slug == "heav3ns-code" {
            let fallback = pinned_heav3ns_code_fallback();
            let _ = self.ledger.record_audit_event(ReleaseAuditEvent {
                id: Uuid::new_v4().to_string(),
                slug: slug.to_string(),
                event_type: "manifest_fallback_served".to_string(),
                detail: format!("served pinned fallback ({reason})"),
                request_id: request_id.to_string(),
                created_at: Utc::now(),
            });
            return Ok((fallback, false));
        }
        Err(StudioError::UpstreamError(reason.to_string()))
    }

    pub async fn verify_checksum(
        &self,
        slug: &str,
        req: VerificationRequest,
        request_id: &str,
    ) -> Result<VerificationResult, StudioError> {
        let provided = req.sha256.trim().to_ascii_lowercase();
        if !is_valid_sha256(&provided) {
            return Err(StudioError::BadRequest(
                "sha256 must be a 64-character lowercase hex digest".to_string(),
            ));
        }

        let arch = req.arch.unwrap_or(Arch::Arm64);
        let artifact = req
            .artifact
            .as_deref()
            .unwrap_or("dmg")
            .trim()
            .to_ascii_lowercase();
        if artifact != "dmg" && artifact != "zip" {
            return Err(StudioError::BadRequest(
                "artifact must be 'dmg' or 'zip'".to_string(),
            ));
        }

        let (manifest, _) = self.get_latest_manifest(slug, request_id).await?;
        let tag = manifest
            .get("tag")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();

        let expected = extract_asset_sha256(&manifest, arch, &artifact);
        let (valid, reason) = match &expected {
            Some(exp) => {
                if constant_time_eq(exp.as_bytes(), provided.as_bytes()) {
                    (
                        true,
                        "checksum matches verified release manifest".to_string(),
                    )
                } else {
                    (
                        false,
                        "checksum mismatch against release manifest".to_string(),
                    )
                }
            }
            None => (
                false,
                format!(
                    "no pinned sha256 in manifest for {} {}",
                    arch.as_str(),
                    artifact
                ),
            ),
        };

        let _ = self.ledger.record_audit_event(ReleaseAuditEvent {
            id: Uuid::new_v4().to_string(),
            slug: slug.to_string(),
            event_type: "checksum_verified".to_string(),
            detail: format!(
                "arch={} artifact={} valid={}",
                arch.as_str(),
                artifact,
                valid
            ),
            request_id: request_id.to_string(),
            created_at: Utc::now(),
        });

        Ok(VerificationResult {
            slug: slug.to_string(),
            tag,
            arch,
            artifact,
            valid,
            expected_sha256: expected,
            provided_sha256: provided,
            reason,
        })
    }
}

fn is_valid_sha256(raw: &str) -> bool {
    raw.len() == 64 && raw.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn validate_manifest_payload(payload: &serde_json::Value) -> bool {
    let Some(obj) = payload.as_object() else {
        return false;
    };
    let has_tag = obj
        .get("tag")
        .and_then(|v| v.as_str())
        .is_some_and(|t| t.starts_with('v') && t.len() >= 4);
    let has_version = obj
        .get("version")
        .and_then(|v| v.as_str())
        .is_some_and(|v| !v.is_empty());
    has_tag && has_version
}

fn extract_asset_sha256(
    manifest: &serde_json::Value,
    arch: Arch,
    artifact: &str,
) -> Option<String> {
    manifest
        .get(arch.as_str())
        .and_then(|a| a.get(artifact))
        .and_then(|asset| asset.get("sha256"))
        .and_then(|s| s.as_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| is_valid_sha256(s))
}

pub fn pinned_heav3ns_code_fallback() -> serde_json::Value {
    json!({
        "version": "16.4.9",
        "tag": "v16.4.9",
        "build": 1649,
        "releasedAt": "2026-12-11T18:17:26Z",
        "minSystemVersion": "14.0",
        "arm64": {
            "dmg": {
                "filename": "HEAV3NS-CODE-v16.4.9-macOS-arm64.dmg",
                "url": "https://releases.heav3ns.com/HEAV3NS-CODE-v16.4.9-macOS-arm64.dmg",
                "sha256": "725d8629d01bc3f51b66148996e26a95244aa5133342e2f25afef33d271a2c18",
                "size": "74 MB"
            },
            "zip": {
                "filename": "HEAV3NS-CODE-v16.4.9-macOS-arm64.zip",
                "url": "https://releases.heav3ns.com/HEAV3NS-CODE-v16.4.9-macOS-arm64.zip",
                "sha256": "7afc21fa86f49678791f7859333d77418db0ac03cdafb3cd97b71e75ac07cc2b",
                "size": "59 MB"
            }
        }
    })
}
