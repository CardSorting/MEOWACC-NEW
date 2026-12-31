// [LAYER: DOMAIN]
//! Formal Contractual Sovereignty traits (`I<ClassName>`) for infrastructure adapters.

use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;

use crate::domain::auth::{ScopedApiToken, UserAccount, UserSession};
use crate::domain::billing::{
    BillingCheckoutSession, BillingInvoiceRecord, BillingWebhookEventRecord, OrgBillingRecord,
};
use crate::domain::chess::{
    ChessMatchRecord, ChessPlayerRating, ChessPool, ChessRatingHistoryEntry,
};
use crate::domain::creditwatch::{
    CreditPublication, CreditWatchCase, ExternalEvidenceRecord, ProviderRatingState,
    RatingActionRecord,
};
use crate::domain::errors::StudioError;
use crate::domain::orgs::{OrgAccount, OrgAuditEntry, TeamSeat};
use crate::domain::telemetry::{
    CuratedPublicationRecord, ErrorResolutionStatus, SessionCrashEventRecord,
    TelemetryShardDescriptor, UserDailyActivityRecord, UserErrorCodeRecord,
    UserTelemetrySessionRecord,
};
use crate::domain::types::{
    CatalogEntry, RateLimitDecision, ReleaseAuditEvent, ReleaseManifestRecord,
};

pub type ReleaseBoxFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, StudioError>> + Send + 'a>>;

/// Snapshot of bounded LRU RAM cache statistics for R2 storage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ObjectCacheStats {
    pub entries: usize,
    pub bytes: usize,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
}

/// Granular D1 WAL durability, snapshot compaction, and Cloudflare D1 mirror health metrics
/// (exact `GALXAI-NEW-main` `PersistenceStats` pattern).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct D1PersistenceStats {
    pub durability_mode: String,
    pub state_version: u64,
    pub authoritative_seq: u64,
    pub mirrored_seq: u64,
    pub d1_mirror_lag: u64,
    pub wal_records: u64,
    pub wal_bytes: u64,
    pub compactions: u64,
    pub active_generation: u64,
    pub replayed_records: u64,
    pub truncated_torn_tail_bytes: u64,
    pub d1_mirror_queue_depth: usize,
    pub d1_mirror_queue_cap: usize,
    pub d1_mirror_rejected_queue_full: u64,
    pub d1_mirror_retries: u64,
    pub d1_mirror_failures: u64,
    pub unresolved_mirror_count: usize,
    pub oldest_unresolved_seq: Option<u64>,
    pub replay_count: u64,
    pub last_successful_replay_ms: u64,
    pub last_failed_replay_ms: u64,
    pub mirror_recovery_status: String,
    pub last_commit_ms: u64,
    #[serde(default)]
    pub last_hydration_at_ms: u64,
    #[serde(default)]
    pub last_hydration_rows: u64,
    #[serde(default)]
    pub last_hydration_errors: Vec<String>,
    #[serde(default)]
    pub last_backfill_errors: Vec<String>,
    #[serde(default)]
    pub recent_mirror_errors: Vec<String>,
}

/// Per-table local-vs-D1 row count parity check entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct D1TableParityRow {
    pub table: String,
    pub local_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_count: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta: Option<i64>,
    pub in_sync: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Full local-vs-remote Cloudflare D1 parity report across all mirrored tables.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct D1ParityReport {
    pub checked_at_ms: u64,
    pub d1_connected: bool,
    pub all_in_sync: bool,
    pub mismatched_tables: usize,
    pub query_errors: usize,
    pub tables: Vec<D1TableParityRow>,
}

/// Persistent D1 catalog entry for an exported `GLXB` v2 `.jsonb` curated or event shard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct D1GlxbShardCatalogRecord {
    pub revision: u64,
    pub route: String,
    pub shard_id: usize,
    pub schema_id: String,
    pub file_name: String,
    pub record_count: usize,
    pub byte_size: usize,
    pub raw_byte_size: usize,
    pub compressed: bool,
    pub compression_ratio: f64,
    pub sha256: String,
    pub state_version: u64,
    pub updated_at_ms: u64,
}

/// Formal contract for the D1 / local durable studio ledger (releases + telemetry shard catalog).
pub trait IReleaseLedger: Send + Sync {
    fn upsert_catalog_entry(&self, entry: CatalogEntry) -> Result<(), StudioError>;
    fn list_catalog(&self) -> Vec<CatalogEntry>;
    fn get_catalog_entry(&self, slug: &str) -> Result<CatalogEntry, StudioError>;
    fn save_manifest_snapshot(&self, record: ReleaseManifestRecord) -> Result<(), StudioError>;
    fn get_manifest_snapshot(&self, slug: &str) -> Option<ReleaseManifestRecord>;
    fn count_cached_manifests(&self) -> usize;
    fn record_audit_event(&self, event: ReleaseAuditEvent) -> Result<(), StudioError>;
    fn list_audit_events(&self, slug: &str, limit: usize) -> Vec<ReleaseAuditEvent>;

    // Telemetry shard catalog & curated ranking publication schedule persistence
    fn save_telemetry_shard(&self, desc: TelemetryShardDescriptor) -> Result<(), StudioError>;
    fn list_telemetry_shards(&self) -> Vec<TelemetryShardDescriptor>;
    fn delete_telemetry_shard(&self, r2_key: &str) -> Result<bool, StudioError>;
    fn save_curated_publication(&self, record: CuratedPublicationRecord)
        -> Result<(), StudioError>;
    fn latest_curated_publication(&self) -> Option<CuratedPublicationRecord>;
    fn list_curated_publications(&self, limit: usize) -> Vec<CuratedPublicationRecord>;

    // Organization accounts & team seat persistence
    fn save_org(&self, org: OrgAccount) -> Result<(), StudioError>;
    fn get_org(&self, org_id: &str) -> Result<OrgAccount, StudioError>;
    fn find_org_by_desk_key_hash(&self, sha256_hex: &str) -> Option<OrgAccount>;
    fn list_orgs(&self) -> Vec<OrgAccount>;
    fn save_seat(&self, seat: TeamSeat) -> Result<(), StudioError>;
    fn get_seat(&self, org_id: &str, seat_id: &str) -> Result<TeamSeat, StudioError>;
    fn list_seats(&self, org_id: &str) -> Vec<TeamSeat>;
    fn record_org_audit(&self, entry: OrgAuditEntry) -> Result<(), StudioError>;
    fn list_org_audit(&self, org_id: &str, limit: usize) -> Vec<OrgAuditEntry>;

    // User accounts, HttpOnly sessions & scoped API tokens
    fn save_user(&self, user: UserAccount) -> Result<(), StudioError>;
    fn get_user(&self, account_id: &str) -> Result<UserAccount, StudioError>;
    fn find_user_by_email(&self, email_lower: &str) -> Option<UserAccount>;
    fn save_session(&self, session: UserSession) -> Result<(), StudioError>;
    fn find_session_by_token_hash(&self, sha256_hex: &str) -> Option<UserSession>;
    fn list_user_sessions(&self, account_id: &str) -> Vec<UserSession>;
    fn revoke_session(&self, account_id: &str, session_id: &str) -> Result<bool, StudioError>;
    fn save_scoped_token(&self, token: ScopedApiToken) -> Result<(), StudioError>;
    fn find_scoped_token_by_hash(&self, sha256_hex: &str) -> Option<ScopedApiToken>;
    fn list_scoped_tokens(&self, org_id: &str) -> Vec<ScopedApiToken>;
    fn revoke_scoped_token(&self, org_id: &str, token_id: &str) -> Result<bool, StudioError>;

    // Subscription billing, checkout sessions, invoices & webhook deduplication
    fn save_org_billing(&self, record: OrgBillingRecord) -> Result<(), StudioError>;
    fn get_org_billing(&self, org_id: &str) -> Option<OrgBillingRecord>;
    fn list_all_org_billing(&self) -> Vec<OrgBillingRecord>;
    fn find_org_billing_by_customer(&self, customer_id: &str) -> Option<OrgBillingRecord>;
    fn find_org_billing_by_subscription(&self, subscription_id: &str) -> Option<OrgBillingRecord>;
    fn save_checkout_session(&self, session: BillingCheckoutSession) -> Result<(), StudioError>;
    fn get_checkout_session(&self, session_id: &str) -> Option<BillingCheckoutSession>;
    fn save_billing_invoice(&self, invoice: BillingInvoiceRecord) -> Result<(), StudioError>;
    fn list_billing_invoices(&self, org_id: &str, limit: usize) -> Vec<BillingInvoiceRecord>;
    fn claim_webhook_event(&self, event: BillingWebhookEventRecord) -> Result<bool, StudioError>;
    fn release_webhook_event_claim(&self, event_id: &str) -> Result<(), StudioError>;
    fn update_webhook_event_outcome(
        &self,
        event_id: &str,
        org_id: Option<String>,
        outcome: String,
        detail: Option<String>,
    ) -> Result<(), StudioError>;
    fn list_webhook_events(
        &self,
        org_id: Option<&str>,
        limit: usize,
    ) -> Vec<BillingWebhookEventRecord>;

    // GLXB v2 sharded bundle catalog & D1 WAL/mirror durability hooks (GALXAI-NEW-main pattern)
    fn save_glxb_shard_catalog(
        &self,
        _records: Vec<D1GlxbShardCatalogRecord>,
    ) -> Result<(), StudioError> {
        Ok(())
    }
    fn list_glxb_shard_catalog(&self) -> Vec<D1GlxbShardCatalogRecord> {
        Vec::new()
    }
    fn persistence_stats(&self) -> D1PersistenceStats {
        D1PersistenceStats {
            durability_mode: "memory".to_string(),
            mirror_recovery_status: "disabled".to_string(),
            ..Default::default()
        }
    }
    fn replay_unresolved_d1_mirrors(&self) -> ReleaseBoxFuture<'_, usize> {
        Box::pin(async { Ok(0) })
    }
    fn hydrate_from_remote_d1(&self) -> ReleaseBoxFuture<'_, usize> {
        Box::pin(async { Ok(0) })
    }
    fn backfill_local_state_to_d1(&self) -> ReleaseBoxFuture<'_, usize> {
        Box::pin(async { Ok(0) })
    }
    fn drain_d1_mirror_queue(&self, _timeout: std::time::Duration) -> ReleaseBoxFuture<'_, bool> {
        Box::pin(async { Ok(true) })
    }
    fn verify_d1_parity(&self) -> ReleaseBoxFuture<'_, D1ParityReport> {
        Box::pin(async { Ok(D1ParityReport::default()) })
    }

    // MEOW/ACC CreditWatch ratings institution durable archive
    fn save_creditwatch_provider_state(
        &self,
        _state: ProviderRatingState,
    ) -> Result<(), StudioError> {
        Ok(())
    }
    fn get_creditwatch_provider_state(&self, _provider_id: &str) -> Option<ProviderRatingState> {
        None
    }
    fn list_creditwatch_provider_states(&self) -> Vec<ProviderRatingState> {
        Vec::new()
    }
    fn save_creditwatch_rating_action(
        &self,
        _action: RatingActionRecord,
    ) -> Result<(), StudioError> {
        Ok(())
    }
    fn list_creditwatch_rating_actions(
        &self,
        _provider_id: Option<&str>,
        _limit: usize,
    ) -> Vec<RatingActionRecord> {
        Vec::new()
    }
    fn save_creditwatch_case(&self, _case: CreditWatchCase) -> Result<(), StudioError> {
        Ok(())
    }
    fn get_creditwatch_case(&self, _case_id: &str) -> Option<CreditWatchCase> {
        None
    }
    fn list_creditwatch_cases(&self, _provider_id: Option<&str>) -> Vec<CreditWatchCase> {
        Vec::new()
    }
    fn save_creditwatch_publication(&self, _pub_doc: CreditPublication) -> Result<(), StudioError> {
        Ok(())
    }
    fn get_creditwatch_publication(&self, _publication_id: &str) -> Option<CreditPublication> {
        None
    }
    fn list_creditwatch_publications(
        &self,
        _provider_id: Option<&str>,
        _limit: usize,
    ) -> Vec<CreditPublication> {
        Vec::new()
    }
    fn save_creditwatch_external_evidence(
        &self,
        _item: ExternalEvidenceRecord,
    ) -> Result<(), StudioError> {
        Ok(())
    }
    fn resolve_creditwatch_external_evidence(
        &self,
        _evidence_id: &str,
        _resolution_note: String,
        _resolved_at_ms: u64,
    ) -> Result<Option<ExternalEvidenceRecord>, StudioError> {
        Ok(None)
    }
    fn list_creditwatch_external_evidence(
        &self,
        _provider_id: Option<&str>,
    ) -> Vec<ExternalEvidenceRecord> {
        Vec::new()
    }

    // Personal session telemetry, crash forensics, error-code triage & contribution squares (`meowacc.account.insights/v1`)
    fn upsert_user_telemetry_session(
        &self,
        _session: UserTelemetrySessionRecord,
    ) -> Result<(), StudioError> {
        Ok(())
    }
    fn get_user_telemetry_session(
        &self,
        _account_id: &str,
        _session_id: &str,
    ) -> Option<UserTelemetrySessionRecord> {
        None
    }
    fn list_user_telemetry_sessions(
        &self,
        _account_id: Option<&str>,
        _org_id: Option<&str>,
        _limit: usize,
    ) -> Vec<UserTelemetrySessionRecord> {
        Vec::new()
    }
    fn upsert_user_daily_activity(&self, _day: UserDailyActivityRecord) -> Result<(), StudioError> {
        Ok(())
    }
    fn get_user_daily_activity(
        &self,
        _account_id: &str,
        _org_id: &str,
        _day_utc: &str,
    ) -> Option<UserDailyActivityRecord> {
        None
    }
    fn list_user_daily_activity(
        &self,
        _account_id: Option<&str>,
        _org_id: Option<&str>,
    ) -> Vec<UserDailyActivityRecord> {
        Vec::new()
    }
    fn upsert_user_error_code(&self, _record: UserErrorCodeRecord) -> Result<(), StudioError> {
        Ok(())
    }
    fn get_user_error_code(
        &self,
        _account_id: &str,
        _org_id: &str,
        _code: &str,
    ) -> Option<UserErrorCodeRecord> {
        None
    }
    fn update_user_error_code_status(
        &self,
        _account_id: &str,
        _org_id: &str,
        _code: &str,
        _status: ErrorResolutionStatus,
        _resolution_note: Option<String>,
        _resolved_at_ms: Option<u64>,
    ) -> Result<Option<UserErrorCodeRecord>, StudioError> {
        Ok(None)
    }
    fn list_user_error_codes(
        &self,
        _account_id: Option<&str>,
        _org_id: Option<&str>,
    ) -> Vec<UserErrorCodeRecord> {
        Vec::new()
    }
    fn record_session_crash_event(
        &self,
        _crash: SessionCrashEventRecord,
    ) -> Result<(), StudioError> {
        Ok(())
    }
    fn list_session_crash_events(
        &self,
        _account_id: Option<&str>,
        _org_id: Option<&str>,
        _limit: usize,
    ) -> Vec<SessionCrashEventRecord> {
        Vec::new()
    }

    // Pooled Chess ELO ratings, online matches & rating history (`meowacc.chess/v1`)
    fn save_chess_player_rating(&self, _rating: ChessPlayerRating) -> Result<(), StudioError> {
        Ok(())
    }
    fn get_chess_player_rating(
        &self,
        _account_id: &str,
        _pool: ChessPool,
    ) -> Option<ChessPlayerRating> {
        None
    }
    fn list_chess_player_ratings(&self, _pool: Option<ChessPool>) -> Vec<ChessPlayerRating> {
        Vec::new()
    }
    fn save_chess_match(&self, _record: ChessMatchRecord) -> Result<(), StudioError> {
        Ok(())
    }
    fn get_chess_match(&self, _match_id: &str) -> Option<ChessMatchRecord> {
        None
    }
    fn list_chess_matches(
        &self,
        _account_id: Option<&str>,
        _pool: Option<ChessPool>,
        _limit: usize,
    ) -> Vec<ChessMatchRecord> {
        Vec::new()
    }
    fn record_chess_rating_history(
        &self,
        _entry: ChessRatingHistoryEntry,
    ) -> Result<(), StudioError> {
        Ok(())
    }
    fn list_chess_rating_history(
        &self,
        _account_id: &str,
        _pool: Option<ChessPool>,
        _limit: usize,
    ) -> Vec<ChessRatingHistoryEntry> {
        Vec::new()
    }

    fn ping(&self) -> Result<(), StudioError>;
}

/// Formal contract for R2 / local content-addressed object storage with LRU & prefix queries.
pub trait IObjectStore: Send + Sync {
    fn put_bytes(&self, key: &str, bytes: &[u8]) -> Result<(), StudioError>;
    fn put_if_absent(&self, key: &str, bytes: &[u8]) -> Result<bool, StudioError>;
    fn get_bytes(&self, key: &str) -> Result<Option<Vec<u8>>, StudioError>;
    fn delete_key(&self, key: &str) -> Result<bool, StudioError>;
    fn list_prefix(&self, prefix: &str) -> Vec<String>;
    fn exists(&self, key: &str) -> bool;
    fn object_count(&self) -> usize;
    fn total_bytes(&self) -> usize;
    fn cache_stats(&self) -> ObjectCacheStats;
    fn drain_remote_r2(&self, _timeout: std::time::Duration) -> bool {
        true
    }
    // GLXB v2 sharded bundle catalog & D1 WAL/mirror durability hooks (GALXAI-NEW-main pattern)
    fn save_glxb_shard_catalog(
        &self,
        _records: Vec<D1GlxbShardCatalogRecord>,
    ) -> Result<(), StudioError> {
        Ok(())
    }
    fn list_glxb_shard_catalog(&self) -> Vec<D1GlxbShardCatalogRecord> {
        Vec::new()
    }
    fn persistence_stats(&self) -> D1PersistenceStats {
        D1PersistenceStats {
            durability_mode: "memory".to_string(),
            mirror_recovery_status: "disabled".to_string(),
            ..Default::default()
        }
    }
    fn replay_unresolved_d1_mirrors(&self) -> ReleaseBoxFuture<'_, usize> {
        Box::pin(async { Ok(0) })
    }
    fn hydrate_from_remote_d1(&self) -> ReleaseBoxFuture<'_, usize> {
        Box::pin(async { Ok(0) })
    }
    fn backfill_local_state_to_d1(&self) -> ReleaseBoxFuture<'_, usize> {
        Box::pin(async { Ok(0) })
    }
    fn drain_d1_mirror_queue(&self, _timeout: std::time::Duration) -> ReleaseBoxFuture<'_, bool> {
        Box::pin(async { Ok(true) })
    }
    fn verify_d1_parity(&self) -> ReleaseBoxFuture<'_, D1ParityReport> {
        Box::pin(async { Ok(D1ParityReport::default()) })
    }

    fn ping(&self) -> Result<(), StudioError>;
}

/// Formal contract for fetching and validating upstream release manifests.
pub trait IUpstreamReleaseClient: Send + Sync {
    fn fetch_latest_manifest(&self, slug: &str) -> ReleaseBoxFuture<'_, serde_json::Value>;
}

/// Formal contract for rate-limit coordination.
pub trait IRateLimitCoordinator: Send + Sync {
    fn check_rate_limit(&self, key: &str) -> RateLimitDecision;
}

/// Summary report returned after scanning local `HEAV3NS-MICRO` receipt workspaces.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Heav3nsSyncReport {
    pub workspaces_dir: String,
    pub incremental_mode: bool,
    pub sync_duration_ms: u64,
    pub receipt_files_scanned: usize,
    pub files_unchanged_skipped: usize,
    pub receipts_parsed: usize,
    pub spool_events_ingested: usize,
    pub glxb_shards_verified: usize,
    pub corrupt_shards_skipped: usize,
    pub canonical_dedup_coalesced: usize,
    pub cursor_checkpoint_persisted: bool,
    pub skipped_placeholders: usize,
    pub skipped_test_artifacts: usize,
    pub accepted: usize,
    pub deduplicated: usize,
    pub enriched: usize,
    pub rejected_privacy: usize,
    pub rejected_invalid: usize,
    pub sealed_shards: usize,
}

/// Formal contract for syncing local `HEAV3NS-MICRO` workspaces into the telemetry kernel.
pub trait IHeav3nsReceiptSyncer: Send + Sync {
    fn sync_default_workspaces(&self) -> Result<Option<Heav3nsSyncReport>, StudioError>;
}
