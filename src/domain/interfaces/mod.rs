// [LAYER: DOMAIN]
//! Formal Contractual Sovereignty traits (`I<ClassName>`) for infrastructure adapters.

use std::future::Future;
use std::pin::Pin;

use crate::domain::auth::{ScopedApiToken, UserAccount, UserSession};
use crate::domain::billing::{
    BillingCheckoutSession, BillingInvoiceRecord, BillingWebhookEventRecord, OrgBillingRecord,
};
use crate::domain::errors::StudioError;
use crate::domain::orgs::{OrgAccount, OrgAuditEntry, TeamSeat};
use crate::domain::telemetry::TelemetryShardDescriptor;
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

    // Telemetry shard catalog persistence
    fn save_telemetry_shard(&self, desc: TelemetryShardDescriptor) -> Result<(), StudioError>;
    fn list_telemetry_shards(&self) -> Vec<TelemetryShardDescriptor>;
    fn delete_telemetry_shard(&self, r2_key: &str) -> Result<bool, StudioError>;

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
