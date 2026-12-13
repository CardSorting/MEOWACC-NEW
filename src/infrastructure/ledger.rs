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
    CreditPublication, CreditRating, CreditWatchCase, CreditWatchCaseStatus, CreditWatchDirection,
    CuratedPublicationRecord, D1GlxbShardCatalogRecord, D1PersistenceStats, DecisionAuthority,
    EvidenceItem, EvidenceSufficiency, ExternalEvidenceRecord, IReleaseLedger, OrgAccount,
    OrgAuditEntry, OrgBillingRecord, PillarId, ProviderRatingState, PublicationKind,
    PublicationParagraph, RatingActionRecord, RatingActionType, RatingOutlook, RatingStatus,
    ReleaseAuditEvent, ReleaseBoxFuture, ReleaseManifestRecord, ScopedApiToken, StoredOrgAccount,
    StoredUserAccount, StudioError, TeamSeat, TelemetryShardDescriptor, UserAccount, UserSession,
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
    #[serde(default)]
    creditwatch_states: HashMap<String, ProviderRatingState>,
    #[serde(default)]
    creditwatch_actions: Vec<RatingActionRecord>,
    #[serde(default)]
    creditwatch_cases: HashMap<String, CreditWatchCase>,
    #[serde(default)]
    creditwatch_publications: HashMap<String, CreditPublication>,
    #[serde(default)]
    creditwatch_external_evidence: HashMap<String, ExternalEvidenceRecord>,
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
    SaveCreditWatchState {
        state: ProviderRatingState,
    },
    SaveCreditWatchAction {
        action: RatingActionRecord,
    },
    SaveCreditWatchCase {
        case: CreditWatchCase,
    },
    SaveCreditWatchPublication {
        publication: CreditPublication,
    },
    SaveCreditWatchExternalEvidence {
        evidence: ExternalEvidenceRecord,
    },
    ResolveCreditWatchExternalEvidence {
        evidence_id: String,
        resolution_note: String,
        resolved_at_ms: u64,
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
        LedgerWalEntry::SaveCreditWatchState { state } => {
            snap.creditwatch_states
                .insert(state.provider_id.clone(), state);
        }
        LedgerWalEntry::SaveCreditWatchAction { action } => {
            snap.creditwatch_actions
                .retain(|existing| existing.action_id != action.action_id);
            snap.creditwatch_actions.push(action);
            snap.creditwatch_actions
                .sort_by(|a, b| b.decided_at_ms.cmp(&a.decided_at_ms));
            if snap.creditwatch_actions.len() > 2500 {
                snap.creditwatch_actions.truncate(2500);
            }
        }
        LedgerWalEntry::SaveCreditWatchCase { case } => {
            snap.creditwatch_cases.insert(case.case_id.clone(), case);
        }
        LedgerWalEntry::SaveCreditWatchPublication { publication } => {
            snap.creditwatch_publications
                .insert(publication.publication_id.clone(), publication);
        }
        LedgerWalEntry::SaveCreditWatchExternalEvidence { evidence } => {
            snap.creditwatch_external_evidence
                .insert(evidence.evidence_id.clone(), evidence);
        }
        LedgerWalEntry::ResolveCreditWatchExternalEvidence {
            evidence_id,
            resolution_note,
            resolved_at_ms,
        } => {
            if let Some(ev) = snap.creditwatch_external_evidence.get_mut(&evidence_id) {
                ev.active = false;
                ev.resolved_at_ms = Some(resolved_at_ms);
                ev.resolution_note = Some(resolution_note);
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
        let (
            shards_res,
            pubs_res,
            glxb_res,
            cw_states_res,
            cw_actions_res,
            cw_cases_res,
            cw_pubs_res,
            cw_ext_res,
        ) = tokio::join!(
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
            d1.query(
                "SELECT provider_id, current_rating, status, outlook, creditwatch, active_creditwatch_case_id, authority, committee_override, methodology_version, last_action_id, last_action_type, last_decided_at_ms, last_reviewed_at_ms, next_review_due_ms, observation_window_start_ms, observation_window_end_ms, observed_turns_at_decision, evidence_sufficiency, analyst_notes FROM creditwatch_provider_ratings",
                vec![],
            ),
            d1.query(
                "SELECT action_id, provider_id, provider_display_name, action_type, authority, committee_chair, methodology_version, previous_rating, new_rating, previous_outlook, new_outlook, creditwatch_direction, analytical_rationale, supporting_evidence_json, triggering_events_json, observation_window_start_ms, observation_window_end_ms, observed_turns, evidence_sufficiency, confidence_assessment, decided_at_ms, publication_id, record_sha256 FROM creditwatch_rating_actions ORDER BY decided_at_ms DESC LIMIT 2000",
                vec![],
            ),
            d1.query(
                "SELECT case_id, provider_id, provider_display_name, rating_at_placement, direction, status, authority, placed_at_ms, resolved_at_ms, expected_resolution_window, trigger_events_json, analytical_basis, monitoring_criteria_json, placement_bulletin_id, resolution_bulletin_id, resolution_action_id, resolution_summary FROM creditwatch_surveillance_cases ORDER BY placed_at_ms DESC LIMIT 1000",
                vec![],
            ),
            d1.query(
                "SELECT publication_id, kind, provider_id, provider_display_name, title, subtitle, dateline, published_at_ms, methodology_version, authority, rating_at_publication, previous_rating, outlook_at_publication, creditwatch_at_publication, related_action_id, related_case_id, summary, paragraphs_json, key_metrics_json, disclosures_json, document_sha256 FROM creditwatch_publications ORDER BY published_at_ms DESC LIMIT 2000",
                vec![],
            ),
            d1.query(
                "SELECT evidence_id, provider_id, pillar, category, severity, headline, detail, source_reference, submitted_by, observed_at_ms, recorded_at_ms, active, resolved_at_ms, resolution_note FROM creditwatch_external_evidence ORDER BY recorded_at_ms DESC LIMIT 1000",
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

        // Hydrate CreditWatch ratings agency tables on cold Container restart (gracefully ignored
        // when connected to a D1 database that has not yet applied migration 0009).
        if let Ok(rows) = cw_states_res {
            for row in rows {
                if let (Some(provider_id), Some(rating_str)) = (
                    row.get("provider_id").and_then(|v| v.as_str()),
                    row.get("current_rating").and_then(|v| v.as_str()),
                ) {
                    let Some(current_rating) = CreditRating::parse_code(rating_str) else {
                        continue;
                    };
                    let state = ProviderRatingState {
                        provider_id: provider_id.to_string(),
                        current_rating,
                        status: parse_sql_enum(&row, "status").unwrap_or(RatingStatus::NotRated),
                        outlook: parse_sql_enum(&row, "outlook")
                            .unwrap_or(RatingOutlook::NotMeaningful),
                        creditwatch: parse_sql_enum(&row, "creditwatch")
                            .unwrap_or(CreditWatchDirection::None),
                        active_creditwatch_case_id: row
                            .get("active_creditwatch_case_id")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                        authority: parse_sql_enum(&row, "authority")
                            .unwrap_or(DecisionAuthority::AlgorithmicSurveillance),
                        committee_override: row
                            .get("committee_override")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0)
                            != 0,
                        methodology_version: row
                            .get("methodology_version")
                            .and_then(|v| v.as_str())
                            .unwrap_or("CW-METH-2026.1")
                            .to_string(),
                        last_action_id: row
                            .get("last_action_id")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                        last_action_type: parse_sql_enum(&row, "last_action_type"),
                        last_decided_at_ms: row
                            .get("last_decided_at_ms")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        last_reviewed_at_ms: row
                            .get("last_reviewed_at_ms")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        next_review_due_ms: row
                            .get("next_review_due_ms")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        observation_window_start_ms: row
                            .get("observation_window_start_ms")
                            .and_then(|v| v.as_u64()),
                        observation_window_end_ms: row
                            .get("observation_window_end_ms")
                            .and_then(|v| v.as_u64()),
                        observed_turns_at_decision: row
                            .get("observed_turns_at_decision")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        evidence_sufficiency: parse_sql_enum(&row, "evidence_sufficiency")
                            .unwrap_or(EvidenceSufficiency::Insufficient),
                        analyst_notes: row
                            .get("analyst_notes")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                    };
                    guard
                        .creditwatch_states
                        .insert(provider_id.to_ascii_lowercase(), state);
                    hydrated += 1;
                }
            }
        }

        if let Ok(rows) = cw_actions_res {
            for row in rows {
                if let (
                    Some(action_id),
                    Some(provider_id),
                    Some(provider_display_name),
                    Some(action_type),
                    Some(previous_rating),
                    Some(new_rating),
                ) = (
                    row.get("action_id").and_then(|v| v.as_str()),
                    row.get("provider_id").and_then(|v| v.as_str()),
                    row.get("provider_display_name").and_then(|v| v.as_str()),
                    parse_sql_enum::<RatingActionType>(&row, "action_type"),
                    row.get("previous_rating")
                        .and_then(|v| v.as_str())
                        .and_then(CreditRating::parse_code),
                    row.get("new_rating")
                        .and_then(|v| v.as_str())
                        .and_then(CreditRating::parse_code),
                ) {
                    let rec = RatingActionRecord {
                        action_id: action_id.to_string(),
                        provider_id: provider_id.to_string(),
                        provider_display_name: provider_display_name.to_string(),
                        action_type,
                        authority: parse_sql_enum(&row, "authority")
                            .unwrap_or(DecisionAuthority::AlgorithmicSurveillance),
                        committee_chair: row
                            .get("committee_chair")
                            .and_then(|v| v.as_str())
                            .unwrap_or("MEOW/ACC Surveillance Engine")
                            .to_string(),
                        methodology_version: row
                            .get("methodology_version")
                            .and_then(|v| v.as_str())
                            .unwrap_or("CW-METH-2026.1")
                            .to_string(),
                        previous_rating,
                        new_rating,
                        previous_outlook: parse_sql_enum(&row, "previous_outlook")
                            .unwrap_or(RatingOutlook::NotMeaningful),
                        new_outlook: parse_sql_enum(&row, "new_outlook")
                            .unwrap_or(RatingOutlook::NotMeaningful),
                        creditwatch_direction: parse_sql_enum(&row, "creditwatch_direction")
                            .unwrap_or(CreditWatchDirection::None),
                        analytical_rationale: row
                            .get("analytical_rationale")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        supporting_evidence: parse_sql_json::<Vec<EvidenceItem>>(
                            &row,
                            "supporting_evidence_json",
                        )
                        .unwrap_or_default(),
                        triggering_events: parse_sql_json::<Vec<String>>(
                            &row,
                            "triggering_events_json",
                        )
                        .unwrap_or_default(),
                        observation_window_start_ms: row
                            .get("observation_window_start_ms")
                            .and_then(|v| v.as_u64()),
                        observation_window_end_ms: row
                            .get("observation_window_end_ms")
                            .and_then(|v| v.as_u64()),
                        observed_turns: row
                            .get("observed_turns")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        evidence_sufficiency: parse_sql_enum(&row, "evidence_sufficiency")
                            .unwrap_or(EvidenceSufficiency::Insufficient),
                        confidence_assessment: row
                            .get("confidence_assessment")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        decided_at_ms: row
                            .get("decided_at_ms")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        publication_id: row
                            .get("publication_id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        record_sha256: row
                            .get("record_sha256")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                    };
                    guard
                        .creditwatch_actions
                        .retain(|a| a.action_id != rec.action_id);
                    guard.creditwatch_actions.push(rec);
                    hydrated += 1;
                }
            }
            guard
                .creditwatch_actions
                .sort_by(|a, b| b.decided_at_ms.cmp(&a.decided_at_ms));
            guard.creditwatch_actions.truncate(2_000);
        }

        if let Ok(rows) = cw_cases_res {
            for row in rows {
                if let (
                    Some(case_id),
                    Some(provider_id),
                    Some(provider_display_name),
                    Some(rating_at_placement),
                    Some(direction),
                ) = (
                    row.get("case_id").and_then(|v| v.as_str()),
                    row.get("provider_id").and_then(|v| v.as_str()),
                    row.get("provider_display_name").and_then(|v| v.as_str()),
                    row.get("rating_at_placement")
                        .and_then(|v| v.as_str())
                        .and_then(CreditRating::parse_code),
                    parse_sql_enum::<CreditWatchDirection>(&row, "direction"),
                ) {
                    let rec = CreditWatchCase {
                        case_id: case_id.to_string(),
                        provider_id: provider_id.to_string(),
                        provider_display_name: provider_display_name.to_string(),
                        rating_at_placement,
                        direction,
                        status: parse_sql_enum(&row, "status")
                            .unwrap_or(CreditWatchCaseStatus::Active),
                        authority: parse_sql_enum(&row, "authority")
                            .unwrap_or(DecisionAuthority::RatingCommittee),
                        placed_at_ms: row
                            .get("placed_at_ms")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        resolved_at_ms: row.get("resolved_at_ms").and_then(|v| v.as_u64()),
                        expected_resolution_window: row
                            .get("expected_resolution_window")
                            .and_then(|v| v.as_str())
                            .unwrap_or("30 days")
                            .to_string(),
                        trigger_events: parse_sql_json::<Vec<String>>(&row, "trigger_events_json")
                            .unwrap_or_default(),
                        analytical_basis: row
                            .get("analytical_basis")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        monitoring_criteria: parse_sql_json::<Vec<String>>(
                            &row,
                            "monitoring_criteria_json",
                        )
                        .unwrap_or_default(),
                        placement_bulletin_id: row
                            .get("placement_bulletin_id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        resolution_bulletin_id: row
                            .get("resolution_bulletin_id")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                        resolution_action_id: row
                            .get("resolution_action_id")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                        resolution_summary: row
                            .get("resolution_summary")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                    };
                    guard.creditwatch_cases.insert(rec.case_id.clone(), rec);
                    hydrated += 1;
                }
            }
        }

        if let Ok(rows) = cw_pubs_res {
            for row in rows {
                if let (Some(publication_id), Some(kind), Some(title)) = (
                    row.get("publication_id").and_then(|v| v.as_str()),
                    parse_sql_enum::<PublicationKind>(&row, "kind"),
                    row.get("title").and_then(|v| v.as_str()),
                ) {
                    let rec = CreditPublication {
                        publication_id: publication_id.to_string(),
                        kind,
                        provider_id: row
                            .get("provider_id")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                        provider_display_name: row
                            .get("provider_display_name")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                        title: title.to_string(),
                        subtitle: row
                            .get("subtitle")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        dateline: row
                            .get("dateline")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        published_at_ms: row
                            .get("published_at_ms")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        methodology_version: row
                            .get("methodology_version")
                            .and_then(|v| v.as_str())
                            .unwrap_or("CW-METH-2026.1")
                            .to_string(),
                        authority: parse_sql_enum(&row, "authority")
                            .unwrap_or(DecisionAuthority::AlgorithmicSurveillance),
                        rating_at_publication: row
                            .get("rating_at_publication")
                            .and_then(|v| v.as_str())
                            .and_then(CreditRating::parse_code),
                        previous_rating: row
                            .get("previous_rating")
                            .and_then(|v| v.as_str())
                            .and_then(CreditRating::parse_code),
                        outlook_at_publication: parse_sql_enum(&row, "outlook_at_publication"),
                        creditwatch_at_publication: parse_sql_enum(
                            &row,
                            "creditwatch_at_publication",
                        ),
                        related_action_id: row
                            .get("related_action_id")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                        related_case_id: row
                            .get("related_case_id")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                        summary: row
                            .get("summary")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        paragraphs: parse_sql_json::<Vec<PublicationParagraph>>(
                            &row,
                            "paragraphs_json",
                        )
                        .unwrap_or_default(),
                        key_metrics: parse_sql_json::<Vec<EvidenceItem>>(&row, "key_metrics_json")
                            .unwrap_or_default(),
                        disclosures: parse_sql_json::<Vec<String>>(&row, "disclosures_json")
                            .unwrap_or_default(),
                        document_sha256: row
                            .get("document_sha256")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                    };
                    guard
                        .creditwatch_publications
                        .insert(rec.publication_id.clone(), rec);
                    hydrated += 1;
                }
            }
        }

        if let Ok(rows) = cw_ext_res {
            for row in rows {
                if let (Some(evidence_id), Some(provider_id), Some(pillar), Some(headline)) = (
                    row.get("evidence_id").and_then(|v| v.as_str()),
                    row.get("provider_id").and_then(|v| v.as_str()),
                    parse_sql_enum::<PillarId>(&row, "pillar"),
                    row.get("headline").and_then(|v| v.as_str()),
                ) {
                    let rec = ExternalEvidenceRecord {
                        evidence_id: evidence_id.to_string(),
                        provider_id: provider_id.to_string(),
                        pillar,
                        category: row
                            .get("category")
                            .and_then(|v| v.as_str())
                            .unwrap_or("general")
                            .to_string(),
                        severity: row
                            .get("severity")
                            .and_then(|v| v.as_str())
                            .unwrap_or("medium")
                            .to_string(),
                        headline: headline.to_string(),
                        detail: row
                            .get("detail")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        source_reference: row
                            .get("source_reference")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        submitted_by: row
                            .get("submitted_by")
                            .and_then(|v| v.as_str())
                            .unwrap_or("analyst")
                            .to_string(),
                        observed_at_ms: row
                            .get("observed_at_ms")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        recorded_at_ms: row
                            .get("recorded_at_ms")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                        active: row.get("active").and_then(|v| v.as_u64()).unwrap_or(1) != 0,
                        resolved_at_ms: row.get("resolved_at_ms").and_then(|v| v.as_u64()),
                        resolution_note: row
                            .get("resolution_note")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string),
                    };
                    guard
                        .creditwatch_external_evidence
                        .insert(rec.evidence_id.clone(), rec);
                    hydrated += 1;
                }
            }
        }

        Ok(hydrated)
    }
}

fn parse_sql_enum<T: serde::de::DeserializeOwned>(row: &serde_json::Value, col: &str) -> Option<T> {
    let s = row.get(col).and_then(|v| v.as_str())?;
    serde_json::from_value(serde_json::Value::String(s.to_string())).ok()
}

fn parse_sql_json<T: serde::de::DeserializeOwned>(row: &serde_json::Value, col: &str) -> Option<T> {
    let s = row.get(col).and_then(|v| v.as_str())?;
    serde_json::from_str(s).ok()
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

    fn save_creditwatch_provider_state(
        &self,
        state: ProviderRatingState,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .creditwatch_states
            .insert(state.provider_id.clone(), state.clone());
        let stmts = vec![sql_save_creditwatch_state(&state, guard.state_version + 1)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveCreditWatchState { state },
            stmts,
        )
    }

    fn get_creditwatch_provider_state(&self, provider_id: &str) -> Option<ProviderRatingState> {
        let guard = self.state.read();
        guard.creditwatch_states.get(provider_id).cloned()
    }

    fn list_creditwatch_provider_states(&self) -> Vec<ProviderRatingState> {
        let guard = self.state.read();
        guard.creditwatch_states.values().cloned().collect()
    }

    fn save_creditwatch_rating_action(
        &self,
        action: RatingActionRecord,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .creditwatch_actions
            .retain(|existing| existing.action_id != action.action_id);
        guard.creditwatch_actions.push(action.clone());
        guard
            .creditwatch_actions
            .sort_by(|a, b| b.decided_at_ms.cmp(&a.decided_at_ms));
        if guard.creditwatch_actions.len() > 2500 {
            guard.creditwatch_actions.truncate(2500);
        }
        let stmts = vec![sql_save_creditwatch_action(&action)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveCreditWatchAction { action },
            stmts,
        )
    }

    fn list_creditwatch_rating_actions(
        &self,
        provider_id: Option<&str>,
        limit: usize,
    ) -> Vec<RatingActionRecord> {
        let guard = self.state.read();
        let mut items: Vec<RatingActionRecord> = guard
            .creditwatch_actions
            .iter()
            .filter(|a| match provider_id {
                Some(pid) => a.provider_id.eq_ignore_ascii_case(pid),
                None => true,
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.decided_at_ms.cmp(&a.decided_at_ms));
        items.truncate(limit.clamp(1, 500));
        items
    }

    fn save_creditwatch_case(&self, case: CreditWatchCase) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .creditwatch_cases
            .insert(case.case_id.clone(), case.clone());
        let stmts = vec![sql_save_creditwatch_case(&case)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveCreditWatchCase { case },
            stmts,
        )
    }

    fn get_creditwatch_case(&self, case_id: &str) -> Option<CreditWatchCase> {
        let guard = self.state.read();
        guard.creditwatch_cases.get(case_id).cloned()
    }

    fn list_creditwatch_cases(&self, provider_id: Option<&str>) -> Vec<CreditWatchCase> {
        let guard = self.state.read();
        let mut items: Vec<CreditWatchCase> = guard
            .creditwatch_cases
            .values()
            .filter(|c| match provider_id {
                Some(pid) => c.provider_id.eq_ignore_ascii_case(pid),
                None => true,
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.placed_at_ms.cmp(&a.placed_at_ms));
        items
    }

    fn save_creditwatch_publication(&self, pub_doc: CreditPublication) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .creditwatch_publications
            .insert(pub_doc.publication_id.clone(), pub_doc.clone());
        let stmts = vec![sql_save_creditwatch_publication(&pub_doc)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveCreditWatchPublication {
                publication: pub_doc,
            },
            stmts,
        )
    }

    fn get_creditwatch_publication(&self, publication_id: &str) -> Option<CreditPublication> {
        let guard = self.state.read();
        guard.creditwatch_publications.get(publication_id).cloned()
    }

    fn list_creditwatch_publications(
        &self,
        provider_id: Option<&str>,
        limit: usize,
    ) -> Vec<CreditPublication> {
        let guard = self.state.read();
        let mut items: Vec<CreditPublication> = guard
            .creditwatch_publications
            .values()
            .filter(|p| match provider_id {
                Some(pid) => p
                    .provider_id
                    .as_deref()
                    .is_some_and(|x| x.eq_ignore_ascii_case(pid)),
                None => true,
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.published_at_ms.cmp(&a.published_at_ms));
        items.truncate(limit.clamp(1, 500));
        items
    }

    fn save_creditwatch_external_evidence(
        &self,
        item: ExternalEvidenceRecord,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .creditwatch_external_evidence
            .insert(item.evidence_id.clone(), item.clone());
        let stmts = vec![sql_save_creditwatch_external_evidence(&item)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveCreditWatchExternalEvidence { evidence: item },
            stmts,
        )
    }

    fn resolve_creditwatch_external_evidence(
        &self,
        evidence_id: &str,
        resolution_note: String,
        resolved_at_ms: u64,
    ) -> Result<Option<ExternalEvidenceRecord>, StudioError> {
        let mut guard = self.state.write();
        let updated = match guard.creditwatch_external_evidence.get_mut(evidence_id) {
            Some(ev) => {
                ev.active = false;
                ev.resolved_at_ms = Some(resolved_at_ms);
                ev.resolution_note = Some(resolution_note.clone());
                ev.clone()
            }
            None => return Ok(None),
        };
        let stmts = vec![sql_resolve_creditwatch_external_evidence(
            evidence_id,
            &resolution_note,
            resolved_at_ms,
        )];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::ResolveCreditWatchExternalEvidence {
                evidence_id: evidence_id.to_string(),
                resolution_note,
                resolved_at_ms,
            },
            stmts,
        )?;
        Ok(Some(updated))
    }

    fn list_creditwatch_external_evidence(
        &self,
        provider_id: Option<&str>,
    ) -> Vec<ExternalEvidenceRecord> {
        let guard = self.state.read();
        let mut items: Vec<ExternalEvidenceRecord> = guard
            .creditwatch_external_evidence
            .values()
            .filter(|e| match provider_id {
                Some(pid) => e.provider_id.eq_ignore_ascii_case(pid),
                None => true,
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.recorded_at_ms.cmp(&a.recorded_at_ms));
        items
    }

    fn ping(&self) -> Result<(), StudioError> {
        let _guard = self.state.read();
        Ok(())
    }
}

fn enum_sql_str<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|j| j.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn sql_save_creditwatch_state(
    st: &ProviderRatingState,
    state_version: u64,
) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT INTO creditwatch_provider_ratings (
            provider_id, current_rating, status, outlook, creditwatch, active_creditwatch_case_id,
            authority, committee_override, methodology_version, last_action_id, last_action_type,
            last_decided_at_ms, last_reviewed_at_ms, next_review_due_ms,
            observation_window_start_ms, observation_window_end_ms,
            observed_turns_at_decision, evidence_sufficiency, analyst_notes, state_version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
        ON CONFLICT(provider_id) DO UPDATE SET
            current_rating = excluded.current_rating,
            status = excluded.status,
            outlook = excluded.outlook,
            creditwatch = excluded.creditwatch,
            active_creditwatch_case_id = excluded.active_creditwatch_case_id,
            authority = excluded.authority,
            committee_override = excluded.committee_override,
            methodology_version = excluded.methodology_version,
            last_action_id = excluded.last_action_id,
            last_action_type = excluded.last_action_type,
            last_decided_at_ms = excluded.last_decided_at_ms,
            last_reviewed_at_ms = excluded.last_reviewed_at_ms,
            next_review_due_ms = excluded.next_review_due_ms,
            observation_window_start_ms = excluded.observation_window_start_ms,
            observation_window_end_ms = excluded.observation_window_end_ms,
            observed_turns_at_decision = excluded.observed_turns_at_decision,
            evidence_sufficiency = excluded.evidence_sufficiency,
            analyst_notes = excluded.analyst_notes,
            state_version = excluded.state_version"
            .to_string(),
        vec![
            serde_json::json!(st.provider_id),
            serde_json::json!(st.current_rating.as_str()),
            serde_json::json!(enum_sql_str(&st.status)),
            serde_json::json!(enum_sql_str(&st.outlook)),
            serde_json::json!(enum_sql_str(&st.creditwatch)),
            serde_json::json!(st.active_creditwatch_case_id),
            serde_json::json!(enum_sql_str(&st.authority)),
            serde_json::json!(i32::from(st.committee_override)),
            serde_json::json!(st.methodology_version),
            serde_json::json!(st.last_action_id),
            serde_json::json!(st.last_action_type.as_ref().map(enum_sql_str)),
            serde_json::json!(st.last_decided_at_ms),
            serde_json::json!(st.last_reviewed_at_ms),
            serde_json::json!(st.next_review_due_ms),
            serde_json::json!(st.observation_window_start_ms),
            serde_json::json!(st.observation_window_end_ms),
            serde_json::json!(st.observed_turns_at_decision),
            serde_json::json!(enum_sql_str(&st.evidence_sufficiency)),
            serde_json::json!(st.analyst_notes),
            serde_json::json!(state_version),
        ],
    )
}

fn sql_save_creditwatch_action(a: &RatingActionRecord) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO creditwatch_rating_actions (
            action_id, provider_id, provider_display_name, action_type, authority, committee_chair,
            methodology_version, previous_rating, new_rating, previous_outlook, new_outlook,
            creditwatch_direction, analytical_rationale, supporting_evidence_json,
            triggering_events_json, observation_window_start_ms, observation_window_end_ms,
            observed_turns, evidence_sufficiency, confidence_assessment, decided_at_ms,
            publication_id, record_sha256
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)"
            .to_string(),
        vec![
            serde_json::json!(a.action_id),
            serde_json::json!(a.provider_id),
            serde_json::json!(a.provider_display_name),
            serde_json::json!(enum_sql_str(&a.action_type)),
            serde_json::json!(enum_sql_str(&a.authority)),
            serde_json::json!(a.committee_chair),
            serde_json::json!(a.methodology_version),
            serde_json::json!(a.previous_rating.as_str()),
            serde_json::json!(a.new_rating.as_str()),
            serde_json::json!(enum_sql_str(&a.previous_outlook)),
            serde_json::json!(enum_sql_str(&a.new_outlook)),
            serde_json::json!(enum_sql_str(&a.creditwatch_direction)),
            serde_json::json!(a.analytical_rationale),
            serde_json::json!(serde_json::to_string(&a.supporting_evidence).unwrap_or_default()),
            serde_json::json!(serde_json::to_string(&a.triggering_events).unwrap_or_default()),
            serde_json::json!(a.observation_window_start_ms),
            serde_json::json!(a.observation_window_end_ms),
            serde_json::json!(a.observed_turns),
            serde_json::json!(enum_sql_str(&a.evidence_sufficiency)),
            serde_json::json!(a.confidence_assessment),
            serde_json::json!(a.decided_at_ms),
            serde_json::json!(a.publication_id),
            serde_json::json!(a.record_sha256),
        ],
    )
}

fn sql_save_creditwatch_case(c: &CreditWatchCase) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO creditwatch_surveillance_cases (
            case_id, provider_id, provider_display_name, rating_at_placement, direction, status,
            authority, placed_at_ms, resolved_at_ms, expected_resolution_window,
            trigger_events_json, analytical_basis, monitoring_criteria_json,
            placement_bulletin_id, resolution_bulletin_id, resolution_action_id, resolution_summary
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)"
            .to_string(),
        vec![
            serde_json::json!(c.case_id),
            serde_json::json!(c.provider_id),
            serde_json::json!(c.provider_display_name),
            serde_json::json!(c.rating_at_placement.as_str()),
            serde_json::json!(enum_sql_str(&c.direction)),
            serde_json::json!(enum_sql_str(&c.status)),
            serde_json::json!(enum_sql_str(&c.authority)),
            serde_json::json!(c.placed_at_ms),
            serde_json::json!(c.resolved_at_ms),
            serde_json::json!(c.expected_resolution_window),
            serde_json::json!(serde_json::to_string(&c.trigger_events).unwrap_or_default()),
            serde_json::json!(c.analytical_basis),
            serde_json::json!(serde_json::to_string(&c.monitoring_criteria).unwrap_or_default()),
            serde_json::json!(c.placement_bulletin_id),
            serde_json::json!(c.resolution_bulletin_id),
            serde_json::json!(c.resolution_action_id),
            serde_json::json!(c.resolution_summary),
        ],
    )
}

fn sql_save_creditwatch_publication(p: &CreditPublication) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO creditwatch_publications (
            publication_id, kind, provider_id, provider_display_name, title, subtitle, dateline,
            published_at_ms, methodology_version, authority, rating_at_publication,
            previous_rating, outlook_at_publication, creditwatch_at_publication,
            related_action_id, related_case_id, summary, paragraphs_json, key_metrics_json,
            disclosures_json, document_sha256
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)"
            .to_string(),
        vec![
            serde_json::json!(p.publication_id),
            serde_json::json!(enum_sql_str(&p.kind)),
            serde_json::json!(p.provider_id),
            serde_json::json!(p.provider_display_name),
            serde_json::json!(p.title),
            serde_json::json!(p.subtitle),
            serde_json::json!(p.dateline),
            serde_json::json!(p.published_at_ms),
            serde_json::json!(p.methodology_version),
            serde_json::json!(enum_sql_str(&p.authority)),
            serde_json::json!(p.rating_at_publication.map(|r| r.as_str())),
            serde_json::json!(p.previous_rating.map(|r| r.as_str())),
            serde_json::json!(p.outlook_at_publication.as_ref().map(enum_sql_str)),
            serde_json::json!(p.creditwatch_at_publication.as_ref().map(enum_sql_str)),
            serde_json::json!(p.related_action_id),
            serde_json::json!(p.related_case_id),
            serde_json::json!(p.summary),
            serde_json::json!(serde_json::to_string(&p.paragraphs).unwrap_or_default()),
            serde_json::json!(serde_json::to_string(&p.key_metrics).unwrap_or_default()),
            serde_json::json!(serde_json::to_string(&p.disclosures).unwrap_or_default()),
            serde_json::json!(p.document_sha256),
        ],
    )
}

fn sql_save_creditwatch_external_evidence(
    e: &ExternalEvidenceRecord,
) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO creditwatch_external_evidence (
            evidence_id, provider_id, pillar, category, severity, headline, detail,
            source_reference, submitted_by, observed_at_ms, recorded_at_ms, active,
            resolved_at_ms, resolution_note
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)"
            .to_string(),
        vec![
            serde_json::json!(e.evidence_id),
            serde_json::json!(e.provider_id),
            serde_json::json!(enum_sql_str(&e.pillar)),
            serde_json::json!(e.category),
            serde_json::json!(e.severity),
            serde_json::json!(e.headline),
            serde_json::json!(e.detail),
            serde_json::json!(e.source_reference),
            serde_json::json!(e.submitted_by),
            serde_json::json!(e.observed_at_ms),
            serde_json::json!(e.recorded_at_ms),
            serde_json::json!(i32::from(e.active)),
            serde_json::json!(e.resolved_at_ms),
            serde_json::json!(e.resolution_note),
        ],
    )
}

fn sql_resolve_creditwatch_external_evidence(
    evidence_id: &str,
    resolution_note: &str,
    resolved_at_ms: u64,
) -> (String, Vec<serde_json::Value>) {
    (
        "UPDATE creditwatch_external_evidence
         SET active = 0, resolved_at_ms = ?2, resolution_note = ?3
         WHERE evidence_id = ?1"
            .to_string(),
        vec![
            serde_json::json!(evidence_id),
            serde_json::json!(resolved_at_ms),
            serde_json::json!(resolution_note),
        ],
    )
}
