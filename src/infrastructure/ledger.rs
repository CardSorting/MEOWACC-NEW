// [LAYER: INFRASTRUCTURE]
//! Zenith D1-compatible ledger implementing the `GALXAI-NEW-main` D1 pattern strategy:
//! - Generational append-only WAL (`d1_wal_gen.json`, `d1_wal_g<N>.jsonl`, `d1_wal.seq`)
//! - Crash-safe torn-tail recovery & automatic compaction into compressed `GLXB` v2 `.jsonb` snapshots
//! - Transparent backward-compatible migration from legacy `ledger_snapshot.json`
//! - Monotonic `authoritative_seq` & optimistic `state_version` guards
//! - Bounded async Cloudflare D1 SQL mirroring with durable dead-letter journal
//!   (`d1_mirror_unresolved.jsonl`), checkpointing, and serialized idempotent replay reconciliation.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::domain::{
    BillingCheckoutSession, BillingInvoiceRecord, BillingWebhookEventRecord, CatalogEntry,
    CuratedPublicationRecord, D1GlxbShardCatalogRecord, D1PersistenceStats, IReleaseLedger,
    OrgAccount, OrgAuditEntry, OrgBillingRecord, ReleaseAuditEvent, ReleaseBoxFuture,
    ReleaseManifestRecord, ScopedApiToken, StoredOrgAccount, StoredUserAccount, StudioError,
    TeamSeat, TelemetryShardDescriptor, UserAccount, UserSession,
};
use crate::infrastructure::cloudflare_d1::CloudflareD1Client;
use crate::infrastructure::ledger_d1_mirror::{
    enqueue_mirror_batch, replay_unresolved_batches, D1MirrorState, MirrorBatchItem,
    UnresolvedMirrorBatch,
};
use crate::infrastructure::ledger_wal::{
    append_wal_record, load_snapshot_from_dir, now_ms_utc, read_and_heal_wal,
    read_generation_manifest, read_seq_file, wal_compaction_threshold, wal_replay_paths,
    write_compressed_snapshot, write_generation_manifest, write_seq_file, GenerationStatus,
    PersistenceMetrics, SequencedWalRecord, WalGenerationManifest,
};
use crate::infrastructure::r2_coherence::acquire_lock_at;
use crate::plumbing::{constant_time_eq, SharedState};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct LedgerSnapshot {
    #[serde(default)]
    compacted_seq: u64,
    #[serde(default)]
    state_version: u64,
    catalog: HashMap<String, CatalogEntry>,
    manifests: HashMap<String, ReleaseManifestRecord>,
    audit_events: Vec<ReleaseAuditEvent>,
    #[serde(default)]
    telemetry_shards: HashMap<String, TelemetryShardDescriptor>,
    #[serde(default)]
    curated_publications: Vec<CuratedPublicationRecord>,
    #[serde(default)]
    glxb_shard_catalog: HashMap<String, D1GlxbShardCatalogRecord>,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum LedgerWalEntry {
    UpsertCatalog {
        entry: CatalogEntry,
    },
    SaveManifest {
        record: ReleaseManifestRecord,
    },
    RecordAudit {
        event: ReleaseAuditEvent,
    },
    SaveTelemetryShard {
        desc: TelemetryShardDescriptor,
    },
    DeleteTelemetryShard {
        r2_key: String,
    },
    SaveCuratedPublication {
        record: CuratedPublicationRecord,
    },
    SaveGlxbShardCatalog {
        records: Vec<D1GlxbShardCatalogRecord>,
    },
    SaveOrg {
        org: StoredOrgAccount,
    },
    SaveSeat {
        seat: TeamSeat,
    },
    RecordOrgAudit {
        entry: OrgAuditEntry,
    },
    SaveUser {
        user: StoredUserAccount,
    },
    SaveSession {
        session: UserSession,
    },
    RevokeSession {
        account_id: String,
        session_id: String,
        revoked_at: chrono::DateTime<chrono::Utc>,
    },
    SaveScopedToken {
        token: ScopedApiToken,
    },
    RevokeScopedToken {
        org_id: String,
        token_id: String,
        revoked_at: chrono::DateTime<chrono::Utc>,
    },
    SaveOrgBilling {
        record: OrgBillingRecord,
    },
    SaveCheckoutSession {
        session: BillingCheckoutSession,
    },
    SaveBillingInvoice {
        invoice: BillingInvoiceRecord,
    },
    ClaimWebhookEvent {
        event: BillingWebhookEventRecord,
    },
    ReleaseWebhookClaim {
        event_id: String,
    },
    UpdateWebhookOutcome {
        event_id: String,
        org_id: Option<String>,
        outcome: String,
        detail: Option<String>,
    },
}

fn glxb_catalog_key(rec: &D1GlxbShardCatalogRecord) -> String {
    format!("{}:{}:{}", rec.revision, rec.route, rec.shard_id)
}

fn apply_wal_entry(snap: &mut LedgerSnapshot, entry: LedgerWalEntry) {
    match entry {
        LedgerWalEntry::UpsertCatalog { entry } => {
            snap.catalog.insert(entry.slug.clone(), entry);
        }
        LedgerWalEntry::SaveManifest { record } => {
            snap.manifests.insert(record.slug.clone(), record);
        }
        LedgerWalEntry::RecordAudit { event } => {
            snap.audit_events.push(event);
            if snap.audit_events.len() > 2000 {
                let drain = snap.audit_events.len() - 2000;
                snap.audit_events.drain(0..drain);
            }
        }
        LedgerWalEntry::SaveTelemetryShard { desc } => {
            snap.telemetry_shards.insert(desc.r2_key.clone(), desc);
        }
        LedgerWalEntry::DeleteTelemetryShard { r2_key } => {
            snap.telemetry_shards.remove(&r2_key);
        }
        LedgerWalEntry::SaveCuratedPublication { record } => {
            snap.curated_publications
                .retain(|r| r.revision != record.revision);
            snap.curated_publications.push(record);
            snap.curated_publications
                .sort_by(|a, b| b.revision.cmp(&a.revision));
            snap.curated_publications.truncate(64);
        }
        LedgerWalEntry::SaveGlxbShardCatalog { records } => {
            for rec in records {
                snap.glxb_shard_catalog.insert(glxb_catalog_key(&rec), rec);
            }
        }
        LedgerWalEntry::SaveOrg { org } => {
            snap.orgs.insert(org.org_id.clone(), org);
        }
        LedgerWalEntry::SaveSeat { seat } => {
            snap.seats.insert(seat.seat_id.clone(), seat);
        }
        LedgerWalEntry::RecordOrgAudit { entry } => {
            snap.org_audit_log.push(entry);
            if snap.org_audit_log.len() > 5000 {
                let drain = snap.org_audit_log.len() - 5000;
                snap.org_audit_log.drain(0..drain);
            }
        }
        LedgerWalEntry::SaveUser { user } => {
            snap.users.insert(user.account_id.clone(), user);
        }
        LedgerWalEntry::SaveSession { session } => {
            snap.sessions.insert(session.session_id.clone(), session);
        }
        LedgerWalEntry::RevokeSession {
            account_id,
            session_id,
            revoked_at,
        } => {
            if let Some(sess) = snap.sessions.get_mut(&session_id) {
                if sess.account_id == account_id {
                    sess.revoked_at = Some(revoked_at);
                }
            }
        }
        LedgerWalEntry::SaveScopedToken { token } => {
            snap.scoped_tokens.insert(token.token_id.clone(), token);
        }
        LedgerWalEntry::RevokeScopedToken {
            org_id,
            token_id,
            revoked_at,
        } => {
            if let Some(tok) = snap.scoped_tokens.get_mut(&token_id) {
                if tok.org_id == org_id {
                    tok.revoked_at = Some(revoked_at);
                }
            }
        }
        LedgerWalEntry::SaveOrgBilling { record } => {
            snap.org_billing.insert(record.org_id.clone(), record);
        }
        LedgerWalEntry::SaveCheckoutSession { session } => {
            snap.checkout_sessions
                .insert(session.session_id.clone(), session);
        }
        LedgerWalEntry::SaveBillingInvoice { invoice } => {
            let list = snap
                .billing_invoices
                .entry(invoice.org_id.clone())
                .or_default();
            list.retain(|e| e.invoice_id != invoice.invoice_id);
            list.insert(0, invoice);
            list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
            if list.len() > 100 {
                list.truncate(100);
            }
        }
        LedgerWalEntry::ClaimWebhookEvent { event } => {
            snap.webhook_events
                .entry(event.event_id.clone())
                .or_insert(event);
        }
        LedgerWalEntry::ReleaseWebhookClaim { event_id } => {
            snap.webhook_events.remove(&event_id);
        }
        LedgerWalEntry::UpdateWebhookOutcome {
            event_id,
            org_id,
            outcome,
            detail,
        } => {
            if let Some(rec) = snap.webhook_events.get_mut(&event_id) {
                rec.org_id = org_id;
                rec.outcome = Some(outcome);
                rec.detail = detail;
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct D1Ledger {
    state: SharedState<LedgerSnapshot>,
    data_dir: Option<PathBuf>,
    lock_path: Option<PathBuf>,
    wal_gen: Arc<Mutex<WalGenerationManifest>>,
    metrics: Arc<PersistenceMetrics>,
    cf_d1: Option<Arc<CloudflareD1Client>>,
    cf_write_tx: Arc<Mutex<Option<tokio::sync::mpsc::Sender<MirrorBatchItem>>>>,
    mirror_state: Arc<D1MirrorState>,
}

impl Default for D1Ledger {
    fn default() -> Self {
        Self::new()
    }
}

impl D1Ledger {
    pub fn new() -> Self {
        let metrics = Arc::new(PersistenceMetrics::default());
        metrics.active_generation.store(1, Ordering::Release);
        Self {
            state: SharedState::new(LedgerSnapshot::default()),
            data_dir: None,
            lock_path: None,
            wal_gen: Arc::new(Mutex::new(WalGenerationManifest::default())),
            metrics,
            cf_d1: None,
            cf_write_tx: Arc::new(Mutex::new(None)),
            mirror_state: Arc::new(D1MirrorState::default()),
        }
    }

    pub fn open(dir: impl AsRef<Path>) -> Result<Self, StudioError> {
        let mut ledger = Self::open_local(dir)?;
        if let Some(cf) = CloudflareD1Client::from_env() {
            ledger = ledger.with_cloudflare_d1(cf);
        }
        Ok(ledger)
    }

    /// Opens a disk-backed WAL + compressed `GLXB` v2 snapshot ledger without reading env vars.
    pub fn open_local(dir: impl AsRef<Path>) -> Result<Self, StudioError> {
        let dir_path = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir_path)
            .map_err(|e| StudioError::StorageError(format!("create d1 dir failed: {e}")))?;
        let lock_path = dir_path.join(".ledger.lock");
        let _lock = acquire_lock_at(&lock_path, 5_000)?;

        let mut snapshot: LedgerSnapshot = load_snapshot_from_dir(&dir_path)?;
        let mut gen_manifest = read_generation_manifest(&dir_path)?.unwrap_or_default();

        let mut max_seq = snapshot.compacted_seq.max(read_seq_file(&dir_path));
        let mut max_state_ver = snapshot.state_version;
        let mut replayed = 0u64;
        let mut total_wal_bytes = 0u64;
        let mut total_torn = 0u64;
        let mut active_wal_records = 0u64;

        for wal_path in wal_replay_paths(&dir_path, &gen_manifest) {
            let is_active = wal_path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n == gen_manifest.active_wal_file);
            let (records, bytes, torn) = read_and_heal_wal::<LedgerWalEntry>(&wal_path)?;
            total_torn = total_torn.saturating_add(torn);
            if is_active {
                total_wal_bytes = bytes;
            }
            for rec in records {
                if rec.seq <= snapshot.compacted_seq {
                    continue;
                }
                apply_wal_entry(&mut snapshot, rec.entry);
                max_seq = max_seq.max(rec.seq);
                max_state_ver = max_state_ver.max(rec.state_version);
                replayed += 1;
                if is_active {
                    active_wal_records += 1;
                }
            }
        }
        snapshot.state_version = max_state_ver;

        // Clean up any retiring previous generation once safely replayed or compacted.
        if gen_manifest.status == GenerationStatus::Retiring {
            if let Some(ref prev) = gen_manifest.previous_wal_file {
                let _ = fs::remove_file(dir_path.join(prev));
            }
            gen_manifest.previous_wal_file = None;
            gen_manifest.status = GenerationStatus::Active;
            let _ = write_generation_manifest(&dir_path, &gen_manifest);
        }

        let metrics = Arc::new(PersistenceMetrics::default());
        metrics.authoritative_seq.store(max_seq, Ordering::Release);
        metrics
            .state_version
            .store(max_state_ver, Ordering::Release);
        metrics
            .active_generation
            .store(gen_manifest.generation_id, Ordering::Release);
        metrics.replayed_records.store(replayed, Ordering::Relaxed);
        metrics
            .wal_records
            .store(active_wal_records, Ordering::Relaxed);
        metrics.wal_bytes.store(total_wal_bytes, Ordering::Relaxed);
        metrics
            .truncated_torn_tail_bytes
            .store(total_torn, Ordering::Relaxed);

        let mirror_state = Arc::new(D1MirrorState::default());
        mirror_state.configure_dir(&dir_path, &metrics);

        Ok(Self {
            state: SharedState::new(snapshot),
            data_dir: Some(dir_path),
            lock_path: Some(lock_path),
            wal_gen: Arc::new(Mutex::new(gen_manifest)),
            metrics,
            cf_d1: None,
            cf_write_tx: Arc::new(Mutex::new(None)),
            mirror_state,
        })
    }

    /// Attaches a remote Cloudflare D1 client for bounded async SQL WAL mirroring and cold hydration.
    pub fn with_cloudflare_d1(mut self, client: CloudflareD1Client) -> Self {
        self.cf_d1 = Some(Arc::new(client));
        self
    }

    pub fn unresolved_mirror_count(&self) -> usize {
        self.mirror_state.len()
    }

    pub fn unresolved_mirror_batches(&self) -> Vec<UnresolvedMirrorBatch> {
        self.mirror_state
            .unresolved
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .cloned()
            .collect()
    }

    pub async fn drain_d1_mirror(&self, timeout: Duration) -> bool {
        let deadline = tokio::time::Instant::now() + timeout;
        while tokio::time::Instant::now() < deadline {
            if self.metrics.d1_mirror_queue_depth.load(Ordering::Acquire) == 0 {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        self.metrics.d1_mirror_queue_depth.load(Ordering::Acquire) == 0
    }

    /// Forces an immediate generational WAL compaction into a compressed `GLXB` v2 `.jsonb` snapshot.
    pub fn compact_now(&self) -> Result<usize, StudioError> {
        let mut guard = self.state.write();
        self.compact_locked(&mut guard)
    }

    fn durability_mode(&self) -> &'static str {
        match (self.data_dir.is_some(), self.cf_d1.is_some()) {
            (true, true) => "wal_jsonb_d1_mirror",
            (true, false) => "wal_jsonb",
            (false, true) => "memory_d1_mirror",
            (false, false) => "memory",
        }
    }

    fn commit_wal_and_mirror(
        &self,
        snap: &mut LedgerSnapshot,
        entry: LedgerWalEntry,
        mirror_stmts: Vec<(String, Vec<serde_json::Value>)>,
    ) -> Result<(), StudioError> {
        let seq = self
            .metrics
            .authoritative_seq
            .fetch_add(1, Ordering::AcqRel)
            + 1;
        let state_version = self.metrics.state_version.fetch_add(1, Ordering::AcqRel) + 1;
        snap.state_version = state_version;
        self.metrics
            .last_commit_ms
            .store(now_ms_utc(), Ordering::Relaxed);

        if let Some(ref dir) = self.data_dir {
            let _lock = match &self.lock_path {
                Some(lp) => Some(acquire_lock_at(lp, 5_000)?),
                None => None,
            };
            let wal_file_name = {
                let gen_guard = self.wal_gen.lock().unwrap_or_else(|p| p.into_inner());
                gen_guard.active_wal_file.clone()
            };
            let wal_path = dir.join(&wal_file_name);
            let rec = SequencedWalRecord {
                seq,
                state_version,
                entry,
            };
            let appended = append_wal_record(&wal_path, &rec)?;
            write_seq_file(dir, seq);
            let wal_recs = self.metrics.wal_records.fetch_add(1, Ordering::Relaxed) + 1;
            self.metrics
                .wal_bytes
                .fetch_add(appended, Ordering::Relaxed);

            if wal_recs as usize >= wal_compaction_threshold() {
                self.compact_locked(snap)?;
            }
        }

        if !mirror_stmts.is_empty() {
            enqueue_mirror_batch(
                &self.cf_d1,
                &self.cf_write_tx,
                &self.metrics,
                &self.mirror_state,
                mirror_stmts,
                seq,
            );
        }
        Ok(())
    }

    fn compact_locked(&self, snap: &mut LedgerSnapshot) -> Result<usize, StudioError> {
        let Some(ref dir) = self.data_dir else {
            return Ok(0);
        };
        let auth_seq = self.metrics.authoritative_seq.load(Ordering::Acquire);
        snap.compacted_seq = auth_seq;
        let bytes_written = write_compressed_snapshot(dir, snap)?;

        let mut gen_guard = self.wal_gen.lock().unwrap_or_else(|p| p.into_inner());
        let old_wal = gen_guard.active_wal_file.clone();
        let next_gen_id = gen_guard.generation_id + 1;
        let next_wal = format!("d1_wal_g{next_gen_id}.jsonl");

        // Two-phase generation transition (GALXAI crash-safe rotation)
        let retiring = WalGenerationManifest {
            generation_id: next_gen_id,
            active_wal_file: next_wal.clone(),
            first_seq: auth_seq + 1,
            snapshot_seq: auth_seq,
            previous_wal_file: Some(old_wal.clone()),
            status: GenerationStatus::Retiring,
        };
        write_generation_manifest(dir, &retiring)?;

        let _ = fs::remove_file(dir.join(&old_wal));

        let active = WalGenerationManifest {
            previous_wal_file: None,
            status: GenerationStatus::Active,
            ..retiring
        };
        write_generation_manifest(dir, &active)?;
        *gen_guard = active;

        self.metrics
            .active_generation
            .store(next_gen_id, Ordering::Release);
        self.metrics.wal_records.store(0, Ordering::Relaxed);
        self.metrics.wal_bytes.store(0, Ordering::Relaxed);
        self.metrics.compactions.fetch_add(1, Ordering::Relaxed);
        Ok(bytes_written)
    }

    async fn hydrate_from_d1_inner(&self) -> Result<usize, StudioError> {
        let Some(ref d1) = self.cf_d1 else {
            return Ok(0);
        };
        let (shards_res, pubs_res, glxb_res) = tokio::join!(
            d1.query(
                "SELECT r2_key, bucket, shard_id, seq, format_version, encoding, key_interned, record_count, byte_size, raw_byte_size, min_timestamp_ms, max_timestamp_ms, crc32, sha256, created_at FROM telemetry_shards",
                vec![],
            ),
            d1.query(
                "SELECT revision, published_at_ms, next_refresh_at_ms, cadence_seconds, trigger_source, observed_turns, observed_models, sealed_shards, newly_sealed_shards, shards_compacted, snapshot_sha256 FROM ranking_publication_snapshots ORDER BY revision DESC LIMIT 64",
                vec![],
            ),
            d1.query(
                "SELECT revision, route, shard_id, schema_id, file_name, record_count, byte_size, raw_byte_size, compressed, compression_ratio, sha256, state_version, updated_at_ms FROM ranking_glxb_shards ORDER BY revision DESC, shard_id ASC",
                vec![],
            ),
        );

        let mut hydrated = 0usize;
        let mut guard = self.state.write();

        if let Ok(rows) = shards_res {
            for row in rows {
                if let (Some(r2_key), Some(bucket), Some(sha256)) = (
                    row.get("r2_key").and_then(|v| v.as_str()),
                    row.get("bucket").and_then(|v| v.as_str()),
                    row.get("sha256").and_then(|v| v.as_str()),
                ) {
                    let desc = TelemetryShardDescriptor {
                        r2_key: r2_key.to_string(),
                        bucket: bucket.to_string(),
                        shard_id: row.get("shard_id").and_then(|v| v.as_u64()).unwrap_or(0)
                            as usize,
                        seq: row.get("seq").and_then(|v| v.as_u64()).unwrap_or(0),
                        format_version: row
                            .get("format_version")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(3) as u16,
                        encoding: row.get("encoding").and_then(|v| v.as_u64()).unwrap_or(1) as u8,
                        key_interned: row
                            .get("key_interned")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(1)
                            != 0,
                        record_count: row
                            .get("record_count")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as usize,
                        byte_size: row.get("byte_size").and_then(|v| v.as_u64()).unwrap_or(0)
                            as usize,
                        raw_byte_size: row
                            .get("raw_byte_size")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as usize,
                        min_timestamp_ms: row
                            .get("min_timestamp_ms")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        max_timestamp_ms: row
                            .get("max_timestamp_ms")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        crc32: row.get("crc32").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                        sha256: sha256.to_string(),
                        created_at: row
                            .get("created_at")
                            .and_then(|v| v.as_str())
                            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                            .map(|dt| dt.with_timezone(&chrono::Utc))
                            .unwrap_or_else(chrono::Utc::now),
                    };
                    guard.telemetry_shards.insert(desc.r2_key.clone(), desc);
                    hydrated += 1;
                }
            }
        }

        if let Ok(rows) = pubs_res {
            for row in rows {
                if let (Some(rev), Some(sha)) = (
                    row.get("revision").and_then(|v| v.as_u64()),
                    row.get("snapshot_sha256").and_then(|v| v.as_str()),
                ) {
                    let rec = CuratedPublicationRecord {
                        revision: rev,
                        published_at_ms: row
                            .get("published_at_ms")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        next_refresh_at_ms: row
                            .get("next_refresh_at_ms")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        cadence_seconds: row
                            .get("cadence_seconds")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(900),
                        trigger_source: row
                            .get("trigger_source")
                            .and_then(|v| v.as_str())
                            .unwrap_or("d1_hydrated")
                            .to_string(),
                        observed_turns: row
                            .get("observed_turns")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        observed_models: row
                            .get("observed_models")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as usize,
                        sealed_shards: row
                            .get("sealed_shards")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as usize,
                        newly_sealed_shards: row
                            .get("newly_sealed_shards")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as usize,
                        shards_compacted: row
                            .get("shards_compacted")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as usize,
                        snapshot_sha256: sha.to_string(),
                    };
                    guard
                        .curated_publications
                        .retain(|existing| existing.revision != rec.revision);
                    guard.curated_publications.push(rec);
                    hydrated += 1;
                }
            }
            guard
                .curated_publications
                .sort_by(|a, b| b.revision.cmp(&a.revision));
            guard.curated_publications.truncate(64);
        }

        if let Ok(rows) = glxb_res {
            for row in rows {
                if let (Some(rev), Some(route), Some(file_name), Some(sha256)) = (
                    row.get("revision").and_then(|v| v.as_u64()),
                    row.get("route").and_then(|v| v.as_str()),
                    row.get("file_name").and_then(|v| v.as_str()),
                    row.get("sha256").and_then(|v| v.as_str()),
                ) {
                    let rec = D1GlxbShardCatalogRecord {
                        revision: rev,
                        route: route.to_string(),
                        shard_id: row.get("shard_id").and_then(|v| v.as_u64()).unwrap_or(0)
                            as usize,
                        schema_id: row
                            .get("schema_id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("meowacc.rankings.sharded_jsonb/v1")
                            .to_string(),
                        file_name: file_name.to_string(),
                        record_count: row
                            .get("record_count")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as usize,
                        byte_size: row.get("byte_size").and_then(|v| v.as_u64()).unwrap_or(0)
                            as usize,
                        raw_byte_size: row
                            .get("raw_byte_size")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as usize,
                        compressed: row.get("compressed").and_then(|v| v.as_u64()).unwrap_or(1)
                            != 0,
                        compression_ratio: row
                            .get("compression_ratio")
                            .and_then(|v| v.as_f64())
                            .unwrap_or(1.0),
                        sha256: sha256.to_string(),
                        state_version: row
                            .get("state_version")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        updated_at_ms: row
                            .get("updated_at_ms")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                    };
                    guard.glxb_shard_catalog.insert(glxb_catalog_key(&rec), rec);
                    hydrated += 1;
                }
            }
        }

        Ok(hydrated)
    }
}

fn sql_save_telemetry_shard(desc: &TelemetryShardDescriptor) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT INTO telemetry_shards (
            r2_key, bucket, shard_id, seq, format_version, encoding, key_interned,
            record_count, byte_size, raw_byte_size, min_timestamp_ms, max_timestamp_ms,
            crc32, sha256, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
        ON CONFLICT(r2_key) DO UPDATE SET
            record_count = excluded.record_count,
            byte_size = excluded.byte_size,
            raw_byte_size = excluded.raw_byte_size,
            min_timestamp_ms = excluded.min_timestamp_ms,
            max_timestamp_ms = excluded.max_timestamp_ms,
            crc32 = excluded.crc32,
            sha256 = excluded.sha256"
            .to_string(),
        vec![
            serde_json::json!(desc.r2_key),
            serde_json::json!(desc.bucket),
            serde_json::json!(desc.shard_id),
            serde_json::json!(desc.seq),
            serde_json::json!(desc.format_version),
            serde_json::json!(desc.encoding),
            serde_json::json!(if desc.key_interned { 1 } else { 0 }),
            serde_json::json!(desc.record_count),
            serde_json::json!(desc.byte_size),
            serde_json::json!(desc.raw_byte_size),
            serde_json::json!(desc.min_timestamp_ms),
            serde_json::json!(desc.max_timestamp_ms),
            serde_json::json!(desc.crc32),
            serde_json::json!(desc.sha256),
            serde_json::json!(desc.created_at.to_rfc3339()),
        ],
    )
}

fn sql_save_curated_publication(
    rec: &CuratedPublicationRecord,
    state_version: u64,
) -> Vec<(String, Vec<serde_json::Value>)> {
    let insert_pub = (
        "INSERT INTO ranking_publication_snapshots (
            revision, published_at_ms, next_refresh_at_ms, cadence_seconds, trigger_source,
            observed_turns, observed_models, sealed_shards, newly_sealed_shards,
            shards_compacted, snapshot_sha256
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
        ON CONFLICT(revision) DO UPDATE SET
            published_at_ms = excluded.published_at_ms,
            next_refresh_at_ms = excluded.next_refresh_at_ms,
            observed_turns = excluded.observed_turns,
            observed_models = excluded.observed_models,
            sealed_shards = excluded.sealed_shards,
            snapshot_sha256 = excluded.snapshot_sha256"
            .to_string(),
        vec![
            serde_json::json!(rec.revision),
            serde_json::json!(rec.published_at_ms),
            serde_json::json!(rec.next_refresh_at_ms),
            serde_json::json!(rec.cadence_seconds),
            serde_json::json!(rec.trigger_source),
            serde_json::json!(rec.observed_turns),
            serde_json::json!(rec.observed_models),
            serde_json::json!(rec.sealed_shards),
            serde_json::json!(rec.newly_sealed_shards),
            serde_json::json!(rec.shards_compacted),
            serde_json::json!(rec.snapshot_sha256),
        ],
    );
    // Monotonic optimistic state_version guard (exact GALXAI-NEW-main 0008 pattern)
    let update_schedule = (
        "UPDATE ranking_schedule_state
         SET latest_revision = ?1,
             last_published_at_ms = ?2,
             next_refresh_at_ms = ?3,
             cadence_seconds = ?4,
             bundle_sha256 = ?5,
             state_version = ?6,
             updated_at = datetime('now')
         WHERE schedule_id = 'primary' AND state_version < ?6"
            .to_string(),
        vec![
            serde_json::json!(rec.revision),
            serde_json::json!(rec.published_at_ms),
            serde_json::json!(rec.next_refresh_at_ms),
            serde_json::json!(rec.cadence_seconds),
            serde_json::json!(rec.snapshot_sha256),
            serde_json::json!(state_version),
        ],
    );
    vec![insert_pub, update_schedule]
}

fn sql_save_glxb_shard_catalog(
    records: &[D1GlxbShardCatalogRecord],
    state_version: u64,
) -> Vec<(String, Vec<serde_json::Value>)> {
    let mut stmts = Vec::with_capacity(records.len() + 1);
    let mut total_compressed = 0usize;
    let mut total_raw = 0usize;
    for rec in records {
        total_compressed = total_compressed.saturating_add(rec.byte_size);
        total_raw = total_raw.saturating_add(rec.raw_byte_size);
        stmts.push((
            "INSERT INTO ranking_glxb_shards (
                revision, route, shard_id, schema_id, file_name, record_count,
                byte_size, raw_byte_size, compressed, compression_ratio, sha256,
                state_version, updated_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
            ON CONFLICT(revision, route, shard_id) DO UPDATE SET
                file_name = excluded.file_name,
                record_count = excluded.record_count,
                byte_size = excluded.byte_size,
                raw_byte_size = excluded.raw_byte_size,
                compressed = excluded.compressed,
                compression_ratio = excluded.compression_ratio,
                sha256 = excluded.sha256,
                state_version = excluded.state_version,
                updated_at_ms = excluded.updated_at_ms
            WHERE ranking_glxb_shards.state_version <= excluded.state_version"
                .to_string(),
            vec![
                serde_json::json!(rec.revision),
                serde_json::json!(rec.route),
                serde_json::json!(rec.shard_id),
                serde_json::json!(rec.schema_id),
                serde_json::json!(rec.file_name),
                serde_json::json!(rec.record_count),
                serde_json::json!(rec.byte_size),
                serde_json::json!(rec.raw_byte_size),
                serde_json::json!(if rec.compressed { 1 } else { 0 }),
                serde_json::json!(rec.compression_ratio),
                serde_json::json!(rec.sha256),
                serde_json::json!(state_version),
                serde_json::json!(rec.updated_at_ms),
            ],
        ));
    }
    if !records.is_empty() {
        stmts.push((
            "UPDATE ranking_schedule_state
             SET total_compressed_bytes = ?1,
                 total_raw_bytes = ?2,
                 state_version = ?3,
                 updated_at = datetime('now')
             WHERE schedule_id = 'primary' AND state_version < ?3"
                .to_string(),
            vec![
                serde_json::json!(total_compressed),
                serde_json::json!(total_raw),
                serde_json::json!(state_version),
            ],
        ));
    }
    stmts
}

impl IReleaseLedger for D1Ledger {
    fn upsert_catalog_entry(&self, entry: CatalogEntry) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard.catalog.insert(entry.slug.clone(), entry.clone());
        let stmts = vec![(
            "INSERT INTO catalog_releases (
                slug, catalog, name, line, status, platform, href, field, ink, icon, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, datetime('now'))
             ON CONFLICT(slug) DO UPDATE SET
               catalog = excluded.catalog,
               name = excluded.name,
               line = excluded.line,
               status = excluded.status,
               platform = excluded.platform,
               href = excluded.href,
               field = excluded.field,
               ink = excluded.ink,
               icon = excluded.icon,
               updated_at = datetime('now')"
                .to_string(),
            vec![
                serde_json::json!(entry.slug),
                serde_json::json!(entry.catalog),
                serde_json::json!(entry.name),
                serde_json::json!(entry.line),
                serde_json::json!(format!("{:?}", entry.status)),
                serde_json::json!(entry.platform),
                serde_json::json!(entry.href),
                serde_json::json!(entry.field),
                serde_json::json!(entry.ink),
                serde_json::json!(entry.icon),
            ],
        )];
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::UpsertCatalog { entry }, stmts)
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
        guard.manifests.insert(record.slug.clone(), record.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveManifest { record },
            Vec::new(),
        )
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
        guard.audit_events.push(event.clone());
        if guard.audit_events.len() > 2000 {
            let drain_count = guard.audit_events.len() - 2000;
            guard.audit_events.drain(0..drain_count);
        }
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::RecordAudit { event },
            Vec::new(),
        )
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
        let stmt = sql_save_telemetry_shard(&desc);
        guard
            .telemetry_shards
            .insert(desc.r2_key.clone(), desc.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveTelemetryShard { desc },
            vec![stmt],
        )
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
            let stmts = vec![(
                "DELETE FROM telemetry_shards WHERE r2_key = ?1".to_string(),
                vec![serde_json::json!(r2_key)],
            )];
            self.commit_wal_and_mirror(
                &mut guard,
                LedgerWalEntry::DeleteTelemetryShard {
                    r2_key: r2_key.to_string(),
                },
                stmts,
            )?;
        }
        Ok(removed)
    }

    fn save_curated_publication(
        &self,
        record: CuratedPublicationRecord,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .curated_publications
            .retain(|r| r.revision != record.revision);
        guard.curated_publications.push(record.clone());
        guard
            .curated_publications
            .sort_by(|a, b| b.revision.cmp(&a.revision));
        guard.curated_publications.truncate(64);
        let next_state_ver = self.metrics.state_version.load(Ordering::Acquire) + 1;
        let stmts = sql_save_curated_publication(&record, next_state_ver);
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveCuratedPublication { record },
            stmts,
        )
    }

    fn latest_curated_publication(&self) -> Option<CuratedPublicationRecord> {
        let guard = self.state.read();
        guard.curated_publications.first().cloned()
    }

    fn list_curated_publications(&self, limit: usize) -> Vec<CuratedPublicationRecord> {
        let guard = self.state.read();
        guard
            .curated_publications
            .iter()
            .take(limit)
            .cloned()
            .collect()
    }

    fn save_glxb_shard_catalog(
        &self,
        records: Vec<D1GlxbShardCatalogRecord>,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let next_state_ver = self.metrics.state_version.load(Ordering::Acquire) + 1;
        let stamped: Vec<D1GlxbShardCatalogRecord> = records
            .into_iter()
            .map(|mut r| {
                r.state_version = next_state_ver;
                r
            })
            .collect();
        for rec in &stamped {
            guard
                .glxb_shard_catalog
                .insert(glxb_catalog_key(rec), rec.clone());
        }
        let stmts = sql_save_glxb_shard_catalog(&stamped, next_state_ver);
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveGlxbShardCatalog { records: stamped },
            stmts,
        )
    }

    fn list_glxb_shard_catalog(&self) -> Vec<D1GlxbShardCatalogRecord> {
        let guard = self.state.read();
        let mut items: Vec<D1GlxbShardCatalogRecord> =
            guard.glxb_shard_catalog.values().cloned().collect();
        items.sort_by(|a, b| {
            b.revision
                .cmp(&a.revision)
                .then(a.route.cmp(&b.route))
                .then(a.shard_id.cmp(&b.shard_id))
        });
        items
    }

    fn persistence_stats(&self) -> D1PersistenceStats {
        self.metrics.snapshot(
            self.durability_mode(),
            self.mirror_state.len(),
            self.mirror_state.oldest_seq(),
            self.cf_d1.is_some(),
        )
    }

    fn replay_unresolved_d1_mirrors(&self) -> ReleaseBoxFuture<'_, usize> {
        Box::pin(async move {
            let Some(ref d1) = self.cf_d1 else {
                return Ok(0);
            };
            replay_unresolved_batches(d1, &self.metrics, &self.mirror_state).await
        })
    }

    fn hydrate_from_remote_d1(&self) -> ReleaseBoxFuture<'_, usize> {
        Box::pin(async move { self.hydrate_from_d1_inner().await })
    }

    fn save_org(&self, org: OrgAccount) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let stored = StoredOrgAccount::from(org);
        guard.orgs.insert(stored.org_id.clone(), stored.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveOrg { org: stored },
            Vec::new(),
        )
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
        guard.seats.insert(seat.seat_id.clone(), seat.clone());
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::SaveSeat { seat }, Vec::new())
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
        guard.org_audit_log.push(entry.clone());
        if guard.org_audit_log.len() > 5000 {
            let drain = guard.org_audit_log.len() - 5000;
            guard.org_audit_log.drain(0..drain);
        }
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::RecordOrgAudit { entry },
            Vec::new(),
        )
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
        let stored = StoredUserAccount::from(user);
        guard
            .users
            .insert(stored.account_id.clone(), stored.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveUser { user: stored },
            Vec::new(),
        )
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
        guard
            .sessions
            .insert(session.session_id.clone(), session.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveSession { session },
            Vec::new(),
        )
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
                let now = chrono::Utc::now();
                sess.revoked_at = Some(now);
                self.commit_wal_and_mirror(
                    &mut guard,
                    LedgerWalEntry::RevokeSession {
                        account_id: account_id.to_string(),
                        session_id: session_id.to_string(),
                        revoked_at: now,
                    },
                    Vec::new(),
                )?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn save_scoped_token(&self, token: ScopedApiToken) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .scoped_tokens
            .insert(token.token_id.clone(), token.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveScopedToken { token },
            Vec::new(),
        )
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
                let now = chrono::Utc::now();
                tok.revoked_at = Some(now);
                self.commit_wal_and_mirror(
                    &mut guard,
                    LedgerWalEntry::RevokeScopedToken {
                        org_id: org_id.to_string(),
                        token_id: token_id.to_string(),
                        revoked_at: now,
                    },
                    Vec::new(),
                )?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn save_org_billing(&self, record: OrgBillingRecord) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .org_billing
            .insert(record.org_id.clone(), record.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveOrgBilling { record },
            Vec::new(),
        )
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
            .insert(session.session_id.clone(), session.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveCheckoutSession { session },
            Vec::new(),
        )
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
        list.insert(0, invoice.clone());
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        if list.len() > 100 {
            list.truncate(100);
        }
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveBillingInvoice { invoice },
            Vec::new(),
        )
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
        guard
            .webhook_events
            .insert(event.event_id.clone(), event.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::ClaimWebhookEvent { event },
            Vec::new(),
        )?;
        Ok(true)
    }

    fn release_webhook_event_claim(&self, event_id: &str) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        if guard.webhook_events.remove(event_id).is_some() {
            self.commit_wal_and_mirror(
                &mut guard,
                LedgerWalEntry::ReleaseWebhookClaim {
                    event_id: event_id.to_string(),
                },
                Vec::new(),
            )?;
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
            rec.org_id = org_id.clone();
            rec.outcome = Some(outcome.clone());
            rec.detail = detail.clone();
            self.commit_wal_and_mirror(
                &mut guard,
                LedgerWalEntry::UpdateWebhookOutcome {
                    event_id: event_id.to_string(),
                    org_id,
                    outcome,
                    detail,
                },
                Vec::new(),
            )?;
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
