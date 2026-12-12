// [LAYER: INFRASTRUCTURE]
//! Durable D1-compatible ledger hardened with cross-process `DiskFileLock` (`flock(2)`),
//! atomic snapshot commits with `.bak` rotation, and telemetry shard catalog persistence.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::domain::{
    BillingCheckoutSession, BillingInvoiceRecord, BillingWebhookEventRecord, CatalogEntry,
    IReleaseLedger, OrgAccount, OrgAuditEntry, OrgBillingRecord, ReleaseAuditEvent,
    ReleaseManifestRecord, ScopedApiToken, StoredOrgAccount, StoredUserAccount, StudioError,
    TeamSeat, TelemetryShardDescriptor, UserAccount, UserSession,
};
use crate::infrastructure::r2_coherence::{
    acquire_lock_at, atomic_backup_existing, atomic_write_file,
};
use crate::plumbing::{constant_time_eq, SharedState};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct LedgerSnapshot {
    catalog: HashMap<String, CatalogEntry>,
    manifests: HashMap<String, ReleaseManifestRecord>,
    audit_events: Vec<ReleaseAuditEvent>,
    #[serde(default)]
    telemetry_shards: HashMap<String, TelemetryShardDescriptor>,
    #[serde(default)]
    orgs: HashMap<String, StoredOrgAccount>,
    #[serde(default)]
    seats: HashMap<String, TeamSeat>,
    #[serde(default)]
    org_audit_log: Vec<OrgAuditEntry>,
    #[serde(default)]
    users: HashMap<String, StoredUserAccount>,
    #[serde(default)]
    sessions: HashMap<String, UserSession>,
    #[serde(default)]
    scoped_tokens: HashMap<String, ScopedApiToken>,
    #[serde(default)]
    org_billing: HashMap<String, OrgBillingRecord>,
    #[serde(default)]
    checkout_sessions: HashMap<String, BillingCheckoutSession>,
    #[serde(default)]
    billing_invoices: HashMap<String, Vec<BillingInvoiceRecord>>,
    #[serde(default)]
    webhook_events: HashMap<String, BillingWebhookEventRecord>,
}

#[derive(Debug, Clone)]
pub struct D1Ledger {
    state: SharedState<LedgerSnapshot>,
    snapshot_path: Option<PathBuf>,
    lock_path: Option<PathBuf>,
}

impl Default for D1Ledger {
    fn default() -> Self {
        Self::new()
    }
}

impl D1Ledger {
    pub fn new() -> Self {
        Self {
            state: SharedState::new(LedgerSnapshot::default()),
            snapshot_path: None,
            lock_path: None,
        }
    }

    pub fn open(dir: impl AsRef<Path>) -> Result<Self, StudioError> {
        let dir_path = dir.as_ref();
        fs::create_dir_all(dir_path)
            .map_err(|e| StudioError::StorageError(format!("create d1 dir failed: {e}")))?;
        let snapshot_path = dir_path.join("ledger_snapshot.json");
        let bak_path = dir_path.join("ledger_snapshot.json.bak");
        let lock_path = dir_path.join(".ledger.lock");
        let _lock = acquire_lock_at(&lock_path, 5_000)?;

        let snapshot = if snapshot_path.exists() {
            match fs::read(&snapshot_path)
                .ok()
                .and_then(|raw| serde_json::from_slice::<LedgerSnapshot>(&raw).ok())
            {
                Some(snap) => snap,
                None if bak_path.exists() => {
                    let raw = fs::read(&bak_path).map_err(|e| {
                        StudioError::StorageError(format!("read d1 backup snapshot failed: {e}"))
                    })?;
                    serde_json::from_slice(&raw).map_err(|e| {
                        StudioError::StorageError(format!("parse d1 backup snapshot failed: {e}"))
                    })?
                }
                None => {
                    return Err(StudioError::StorageError(
                        "d1 snapshot corrupt and no backup available".to_string(),
                    ))
                }
            }
        } else {
            LedgerSnapshot::default()
        };
        Ok(Self {
            state: SharedState::new(snapshot),
            snapshot_path: Some(snapshot_path),
            lock_path: Some(lock_path),
        })
    }

    fn flush(&self, snapshot: &LedgerSnapshot) -> Result<(), StudioError> {
        let Some(path) = &self.snapshot_path else {
            return Ok(());
        };
        let _lock = match &self.lock_path {
            Some(lp) => Some(acquire_lock_at(lp, 5_000)?),
            None => None,
        };
        let bytes = serde_json::to_vec_pretty(snapshot)
            .map_err(|e| StudioError::StorageError(format!("serialize d1 snapshot failed: {e}")))?;
        let bak = path.with_extension("json.bak");
        let _ = atomic_backup_existing(path, &bak);
        atomic_write_file(path, &bytes)?;
        Ok(())
    }
}

impl IReleaseLedger for D1Ledger {
    fn upsert_catalog_entry(&self, entry: CatalogEntry) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard.catalog.insert(entry.slug.clone(), entry);
        self.flush(&guard)
    }

    fn list_catalog(&self) -> Vec<CatalogEntry> {
        let guard = self.state.read();
        let mut items: Vec<CatalogEntry> = guard.catalog.values().cloned().collect();
        items.sort_by(|a, b| a.catalog.cmp(&b.catalog));
        items
    }

    fn get_catalog_entry(&self, slug: &str) -> Result<CatalogEntry, StudioError> {
        let guard = self.state.read();
        guard
            .catalog
            .get(slug)
            .cloned()
            .ok_or_else(|| StudioError::NotFound(format!("release '{slug}' not found")))
    }

    fn save_manifest_snapshot(&self, record: ReleaseManifestRecord) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard.manifests.insert(record.slug.clone(), record);
        self.flush(&guard)
    }

    fn get_manifest_snapshot(&self, slug: &str) -> Option<ReleaseManifestRecord> {
        let guard = self.state.read();
        guard.manifests.get(slug).cloned()
    }

    fn count_cached_manifests(&self) -> usize {
        self.state.read().manifests.len()
    }

    fn record_audit_event(&self, event: ReleaseAuditEvent) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard.audit_events.push(event);
        if guard.audit_events.len() > 2000 {
            let drain_count = guard.audit_events.len() - 2000;
            guard.audit_events.drain(0..drain_count);
        }
        self.flush(&guard)
    }

    fn list_audit_events(&self, slug: &str, limit: usize) -> Vec<ReleaseAuditEvent> {
        let guard = self.state.read();
        guard
            .audit_events
            .iter()
            .rev()
            .filter(|e| e.slug == slug)
            .take(limit.max(1))
            .cloned()
            .collect()
    }

    fn save_telemetry_shard(&self, desc: TelemetryShardDescriptor) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard.telemetry_shards.insert(desc.r2_key.clone(), desc);
        self.flush(&guard)
    }

    fn list_telemetry_shards(&self) -> Vec<TelemetryShardDescriptor> {
        let guard = self.state.read();
        let mut shards: Vec<TelemetryShardDescriptor> =
            guard.telemetry_shards.values().cloned().collect();
        shards.sort_by(|a, b| {
            a.bucket
                .cmp(&b.bucket)
                .then(a.shard_id.cmp(&b.shard_id))
                .then(a.seq.cmp(&b.seq))
        });
        shards
    }

    fn delete_telemetry_shard(&self, r2_key: &str) -> Result<bool, StudioError> {
        let mut guard = self.state.write();
        let removed = guard.telemetry_shards.remove(r2_key).is_some();
        if removed {
            self.flush(&guard)?;
        }
        Ok(removed)
    }

    fn save_org(&self, org: OrgAccount) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .orgs
            .insert(org.org_id.clone(), StoredOrgAccount::from(org));
        self.flush(&guard)
    }

    fn get_org(&self, org_id: &str) -> Result<OrgAccount, StudioError> {
        let guard = self.state.read();
        guard
            .orgs
            .get(org_id)
            .cloned()
            .map(OrgAccount::from)
            .ok_or_else(|| StudioError::NotFound(format!("organization '{org_id}' not found")))
    }

    fn find_org_by_desk_key_hash(&self, sha256_hex: &str) -> Option<OrgAccount> {
        let guard = self.state.read();
        guard
            .orgs
            .values()
            .find(|o| constant_time_eq(o.desk_key_sha256.as_bytes(), sha256_hex.as_bytes()))
            .cloned()
            .map(OrgAccount::from)
    }

    fn list_orgs(&self) -> Vec<OrgAccount> {
        let guard = self.state.read();
        let mut orgs: Vec<OrgAccount> =
            guard.orgs.values().cloned().map(OrgAccount::from).collect();
        orgs.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        orgs
    }

    fn save_seat(&self, seat: TeamSeat) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard.seats.insert(seat.seat_id.clone(), seat);
        self.flush(&guard)
    }

    fn get_seat(&self, org_id: &str, seat_id: &str) -> Result<TeamSeat, StudioError> {
        let guard = self.state.read();
        guard
            .seats
            .get(seat_id)
            .filter(|s| s.org_id == org_id)
            .cloned()
            .ok_or_else(|| {
                StudioError::NotFound(format!("seat '{seat_id}' not found in org '{org_id}'"))
            })
    }

    fn list_seats(&self, org_id: &str) -> Vec<TeamSeat> {
        let guard = self.state.read();
        let mut seats: Vec<TeamSeat> = guard
            .seats
            .values()
            .filter(|s| s.org_id == org_id)
            .cloned()
            .collect();
        seats.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        seats
    }

    fn record_org_audit(&self, entry: OrgAuditEntry) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard.org_audit_log.push(entry);
        if guard.org_audit_log.len() > 5000 {
            let drain = guard.org_audit_log.len() - 5000;
            guard.org_audit_log.drain(0..drain);
        }
        self.flush(&guard)
    }

    fn list_org_audit(&self, org_id: &str, limit: usize) -> Vec<OrgAuditEntry> {
        let guard = self.state.read();
        guard
            .org_audit_log
            .iter()
            .rev()
            .filter(|e| e.org_id == org_id)
            .take(limit.max(1))
            .cloned()
            .collect()
    }

    fn save_user(&self, user: UserAccount) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .users
            .insert(user.account_id.clone(), StoredUserAccount::from(user));
        self.flush(&guard)
    }

    fn get_user(&self, account_id: &str) -> Result<UserAccount, StudioError> {
        let guard = self.state.read();
        guard
            .users
            .get(account_id)
            .cloned()
            .map(UserAccount::from)
            .ok_or_else(|| StudioError::NotFound(format!("account '{account_id}' not found")))
    }

    fn find_user_by_email(&self, email_lower: &str) -> Option<UserAccount> {
        let guard = self.state.read();
        guard
            .users
            .values()
            .find(|u| u.email.eq_ignore_ascii_case(email_lower))
            .cloned()
            .map(UserAccount::from)
    }

    fn save_session(&self, session: UserSession) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard.sessions.insert(session.session_id.clone(), session);
        self.flush(&guard)
    }

    fn find_session_by_token_hash(&self, sha256_hex: &str) -> Option<UserSession> {
        let guard = self.state.read();
        guard
            .sessions
            .values()
            .find(|s| constant_time_eq(s.token_hash.as_bytes(), sha256_hex.as_bytes()))
            .cloned()
    }

    fn list_user_sessions(&self, account_id: &str) -> Vec<UserSession> {
        let guard = self.state.read();
        let mut list: Vec<UserSession> = guard
            .sessions
            .values()
            .filter(|s| s.account_id == account_id)
            .cloned()
            .collect();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        list
    }

    fn revoke_session(&self, account_id: &str, session_id: &str) -> Result<bool, StudioError> {
        let mut guard = self.state.write();
        if let Some(sess) = guard.sessions.get_mut(session_id) {
            if sess.account_id == account_id {
                sess.revoked_at = Some(chrono::Utc::now());
                self.flush(&guard)?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn save_scoped_token(&self, token: ScopedApiToken) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard.scoped_tokens.insert(token.token_id.clone(), token);
        self.flush(&guard)
    }

    fn find_scoped_token_by_hash(&self, sha256_hex: &str) -> Option<ScopedApiToken> {
        let guard = self.state.read();
        guard
            .scoped_tokens
            .values()
            .find(|t| constant_time_eq(t.token_hash.as_bytes(), sha256_hex.as_bytes()))
            .cloned()
    }

    fn list_scoped_tokens(&self, org_id: &str) -> Vec<ScopedApiToken> {
        let guard = self.state.read();
        let mut list: Vec<ScopedApiToken> = guard
            .scoped_tokens
            .values()
            .filter(|t| t.org_id == org_id)
            .cloned()
            .collect();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        list
    }

    fn revoke_scoped_token(&self, org_id: &str, token_id: &str) -> Result<bool, StudioError> {
        let mut guard = self.state.write();
        if let Some(tok) = guard.scoped_tokens.get_mut(token_id) {
            if tok.org_id == org_id {
                tok.revoked_at = Some(chrono::Utc::now());
                self.flush(&guard)?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn save_org_billing(&self, record: OrgBillingRecord) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard.org_billing.insert(record.org_id.clone(), record);
        self.flush(&guard)
    }

    fn get_org_billing(&self, org_id: &str) -> Option<OrgBillingRecord> {
        let guard = self.state.read();
        guard.org_billing.get(org_id).cloned()
    }

    fn list_all_org_billing(&self) -> Vec<OrgBillingRecord> {
        let guard = self.state.read();
        guard.org_billing.values().cloned().collect()
    }

    fn find_org_billing_by_customer(&self, customer_id: &str) -> Option<OrgBillingRecord> {
        let guard = self.state.read();
        guard
            .org_billing
            .values()
            .find(|r| r.stripe_customer_id.as_deref() == Some(customer_id))
            .cloned()
    }

    fn find_org_billing_by_subscription(&self, subscription_id: &str) -> Option<OrgBillingRecord> {
        let guard = self.state.read();
        guard
            .org_billing
            .values()
            .find(|r| r.stripe_subscription_id.as_deref() == Some(subscription_id))
            .cloned()
    }

    fn save_checkout_session(&self, session: BillingCheckoutSession) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .checkout_sessions
            .insert(session.session_id.clone(), session);
        self.flush(&guard)
    }

    fn get_checkout_session(&self, session_id: &str) -> Option<BillingCheckoutSession> {
        let guard = self.state.read();
        guard.checkout_sessions.get(session_id).cloned()
    }

    fn save_billing_invoice(&self, invoice: BillingInvoiceRecord) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let list = guard
            .billing_invoices
            .entry(invoice.org_id.clone())
            .or_default();
        list.retain(|existing| existing.invoice_id != invoice.invoice_id);
        list.insert(0, invoice);
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        if list.len() > 100 {
            list.truncate(100);
        }
        self.flush(&guard)
    }

    fn list_billing_invoices(&self, org_id: &str, limit: usize) -> Vec<BillingInvoiceRecord> {
        let guard = self.state.read();
        guard
            .billing_invoices
            .get(org_id)
            .map(|list| list.iter().take(limit.clamp(1, 100)).cloned().collect())
            .unwrap_or_default()
    }

    fn claim_webhook_event(&self, event: BillingWebhookEventRecord) -> Result<bool, StudioError> {
        let mut guard = self.state.write();
        if guard.webhook_events.contains_key(&event.event_id) {
            return Ok(false);
        }
        guard.webhook_events.insert(event.event_id.clone(), event);
        self.flush(&guard)?;
        Ok(true)
    }

    fn release_webhook_event_claim(&self, event_id: &str) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        if guard.webhook_events.remove(event_id).is_some() {
            self.flush(&guard)?;
        }
        Ok(())
    }

    fn update_webhook_event_outcome(
        &self,
        event_id: &str,
        org_id: Option<String>,
        outcome: String,
        detail: Option<String>,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        if let Some(rec) = guard.webhook_events.get_mut(event_id) {
            rec.org_id = org_id;
            rec.outcome = Some(outcome);
            rec.detail = detail;
            self.flush(&guard)?;
        }
        Ok(())
    }

    fn list_webhook_events(
        &self,
        org_id: Option<&str>,
        limit: usize,
    ) -> Vec<BillingWebhookEventRecord> {
        let guard = self.state.read();
        let mut items: Vec<BillingWebhookEventRecord> = guard
            .webhook_events
            .values()
            .filter(|ev| match org_id {
                Some(oid) => ev.org_id.as_deref() == Some(oid),
                None => true,
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.processed_at.cmp(&a.processed_at));
        items.truncate(limit.clamp(1, 200));
        items
    }

    fn ping(&self) -> Result<(), StudioError> {
        let _guard = self.state.read();
        Ok(())
    }
}
