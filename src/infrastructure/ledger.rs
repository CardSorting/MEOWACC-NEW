// [LAYER: INFRASTRUCTURE]
//! Zenith D1-compatible ledger implementing the `GALXAI-NEW-main` D1 pattern strategy:
//! - Generational append-only WAL (`d1_wal_gen.json`, `d1_wal_g<N>.jsonl`, `d1_wal.seq`)
//! - Crash-safe torn-tail recovery & automatic compaction into compressed `GLXB` v2 `.jsonb` snapshots
//! - Transparent backward-compatible migration from legacy `ledger_snapshot.json`
//! - Monotonic `authoritative_seq` & optimistic `state_version` guards
//! - Bounded async Cloudflare D1 SQL mirroring with durable dead-letter journal
//!   (`d1_mirror_unresolved.jsonl`), checkpointing, and serialized idempotent replay reconciliation.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::domain::{
    BillingCheckoutSession, BillingInvoiceRecord, BillingWebhookEventRecord, CatalogEntry,
    ChessMatchRecord, ChessPlayerRating, ChessPool, ChessRatingHistoryEntry, CrashStage,
    CreditPublication, CreditRating, CreditWatchCase, CreditWatchCaseStatus, CreditWatchDirection,
    CuratedPublicationRecord, D1GlxbShardCatalogRecord, D1ParityReport, D1PersistenceStats,
    D1TableParityRow, DecisionAuthority, ErrorCodeSource, ErrorResolutionStatus, ErrorSeverity,
    EvidenceItem, EvidenceSufficiency, ExternalEvidenceRecord, IReleaseLedger, OrgAccount,
    OrgAuditEntry, OrgBillingRecord, PillarId, ProviderRatingState, PublicationKind,
    PublicationParagraph, RatingActionRecord, RatingActionType, RatingOutlook, RatingStatus,
    ReleaseAuditEvent, ReleaseBoxFuture, ReleaseManifestRecord, ScopedApiToken,
    SessionCrashEventRecord, SessionLifecycleStatus, StoredOrgAccount, StoredUserAccount,
    StudioError, TeamSeat, TelemetryShardDescriptor, UserAccount, UserDailyActivityRecord,
    UserErrorCodeRecord, UserSession, UserTelemetrySessionRecord,
};
use crate::infrastructure::cloudflare_d1::CloudflareD1Client;
use crate::infrastructure::ledger_auth_sql::{
    parse_audit_event_row, parse_billing_invoice_row, parse_catalog_row,
    parse_checkout_session_row, parse_manifest_row, parse_org_audit_row, parse_org_billing_row,
    parse_org_row, parse_scoped_token_row, parse_seat_row, parse_session_row, parse_user_row,
    parse_webhook_event_row, sql_claim_webhook_event, sql_record_audit_event, sql_record_org_audit,
    sql_release_webhook_claim, sql_revoke_scoped_token, sql_revoke_session,
    sql_save_billing_invoice, sql_save_checkout_session, sql_save_manifest, sql_save_org,
    sql_save_org_billing, sql_save_scoped_token, sql_save_seat, sql_save_session, sql_save_user,
    sql_update_webhook_outcome, sql_upsert_catalog_entry, sql_upsert_d1_mirror_checkpoint,
};
use crate::infrastructure::ledger_chess_sql::{
    parse_chess_match_row, parse_chess_player_rating_row, parse_chess_rating_history_row,
    sql_record_chess_rating_history, sql_save_chess_match, sql_save_chess_player_rating,
};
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
    #[serde(default)]
    user_telemetry_sessions: HashMap<String, UserTelemetrySessionRecord>,
    #[serde(default)]
    user_daily_activity: HashMap<String, UserDailyActivityRecord>,
    #[serde(default)]
    user_error_codes: HashMap<String, UserErrorCodeRecord>,
    #[serde(default)]
    session_crash_events: Vec<SessionCrashEventRecord>,
    #[serde(default)]
    chess_player_ratings: HashMap<String, ChessPlayerRating>,
    #[serde(default)]
    chess_matches: HashMap<String, ChessMatchRecord>,
    #[serde(default)]
    chess_rating_history: Vec<ChessRatingHistoryEntry>,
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
    UpsertUserTelemetrySession {
        session: Box<UserTelemetrySessionRecord>,
    },
    UpsertUserDailyActivity {
        day: UserDailyActivityRecord,
    },
    UpsertUserErrorCode {
        record: UserErrorCodeRecord,
    },
    UpdateUserErrorCodeStatus {
        account_id: String,
        org_id: String,
        code: String,
        status: ErrorResolutionStatus,
        resolution_note: Option<String>,
        resolved_at_ms: Option<u64>,
    },
    RecordSessionCrashEvent {
        crash: SessionCrashEventRecord,
    },
    SaveChessPlayerRating {
        rating: ChessPlayerRating,
    },
    SaveChessMatch {
        record: Box<ChessMatchRecord>,
    },
    RecordChessRatingHistory {
        entry: ChessRatingHistoryEntry,
    },
}

fn chess_rating_key(account_id: &str, pool: ChessPool) -> String {
    format!("{account_id}::{}", pool.as_str())
}

fn user_session_key(account_id: &str, session_id: &str) -> String {
    format!("{account_id}::{session_id}")
}

fn user_daily_key(account_id: &str, org_id: &str, day_utc: &str) -> String {
    format!("{account_id}::{org_id}::{day_utc}")
}

fn user_error_key(account_id: &str, org_id: &str, code: &str) -> String {
    format!("{account_id}::{org_id}::{}", code.to_ascii_uppercase())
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
        LedgerWalEntry::UpsertUserTelemetrySession { session } => {
            let key = user_session_key(&session.account_id, &session.session_id);
            snap.user_telemetry_sessions.insert(key, *session);
        }
        LedgerWalEntry::UpsertUserDailyActivity { day } => {
            let key = user_daily_key(&day.account_id, &day.org_id, &day.day_utc);
            snap.user_daily_activity.insert(key, day);
        }
        LedgerWalEntry::UpsertUserErrorCode { record } => {
            let key = user_error_key(&record.account_id, &record.org_id, &record.code);
            snap.user_error_codes.insert(key, record);
        }
        LedgerWalEntry::UpdateUserErrorCodeStatus {
            account_id,
            org_id,
            code,
            status,
            resolution_note,
            resolved_at_ms,
        } => {
            let key = user_error_key(&account_id, &org_id, &code);
            if let Some(rec) = snap.user_error_codes.get_mut(&key) {
                rec.resolution_status = status;
                rec.resolution_note = resolution_note;
                rec.resolved_at_ms = resolved_at_ms;
            }
        }
        LedgerWalEntry::RecordSessionCrashEvent { crash } => {
            snap.session_crash_events
                .retain(|c| c.crash_event_id != crash.crash_event_id);
            snap.session_crash_events.push(crash);
            snap.session_crash_events
                .sort_by(|a, b| b.occurred_at_ms.cmp(&a.occurred_at_ms));
            if snap.session_crash_events.len() > 5000 {
                snap.session_crash_events.truncate(5000);
            }
        }
        LedgerWalEntry::SaveChessPlayerRating { rating } => {
            let key = chess_rating_key(&rating.account_id, rating.pool);
            snap.chess_player_ratings.insert(key, rating);
        }
        LedgerWalEntry::SaveChessMatch { record } => {
            snap.chess_matches.insert(record.match_id.clone(), *record);
        }
        LedgerWalEntry::RecordChessRatingHistory { entry } => {
            snap.chess_rating_history
                .retain(|h| h.history_id != entry.history_id);
            snap.chess_rating_history.push(entry);
            snap.chess_rating_history
                .sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
            if snap.chess_rating_history.len() > 20_000 {
                snap.chess_rating_history.truncate(20_000);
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
            user_sessions_res,
            user_daily_res,
            user_errors_res,
            crash_events_res,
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
            d1.query(
                "SELECT account_id, org_id, session_id, harness, primary_provider, primary_model, os_family, arch, started_at_ms, last_event_at_ms, ended_at_ms, active_duration_ms, wall_duration_ms, llm_wait_ms, tool_exec_ms, approval_wait_ms, turn_count, completed_turns, failed_turns, verified_shipped_turns, prompt_tokens, cached_prompt_tokens, completion_tokens, reasoning_tokens, metered_prompt_tokens, metered_cached_prompt_tokens, metered_tokens, non_metered_tokens, estimated_usd, lines_added, lines_removed, files_changed, status, crashed, crash_stage, crash_component, crash_signal, crash_error_code, crash_at_ms, crash_fatal, recovered_via, error_codes_json, recorded_days_utc_json, crashed_days_utc_json FROM user_telemetry_sessions ORDER BY last_event_at_ms DESC LIMIT 5000",
                vec![],
            ),
            d1.query(
                "SELECT account_id, org_id, day_utc, sessions_count, crashed_sessions_count, turns_count, verified_ships_count, active_time_ms, total_tokens, prompt_tokens, cached_prompt_tokens, completion_tokens, reasoning_tokens, estimated_usd, error_events_count, lines_changed, top_model, top_harness, seen_session_ids_json, crashed_session_ids_json FROM user_daily_activity ORDER BY day_utc DESC LIMIT 10000",
                vec![],
            ),
            d1.query(
                "SELECT account_id, org_id, code, source, severity, stage, http_status, exit_code, retryable, occurrences, affected_sessions, crashed_sessions, first_seen_ms, last_seen_ms, last_session_id, last_provider, last_model, last_harness, resolution_status, resolution_note, resolved_at_ms, affected_session_ids_json FROM user_error_code_diagnostics ORDER BY last_seen_ms DESC LIMIT 5000",
                vec![],
            ),
            d1.query(
                "SELECT crash_event_id, account_id, org_id, session_id, occurred_at_ms, stage, component, signal, error_code, fatal, recovered_via, provider, model, harness FROM session_crash_events ORDER BY occurred_at_ms DESC LIMIT 5000",
                vec![],
            ),
        );
        let (chess_ratings_res, chess_matches_res, chess_history_res) = tokio::join!(
            d1.query(
                "SELECT account_id, pool, display_name, rating, rd, volatility, games, wins, draws, losses, streak, best_streak, peak_rating, color_balance, last_opponent_id, last_match_at_ms, updated_at_ms FROM chess_player_ratings",
                vec![],
            ),
            d1.query(
                "SELECT payload_json FROM chess_matches ORDER BY created_at_ms DESC LIMIT 2000",
                vec![],
            ),
            d1.query(
                "SELECT history_id, account_id, pool, match_id, opponent_account_id, opponent_name, opponent_rating, rating_before, rating_after, delta, outcome, termination, created_at_ms FROM chess_rating_history ORDER BY created_at_ms DESC LIMIT 10000",
                vec![],
            ),
        );
        let (
            orgs_res,
            seats_res,
            org_audit_res,
            users_res,
            sessions_res,
            scoped_tokens_res,
            org_billing_res,
            checkout_sessions_res,
            billing_invoices_res,
            webhook_events_res,
        ) = tokio::join!(
            d1.query(
                "SELECT org_id, name, tier, cost_center_code, accounting_category, monthly_budget_usd, seat_limit, finops_enabled, desk_key_sha256, created_at FROM org_accounts",
                vec![],
            ),
            d1.query(
                "SELECT seat_id, org_id, display_handle, role, department, status, monthly_budget_cap_usd, install_hash, created_at, last_active_ms FROM org_team_seats",
                vec![],
            ),
            d1.query(
                "SELECT id, org_id, action, actor, detail, created_at FROM org_audit_log ORDER BY created_at DESC LIMIT 5000",
                vec![],
            ),
            d1.query(
                "SELECT account_id, email, display_name, password_hash, role, active_org_id, org_ids_json, settings_json, legal_consent_json, created_at, last_login_at FROM user_accounts",
                vec![],
            ),
            d1.query(
                "SELECT session_id, token_hash, account_id, active_org_id, role, device_label, created_at, expires_at, revoked_at FROM user_sessions",
                vec![],
            ),
            d1.query(
                "SELECT token_id, token_hash, account_id, org_id, label, role, scopes_json, bound_seat_id, bound_install_hash, created_at, expires_at, revoked_at FROM scoped_api_tokens",
                vec![],
            ),
            d1.query(
                "SELECT org_id, stripe_customer_id, stripe_subscription_id, stripe_price_id, plan_tier, billing_interval, subscription_status, current_period_end, cancel_at_period_end, promo_code, onboarding_completed, archetype, last_event_created, updated_at FROM org_billing",
                vec![],
            ),
            d1.query(
                "SELECT session_id, org_id, target_tier, billing_interval, promo_code, base_amount_cents, discount_cents, final_amount_cents, currency, mode, status, checkout_url, success_url, cancel_url, created_at, completed_at FROM billing_checkout_sessions ORDER BY created_at DESC LIMIT 5000",
                vec![],
            ),
            d1.query(
                "SELECT invoice_id, org_id, stripe_subscription_id, plan_tier, billing_interval, status, amount_due_cents, amount_paid_cents, currency, description, hosted_invoice_url, period_start, period_end, created_at FROM billing_invoices ORDER BY created_at DESC LIMIT 5000",
                vec![],
            ),
            d1.query(
                "SELECT event_id, event_type, livemode, org_id, outcome, detail, processed_at FROM billing_webhook_events ORDER BY processed_at DESC LIMIT 5000",
                vec![],
            ),
        );

        let (catalog_res, manifests_res, audit_events_res) = tokio::join!(
            d1.query(
                "SELECT slug, catalog, name, line, status, platform, href, field, ink, icon FROM catalog_releases",
                vec![],
            ),
            d1.query(
                "SELECT slug, tag, version, build, payload_json, source, fetched_at FROM release_manifests",
                vec![],
            ),
            d1.query(
                "SELECT id, slug, event_type, detail, request_id, created_at FROM release_audit_log ORDER BY created_at DESC LIMIT 2000",
                vec![],
            ),
        );

        let (hydrated, backfill_stmts, hydration_errors) = {
            let mut hydrated = 0usize;
            let mut hydration_errors: Vec<String> = Vec::new();
            let mut record_err = |table: &str, err: StudioError| {
                let msg = format!("{table}: {err}");
                eprintln!("[meowacc:d1-hydrate] query failed for {msg}");
                hydration_errors.push(msg);
            };
            let mut guard = self.state.write();

            let mut remote_catalog_slugs = HashSet::new();
            let catalog_ok = catalog_res.is_ok();
            match catalog_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(entry) = parse_catalog_row(&row) {
                            remote_catalog_slugs.insert(entry.slug.clone());
                            guard.catalog.insert(entry.slug.clone(), entry);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("catalog_releases", err),
            }

            let mut remote_manifest_slugs = HashSet::new();
            let manifests_ok = manifests_res.is_ok();
            match manifests_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_manifest_row(&row) {
                            remote_manifest_slugs.insert(rec.slug.clone());
                            guard.manifests.insert(rec.slug.clone(), rec);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("release_manifests", err),
            }

            let mut remote_release_audit_ids = HashSet::new();
            let release_audit_ok = audit_events_res.is_ok();
            match audit_events_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(ev) = parse_audit_event_row(&row) {
                            remote_release_audit_ids.insert(ev.id.clone());
                            guard.audit_events.retain(|e| e.id != ev.id);
                            guard.audit_events.push(ev);
                            hydrated += 1;
                        }
                    }
                    guard
                        .audit_events
                        .sort_by(|a, b| a.created_at.cmp(&b.created_at));
                    if guard.audit_events.len() > 2000 {
                        let drain = guard.audit_events.len() - 2000;
                        guard.audit_events.drain(0..drain);
                    }
                }
                Err(err) => record_err("release_audit_log", err),
            }

            match shards_res {
                Ok(rows) => {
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
                                    .unwrap_or(3)
                                    as u16,
                                encoding: row.get("encoding").and_then(|v| v.as_u64()).unwrap_or(1)
                                    as u8,
                                key_interned: row
                                    .get("key_interned")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(1)
                                    != 0,
                                record_count: row
                                    .get("record_count")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0)
                                    as usize,
                                byte_size: row
                                    .get("byte_size")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0)
                                    as usize,
                                raw_byte_size: row
                                    .get("raw_byte_size")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0)
                                    as usize,
                                min_timestamp_ms: row
                                    .get("min_timestamp_ms")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                max_timestamp_ms: row
                                    .get("max_timestamp_ms")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                crc32: row.get("crc32").and_then(|v| v.as_u64()).unwrap_or(0)
                                    as u32,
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
                Err(err) => record_err("telemetry_shards", err),
            }

            match pubs_res {
                Ok(rows) => {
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
                                    .unwrap_or(0)
                                    as usize,
                                sealed_shards: row
                                    .get("sealed_shards")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0)
                                    as usize,
                                newly_sealed_shards: row
                                    .get("newly_sealed_shards")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0)
                                    as usize,
                                shards_compacted: row
                                    .get("shards_compacted")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0)
                                    as usize,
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
                Err(err) => record_err("ranking_publication_snapshots", err),
            }

            match glxb_res {
                Ok(rows) => {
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
                                    .unwrap_or(0)
                                    as usize,
                                byte_size: row
                                    .get("byte_size")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0)
                                    as usize,
                                raw_byte_size: row
                                    .get("raw_byte_size")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0)
                                    as usize,
                                compressed: row
                                    .get("compressed")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(1)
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
                Err(err) => record_err("ranking_glxb_shards", err),
            }

            // Hydrate CreditWatch ratings agency tables on cold Container restart.
            match cw_states_res {
                Ok(rows) => {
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
                                status: parse_sql_enum(&row, "status")
                                    .unwrap_or(RatingStatus::NotRated),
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
                Err(err) => record_err("creditwatch_provider_ratings", err),
            }

            match cw_actions_res {
                Ok(rows) => {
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
                                creditwatch_direction: parse_sql_enum(
                                    &row,
                                    "creditwatch_direction",
                                )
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
                Err(err) => record_err("creditwatch_rating_actions", err),
            }

            match cw_cases_res {
                Ok(rows) => {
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
                                trigger_events: parse_sql_json::<Vec<String>>(
                                    &row,
                                    "trigger_events_json",
                                )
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
                Err(err) => record_err("creditwatch_surveillance_cases", err),
            }

            match cw_pubs_res {
                Ok(rows) => {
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
                                outlook_at_publication: parse_sql_enum(
                                    &row,
                                    "outlook_at_publication",
                                ),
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
                                key_metrics: parse_sql_json::<Vec<EvidenceItem>>(
                                    &row,
                                    "key_metrics_json",
                                )
                                .unwrap_or_default(),
                                disclosures: parse_sql_json::<Vec<String>>(
                                    &row,
                                    "disclosures_json",
                                )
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
                Err(err) => record_err("creditwatch_publications", err),
            }

            match cw_ext_res {
                Ok(rows) => {
                    for row in rows {
                        if let (
                            Some(evidence_id),
                            Some(provider_id),
                            Some(pillar),
                            Some(headline),
                        ) = (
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
                                active: row.get("active").and_then(|v| v.as_u64()).unwrap_or(1)
                                    != 0,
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
                Err(err) => record_err("creditwatch_external_evidence", err),
            }

            // Hydrate Personal Session Telemetry, Daily Contribution Squares, Error-Code Triage,
            // and Crash Events on cold Container boot.
            match user_sessions_res {
                Ok(rows) => {
                    for row in rows {
                        if let (Some(account_id), Some(org_id), Some(session_id)) = (
                            row.get("account_id").and_then(|v| v.as_str()),
                            row.get("org_id").and_then(|v| v.as_str()),
                            row.get("session_id").and_then(|v| v.as_str()),
                        ) {
                            let rec = UserTelemetrySessionRecord {
                                account_id: account_id.to_string(),
                                org_id: org_id.to_string(),
                                session_id: session_id.to_string(),
                                harness: row
                                    .get("harness")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("meowacc")
                                    .to_string(),
                                primary_provider: row
                                    .get("primary_provider")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("unknown")
                                    .to_string(),
                                primary_model: row
                                    .get("primary_model")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("unknown")
                                    .to_string(),
                                os_family: row
                                    .get("os_family")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                arch: row
                                    .get("arch")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                started_at_ms: row
                                    .get("started_at_ms")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                last_event_at_ms: row
                                    .get("last_event_at_ms")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                ended_at_ms: row.get("ended_at_ms").and_then(|v| v.as_u64()),
                                active_duration_ms: row
                                    .get("active_duration_ms")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                wall_duration_ms: row
                                    .get("wall_duration_ms")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                llm_wait_ms: row
                                    .get("llm_wait_ms")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                tool_exec_ms: row
                                    .get("tool_exec_ms")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                approval_wait_ms: row
                                    .get("approval_wait_ms")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                turn_count: row
                                    .get("turn_count")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                completed_turns: row
                                    .get("completed_turns")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                failed_turns: row
                                    .get("failed_turns")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                verified_shipped_turns: row
                                    .get("verified_shipped_turns")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                prompt_tokens: row
                                    .get("prompt_tokens")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                cached_prompt_tokens: row
                                    .get("cached_prompt_tokens")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                completion_tokens: row
                                    .get("completion_tokens")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                reasoning_tokens: row
                                    .get("reasoning_tokens")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                metered_prompt_tokens: row
                                    .get("metered_prompt_tokens")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                metered_cached_prompt_tokens: row
                                    .get("metered_cached_prompt_tokens")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                metered_tokens: row
                                    .get("metered_tokens")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                non_metered_tokens: row
                                    .get("non_metered_tokens")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                estimated_usd: row
                                    .get("estimated_usd")
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0),
                                lines_added: row
                                    .get("lines_added")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                lines_removed: row
                                    .get("lines_removed")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                files_changed: row
                                    .get("files_changed")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                status: parse_sql_enum::<SessionLifecycleStatus>(&row, "status")
                                    .unwrap_or(SessionLifecycleStatus::Active),
                                crashed: row.get("crashed").and_then(|v| v.as_u64()).unwrap_or(0)
                                    != 0,
                                crash_stage: parse_sql_enum::<CrashStage>(&row, "crash_stage"),
                                crash_component: row
                                    .get("crash_component")
                                    .and_then(|v| v.as_str())
                                    .map(ToString::to_string),
                                crash_signal: row
                                    .get("crash_signal")
                                    .and_then(|v| v.as_str())
                                    .map(ToString::to_string),
                                crash_error_code: row
                                    .get("crash_error_code")
                                    .and_then(|v| v.as_str())
                                    .map(ToString::to_string),
                                crash_at_ms: row.get("crash_at_ms").and_then(|v| v.as_u64()),
                                crash_fatal: row
                                    .get("crash_fatal")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0)
                                    != 0,
                                recovered_via: row
                                    .get("recovered_via")
                                    .and_then(|v| v.as_str())
                                    .map(ToString::to_string),
                                error_codes: parse_sql_json::<Vec<String>>(
                                    &row,
                                    "error_codes_json",
                                )
                                .unwrap_or_default(),
                                recorded_days_utc: parse_sql_json::<Vec<String>>(
                                    &row,
                                    "recorded_days_utc_json",
                                )
                                .unwrap_or_default(),
                                crashed_days_utc: parse_sql_json::<Vec<String>>(
                                    &row,
                                    "crashed_days_utc_json",
                                )
                                .unwrap_or_default(),
                            };
                            let key = user_session_key(&rec.account_id, &rec.session_id);
                            guard.user_telemetry_sessions.insert(key, rec);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("user_telemetry_sessions", err),
            }

            match user_daily_res {
                Ok(rows) => {
                    for row in rows {
                        if let (Some(account_id), Some(org_id), Some(day_utc)) = (
                            row.get("account_id").and_then(|v| v.as_str()),
                            row.get("org_id").and_then(|v| v.as_str()),
                            row.get("day_utc").and_then(|v| v.as_str()),
                        ) {
                            let rec = UserDailyActivityRecord {
                                account_id: account_id.to_string(),
                                org_id: org_id.to_string(),
                                day_utc: day_utc.to_string(),
                                sessions_count: row
                                    .get("sessions_count")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                crashed_sessions_count: row
                                    .get("crashed_sessions_count")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                turns_count: row
                                    .get("turns_count")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                verified_ships_count: row
                                    .get("verified_ships_count")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                active_time_ms: row
                                    .get("active_time_ms")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                total_tokens: row
                                    .get("total_tokens")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                prompt_tokens: row
                                    .get("prompt_tokens")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                cached_prompt_tokens: row
                                    .get("cached_prompt_tokens")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                completion_tokens: row
                                    .get("completion_tokens")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                reasoning_tokens: row
                                    .get("reasoning_tokens")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                estimated_usd: row
                                    .get("estimated_usd")
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0),
                                error_events_count: row
                                    .get("error_events_count")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                lines_changed: row
                                    .get("lines_changed")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                top_model: row
                                    .get("top_model")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                top_harness: row
                                    .get("top_harness")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                seen_session_ids: parse_sql_json::<Vec<String>>(
                                    &row,
                                    "seen_session_ids_json",
                                )
                                .unwrap_or_default(),
                                crashed_session_ids: parse_sql_json::<Vec<String>>(
                                    &row,
                                    "crashed_session_ids_json",
                                )
                                .unwrap_or_default(),
                            };
                            let key = user_daily_key(&rec.account_id, &rec.org_id, &rec.day_utc);
                            guard.user_daily_activity.insert(key, rec);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("user_daily_activity", err),
            }

            match user_errors_res {
                Ok(rows) => {
                    for row in rows {
                        if let (Some(account_id), Some(org_id), Some(code)) = (
                            row.get("account_id").and_then(|v| v.as_str()),
                            row.get("org_id").and_then(|v| v.as_str()),
                            row.get("code").and_then(|v| v.as_str()),
                        ) {
                            let rec = UserErrorCodeRecord {
                                account_id: account_id.to_string(),
                                org_id: org_id.to_string(),
                                code: code.to_string(),
                                source: parse_sql_enum::<ErrorCodeSource>(&row, "source")
                                    .unwrap_or(ErrorCodeSource::Unknown),
                                severity: parse_sql_enum::<ErrorSeverity>(&row, "severity")
                                    .unwrap_or(ErrorSeverity::Medium),
                                stage: parse_sql_enum::<CrashStage>(&row, "stage")
                                    .unwrap_or(CrashStage::Unknown),
                                http_status: row
                                    .get("http_status")
                                    .and_then(|v| v.as_u64())
                                    .and_then(|n| u16::try_from(n).ok()),
                                exit_code: row
                                    .get("exit_code")
                                    .and_then(|v| v.as_i64())
                                    .and_then(|n| i32::try_from(n).ok()),
                                retryable: row
                                    .get("retryable")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0)
                                    != 0,
                                occurrences: row
                                    .get("occurrences")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                affected_sessions: row
                                    .get("affected_sessions")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                crashed_sessions: row
                                    .get("crashed_sessions")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                first_seen_ms: row
                                    .get("first_seen_ms")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                last_seen_ms: row
                                    .get("last_seen_ms")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                last_session_id: row
                                    .get("last_session_id")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                last_provider: row
                                    .get("last_provider")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                last_model: row
                                    .get("last_model")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                last_harness: row
                                    .get("last_harness")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                resolution_status: parse_sql_enum::<ErrorResolutionStatus>(
                                    &row,
                                    "resolution_status",
                                )
                                .unwrap_or(ErrorResolutionStatus::NeedsAttention),
                                resolution_note: row
                                    .get("resolution_note")
                                    .and_then(|v| v.as_str())
                                    .map(ToString::to_string),
                                resolved_at_ms: row.get("resolved_at_ms").and_then(|v| v.as_u64()),
                                affected_session_ids: parse_sql_json::<Vec<String>>(
                                    &row,
                                    "affected_session_ids_json",
                                )
                                .unwrap_or_default(),
                            };
                            let key = user_error_key(&rec.account_id, &rec.org_id, &rec.code);
                            guard.user_error_codes.insert(key, rec);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("user_error_code_diagnostics", err),
            }

            match crash_events_res {
                Ok(rows) => {
                    for row in rows {
                        if let (
                            Some(crash_event_id),
                            Some(account_id),
                            Some(org_id),
                            Some(session_id),
                        ) = (
                            row.get("crash_event_id").and_then(|v| v.as_str()),
                            row.get("account_id").and_then(|v| v.as_str()),
                            row.get("org_id").and_then(|v| v.as_str()),
                            row.get("session_id").and_then(|v| v.as_str()),
                        ) {
                            let rec = SessionCrashEventRecord {
                                crash_event_id: crash_event_id.to_string(),
                                account_id: account_id.to_string(),
                                org_id: org_id.to_string(),
                                session_id: session_id.to_string(),
                                occurred_at_ms: row
                                    .get("occurred_at_ms")
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0),
                                stage: parse_sql_enum::<CrashStage>(&row, "stage")
                                    .unwrap_or(CrashStage::Unknown),
                                component: row
                                    .get("component")
                                    .and_then(|v| v.as_str())
                                    .map(ToString::to_string),
                                signal: row
                                    .get("signal")
                                    .and_then(|v| v.as_str())
                                    .map(ToString::to_string),
                                error_code: row
                                    .get("error_code")
                                    .and_then(|v| v.as_str())
                                    .map(ToString::to_string),
                                fatal: row.get("fatal").and_then(|v| v.as_u64()).unwrap_or(0) != 0,
                                recovered_via: row
                                    .get("recovered_via")
                                    .and_then(|v| v.as_str())
                                    .map(ToString::to_string),
                                provider: row
                                    .get("provider")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                model: row
                                    .get("model")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                harness: row
                                    .get("harness")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                            };
                            guard
                                .session_crash_events
                                .retain(|c| c.crash_event_id != rec.crash_event_id);
                            guard.session_crash_events.push(rec);
                            hydrated += 1;
                        }
                    }
                    guard
                        .session_crash_events
                        .sort_by(|a, b| b.occurred_at_ms.cmp(&a.occurred_at_ms));
                    guard.session_crash_events.truncate(5000);
                }
                Err(err) => record_err("session_crash_events", err),
            }

            match chess_ratings_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_chess_player_rating_row(&row) {
                            let key = chess_rating_key(&rec.account_id, rec.pool);
                            guard.chess_player_ratings.insert(key, rec);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("chess_player_ratings", err),
            }
            match chess_matches_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_chess_match_row(&row) {
                            guard.chess_matches.insert(rec.match_id.clone(), rec);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("chess_matches", err),
            }
            match chess_history_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_chess_rating_history_row(&row) {
                            guard
                                .chess_rating_history
                                .retain(|h| h.history_id != rec.history_id);
                            guard.chess_rating_history.push(rec);
                            hydrated += 1;
                        }
                    }
                    guard
                        .chess_rating_history
                        .sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
                    guard.chess_rating_history.truncate(20_000);
                }
                Err(err) => record_err("chess_rating_history", err),
            }

            // Hydrate auth, organization, seat, session, API token, and billing tables from D1,
            // and collect any local-only records created before D1 mirroring was enabled so we can
            // backfill them idempotently in strict foreign-key order.
            let mut remote_org_ids = HashSet::new();
            let orgs_ok = orgs_res.is_ok();
            match orgs_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_org_row(&row) {
                            remote_org_ids.insert(rec.org_id.clone());
                            guard.orgs.insert(rec.org_id.clone(), rec);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("org_accounts", err),
            }
            let mut remote_seat_ids = HashSet::new();
            let seats_ok = seats_res.is_ok();
            match seats_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_seat_row(&row) {
                            remote_seat_ids.insert(rec.seat_id.clone());
                            guard.seats.insert(rec.seat_id.clone(), rec);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("org_team_seats", err),
            }
            let mut remote_audit_ids = HashSet::new();
            let org_audit_ok = org_audit_res.is_ok();
            match org_audit_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_org_audit_row(&row) {
                            remote_audit_ids.insert(rec.id.clone());
                            guard.org_audit_log.retain(|existing| existing.id != rec.id);
                            guard.org_audit_log.push(rec);
                            hydrated += 1;
                        }
                    }
                    guard
                        .org_audit_log
                        .sort_by(|a, b| a.created_at.cmp(&b.created_at));
                    if guard.org_audit_log.len() > 5000 {
                        let drain = guard.org_audit_log.len() - 5000;
                        guard.org_audit_log.drain(0..drain);
                    }
                }
                Err(err) => record_err("org_audit_log", err),
            }
            let mut remote_user_ids = HashSet::new();
            let users_ok = users_res.is_ok();
            match users_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_user_row(&row) {
                            remote_user_ids.insert(rec.account_id.clone());
                            guard.users.insert(rec.account_id.clone(), rec);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("user_accounts", err),
            }
            let mut remote_session_ids = HashSet::new();
            let sessions_ok = sessions_res.is_ok();
            match sessions_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_session_row(&row) {
                            remote_session_ids.insert(rec.session_id.clone());
                            guard.sessions.insert(rec.session_id.clone(), rec);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("user_sessions", err),
            }
            let mut remote_token_ids = HashSet::new();
            let tokens_ok = scoped_tokens_res.is_ok();
            match scoped_tokens_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_scoped_token_row(&row) {
                            remote_token_ids.insert(rec.token_id.clone());
                            guard.scoped_tokens.insert(rec.token_id.clone(), rec);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("scoped_api_tokens", err),
            }
            let mut remote_billing_org_ids = HashSet::new();
            let billing_ok = org_billing_res.is_ok();
            match org_billing_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_org_billing_row(&row) {
                            remote_billing_org_ids.insert(rec.org_id.clone());
                            guard.org_billing.insert(rec.org_id.clone(), rec);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("org_billing", err),
            }
            let mut remote_checkout_ids = HashSet::new();
            let checkouts_ok = checkout_sessions_res.is_ok();
            match checkout_sessions_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_checkout_session_row(&row) {
                            remote_checkout_ids.insert(rec.session_id.clone());
                            guard.checkout_sessions.insert(rec.session_id.clone(), rec);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("billing_checkout_sessions", err),
            }
            let mut remote_invoice_ids = HashSet::new();
            let invoices_ok = billing_invoices_res.is_ok();
            match billing_invoices_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_billing_invoice_row(&row) {
                            remote_invoice_ids.insert(rec.invoice_id.clone());
                            let list = guard
                                .billing_invoices
                                .entry(rec.org_id.clone())
                                .or_default();
                            list.retain(|existing| existing.invoice_id != rec.invoice_id);
                            list.push(rec);
                            hydrated += 1;
                        }
                    }
                    for list in guard.billing_invoices.values_mut() {
                        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
                        list.truncate(100);
                    }
                }
                Err(err) => record_err("billing_invoices", err),
            }
            let mut remote_webhook_ids = HashSet::new();
            let webhooks_ok = webhook_events_res.is_ok();
            match webhook_events_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_webhook_event_row(&row) {
                            remote_webhook_ids.insert(rec.event_id.clone());
                            guard.webhook_events.insert(rec.event_id.clone(), rec);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("billing_webhook_events", err),
            }

            // Build ordered backfill list for any local records missing from remote D1.
            let mut backfill_stmts: Vec<(String, Vec<serde_json::Value>)> = Vec::new();
            if catalog_ok {
                for entry in guard.catalog.values() {
                    if !remote_catalog_slugs.contains(&entry.slug) {
                        backfill_stmts.push(sql_upsert_catalog_entry(entry));
                    }
                }
            }
            if manifests_ok {
                for rec in guard.manifests.values() {
                    if !remote_manifest_slugs.contains(&rec.slug) {
                        backfill_stmts.push(sql_save_manifest(rec));
                    }
                }
            }
            if release_audit_ok {
                for ev in &guard.audit_events {
                    if !remote_release_audit_ids.contains(&ev.id) {
                        backfill_stmts.push(sql_record_audit_event(ev));
                    }
                }
            }
            if orgs_ok {
                for org in guard.orgs.values() {
                    if !remote_org_ids.contains(&org.org_id) {
                        backfill_stmts.push(sql_save_org(org));
                    }
                }
            }
            if seats_ok {
                for seat in guard.seats.values() {
                    if !remote_seat_ids.contains(&seat.seat_id) {
                        backfill_stmts.push(sql_save_seat(seat));
                    }
                }
            }
            if org_audit_ok {
                for entry in &guard.org_audit_log {
                    if !remote_audit_ids.contains(&entry.id) {
                        backfill_stmts.push(sql_record_org_audit(entry));
                    }
                }
            }
            if users_ok {
                for user in guard.users.values() {
                    if !remote_user_ids.contains(&user.account_id) {
                        backfill_stmts.push(sql_save_user(user));
                    }
                }
            }
            if billing_ok {
                for rec in guard.org_billing.values() {
                    if !remote_billing_org_ids.contains(&rec.org_id) {
                        backfill_stmts.push(sql_save_org_billing(rec));
                    }
                }
            }
            if checkouts_ok {
                for sess in guard.checkout_sessions.values() {
                    if !remote_checkout_ids.contains(&sess.session_id) {
                        backfill_stmts.push(sql_save_checkout_session(sess));
                    }
                }
            }
            if invoices_ok {
                for list in guard.billing_invoices.values() {
                    for inv in list {
                        if !remote_invoice_ids.contains(&inv.invoice_id) {
                            backfill_stmts.push(sql_save_billing_invoice(inv));
                        }
                    }
                }
            }
            if webhooks_ok {
                for ev in guard.webhook_events.values() {
                    if !remote_webhook_ids.contains(&ev.event_id) {
                        backfill_stmts.push(sql_claim_webhook_event(ev));
                    }
                }
            }
            if sessions_ok {
                for sess in guard.sessions.values() {
                    if !remote_session_ids.contains(&sess.session_id) {
                        backfill_stmts.push(sql_save_session(sess));
                    }
                }
            }
            if tokens_ok {
                for tok in guard.scoped_tokens.values() {
                    if !remote_token_ids.contains(&tok.token_id) {
                        backfill_stmts.push(sql_save_scoped_token(tok));
                    }
                }
            }

            (hydrated, backfill_stmts, hydration_errors)
        };

        self.metrics
            .last_hydration_at_ms
            .store(now_ms_utc(), Ordering::Relaxed);
        self.metrics
            .last_hydration_rows
            .store(hydrated as u64, Ordering::Relaxed);
        self.mirror_state.set_hydration_errors(hydration_errors);

        let mut backfill_errors: Vec<String> = Vec::new();
        for (sql, params) in backfill_stmts {
            if let Err(err) = d1.query(&sql, params.clone()).await {
                let msg = format!("{err}");
                eprintln!("[meowacc:d1-backfill] startup backfill failed: {msg}");
                backfill_errors.push(msg.clone());
                let seq = self
                    .metrics
                    .authoritative_seq
                    .fetch_add(1, Ordering::AcqRel)
                    + 1;
                self.mirror_state.push_unresolved(UnresolvedMirrorBatch {
                    seq,
                    reason: format!("startup_backfill: {msg}"),
                    stmts: vec![(sql, params)],
                });
            }
        }
        self.mirror_state.set_backfill_errors(backfill_errors);

        Ok(hydrated)
    }

    async fn backfill_local_state_to_d1_inner(&self) -> Result<usize, StudioError> {
        let Some(ref d1) = self.cf_d1 else {
            return Ok(0);
        };
        let state_ver = self.metrics.state_version.load(Ordering::Acquire);
        let auth_seq = self.metrics.authoritative_seq.load(Ordering::Acquire);
        let mir_seq = self.metrics.mirrored_seq.load(Ordering::Acquire);
        let stmts: Vec<(String, Vec<serde_json::Value>)> = {
            let guard = self.state.read();
            let mut out = Vec::new();
            // 1. Control-plane catalog, manifests, release audit log
            for entry in guard.catalog.values() {
                out.push(sql_upsert_catalog_entry(entry));
            }
            for rec in guard.manifests.values() {
                out.push(sql_save_manifest(rec));
            }
            for ev in &guard.audit_events {
                out.push(sql_record_audit_event(ev));
            }
            // 2. Telemetry shards, curated publications, GLXB shard catalog
            for desc in guard.telemetry_shards.values() {
                out.push(sql_save_telemetry_shard(desc));
            }
            for pub_rec in &guard.curated_publications {
                out.extend(sql_save_curated_publication(pub_rec, state_ver));
            }
            if !guard.glxb_shard_catalog.is_empty() {
                let glxb_records: Vec<D1GlxbShardCatalogRecord> =
                    guard.glxb_shard_catalog.values().cloned().collect();
                out.extend(sql_save_glxb_shard_catalog(&glxb_records, state_ver));
            }
            // 3. Auth, organizations, seats, sessions, scoped tokens, billing (strict FK order)
            for org in guard.orgs.values() {
                out.push(sql_save_org(org));
            }
            for seat in guard.seats.values() {
                out.push(sql_save_seat(seat));
            }
            for entry in &guard.org_audit_log {
                out.push(sql_record_org_audit(entry));
            }
            for user in guard.users.values() {
                out.push(sql_save_user(user));
            }
            for rec in guard.org_billing.values() {
                out.push(sql_save_org_billing(rec));
            }
            for sess in guard.checkout_sessions.values() {
                out.push(sql_save_checkout_session(sess));
            }
            for list in guard.billing_invoices.values() {
                for inv in list {
                    out.push(sql_save_billing_invoice(inv));
                }
            }
            for ev in guard.webhook_events.values() {
                out.push(sql_claim_webhook_event(ev));
            }
            for sess in guard.sessions.values() {
                out.push(sql_save_session(sess));
            }
            for tok in guard.scoped_tokens.values() {
                out.push(sql_save_scoped_token(tok));
            }
            // 4. CreditWatch ratings agency tables
            for state in guard.creditwatch_states.values() {
                out.push(sql_save_creditwatch_state(state, state_ver));
            }
            for action in &guard.creditwatch_actions {
                out.push(sql_save_creditwatch_action(action));
            }
            for case in guard.creditwatch_cases.values() {
                out.push(sql_save_creditwatch_case(case));
            }
            for pub_doc in guard.creditwatch_publications.values() {
                out.push(sql_save_creditwatch_publication(pub_doc));
            }
            for ev in guard.creditwatch_external_evidence.values() {
                out.push(sql_save_creditwatch_external_evidence(ev));
            }
            // 5. Personal session telemetry insights
            for sess in guard.user_telemetry_sessions.values() {
                out.push(sql_upsert_user_telemetry_session(sess));
            }
            for day in guard.user_daily_activity.values() {
                out.push(sql_upsert_user_daily_activity(day));
            }
            for err_rec in guard.user_error_codes.values() {
                out.push(sql_upsert_user_error_code(err_rec));
            }
            for crash in &guard.session_crash_events {
                out.push(sql_record_session_crash_event(crash));
            }
            // 6. Pooled Chess ELO arena
            for rating in guard.chess_player_ratings.values() {
                out.push(sql_save_chess_player_rating(rating));
            }
            for m in guard.chess_matches.values() {
                out.push(sql_save_chess_match(m));
            }
            for hist in &guard.chess_rating_history {
                out.push(sql_record_chess_rating_history(hist));
            }
            // 7. Mirror checkpoint watermark
            out.push(sql_upsert_d1_mirror_checkpoint(
                "primary", auth_seq, mir_seq, state_ver,
            ));
            out
        };

        let mut synced = 0usize;
        let mut errors = Vec::new();
        for (sql, params) in stmts {
            match d1.query(&sql, params).await {
                Ok(_) => synced += 1,
                Err(err) => {
                    let msg = format!("{err}");
                    eprintln!("[meowacc:d1-backfill] backfill statement failed: {msg}");
                    errors.push(msg);
                }
            }
        }
        self.mirror_state.set_backfill_errors(errors.clone());
        if let Some(first_err) = errors.first() {
            return Err(StudioError::StorageError(format!(
                "backfill synced {synced} statement(s) with {} error(s); first: {first_err}",
                errors.len()
            )));
        }
        Ok(synced)
    }

    async fn verify_d1_parity_inner(&self) -> Result<D1ParityReport, StudioError> {
        let local_counts: Vec<(&'static str, usize)> = {
            let guard = self.state.read();
            let invoice_count: usize = guard.billing_invoices.values().map(Vec::len).sum();
            vec![
                ("catalog_releases", guard.catalog.len()),
                ("release_manifests", guard.manifests.len()),
                ("release_audit_log", guard.audit_events.len()),
                ("telemetry_shards", guard.telemetry_shards.len()),
                (
                    "ranking_publication_snapshots",
                    guard.curated_publications.len(),
                ),
                ("ranking_glxb_shards", guard.glxb_shard_catalog.len()),
                ("org_accounts", guard.orgs.len()),
                ("org_team_seats", guard.seats.len()),
                ("org_audit_log", guard.org_audit_log.len()),
                ("user_accounts", guard.users.len()),
                ("user_sessions", guard.sessions.len()),
                ("scoped_api_tokens", guard.scoped_tokens.len()),
                ("org_billing", guard.org_billing.len()),
                ("billing_checkout_sessions", guard.checkout_sessions.len()),
                ("billing_invoices", invoice_count),
                ("billing_webhook_events", guard.webhook_events.len()),
                (
                    "creditwatch_provider_ratings",
                    guard.creditwatch_states.len(),
                ),
                (
                    "creditwatch_rating_actions",
                    guard.creditwatch_actions.len(),
                ),
                (
                    "creditwatch_surveillance_cases",
                    guard.creditwatch_cases.len(),
                ),
                (
                    "creditwatch_publications",
                    guard.creditwatch_publications.len(),
                ),
                (
                    "creditwatch_external_evidence",
                    guard.creditwatch_external_evidence.len(),
                ),
                (
                    "user_telemetry_sessions",
                    guard.user_telemetry_sessions.len(),
                ),
                ("user_daily_activity", guard.user_daily_activity.len()),
                ("user_error_code_diagnostics", guard.user_error_codes.len()),
                ("session_crash_events", guard.session_crash_events.len()),
                ("chess_player_ratings", guard.chess_player_ratings.len()),
                ("chess_matches", guard.chess_matches.len()),
                ("chess_rating_history", guard.chess_rating_history.len()),
            ]
        };

        let Some(ref d1) = self.cf_d1 else {
            return Ok(D1ParityReport {
                checked_at_ms: now_ms_utc(),
                d1_connected: false,
                all_in_sync: false,
                mismatched_tables: 0,
                query_errors: 0,
                tables: local_counts
                    .into_iter()
                    .map(|(t, local)| D1TableParityRow {
                        table: t.to_string(),
                        local_count: local,
                        remote_count: None,
                        delta: None,
                        in_sync: false,
                        error: Some("D1 client not configured".to_string()),
                    })
                    .collect(),
            });
        };

        // Query remote table counts in 4-table UNION ALL chunks (well within D1 compound SELECT limits).
        let mut remote_map: HashMap<String, usize> = HashMap::new();
        let mut chunk_errors: HashMap<String, String> = HashMap::new();
        for chunk in local_counts.chunks(4) {
            let sql = chunk
                .iter()
                .map(|(t, _)| format!("SELECT '{t}' AS t, COUNT(*) AS c FROM \"{t}\""))
                .collect::<Vec<_>>()
                .join(" UNION ALL ");
            match d1.query(&sql, vec![]).await {
                Ok(rows) => {
                    for row in rows {
                        if let (Some(t), Some(c)) = (
                            row.get("t").and_then(|v| v.as_str()),
                            row.get("c").and_then(|v| v.as_u64()),
                        ) {
                            remote_map.insert(t.to_string(), c as usize);
                        }
                    }
                }
                Err(err) => {
                    let msg = format!("{err}");
                    for (t, _) in chunk {
                        chunk_errors.insert((*t).to_string(), msg.clone());
                    }
                }
            }
        }

        let mut mismatched_tables = 0usize;
        let mut query_errors = 0usize;
        let mut tables = Vec::with_capacity(local_counts.len());
        for (tbl, local_count) in local_counts {
            if let Some(err) = chunk_errors.get(tbl) {
                query_errors += 1;
                tables.push(D1TableParityRow {
                    table: tbl.to_string(),
                    local_count,
                    remote_count: None,
                    delta: None,
                    in_sync: false,
                    error: Some(err.clone()),
                });
            } else if let Some(&remote_count) = remote_map.get(tbl) {
                let delta = (remote_count as i64) - (local_count as i64);
                let in_sync = remote_count == local_count;
                if !in_sync {
                    mismatched_tables += 1;
                }
                tables.push(D1TableParityRow {
                    table: tbl.to_string(),
                    local_count,
                    remote_count: Some(remote_count),
                    delta: Some(delta),
                    in_sync,
                    error: None,
                });
            } else {
                query_errors += 1;
                tables.push(D1TableParityRow {
                    table: tbl.to_string(),
                    local_count,
                    remote_count: None,
                    delta: None,
                    in_sync: false,
                    error: Some("missing count row in D1 response".to_string()),
                });
            }
        }

        Ok(D1ParityReport {
            checked_at_ms: now_ms_utc(),
            d1_connected: true,
            all_in_sync: mismatched_tables == 0 && query_errors == 0,
            mismatched_tables,
            query_errors,
            tables,
        })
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
        let stmts = vec![sql_upsert_catalog_entry(&entry)];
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
        let mirror = vec![sql_save_manifest(&record)];
        guard.manifests.insert(record.slug.clone(), record.clone());
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::SaveManifest { record }, mirror)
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
        let mirror = vec![sql_record_audit_event(&event)];
        guard.audit_events.push(event.clone());
        if guard.audit_events.len() > 2000 {
            let drain_count = guard.audit_events.len() - 2000;
            guard.audit_events.drain(0..drain_count);
        }
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::RecordAudit { event }, mirror)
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
            self.mirror_state.hydration_errors(),
            self.mirror_state.backfill_errors(),
            self.mirror_state.recent_mirror_errors(16),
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

    fn backfill_local_state_to_d1(&self) -> ReleaseBoxFuture<'_, usize> {
        Box::pin(async move { self.backfill_local_state_to_d1_inner().await })
    }

    fn drain_d1_mirror_queue(&self, timeout: Duration) -> ReleaseBoxFuture<'_, bool> {
        Box::pin(async move { Ok(self.drain_d1_mirror(timeout).await) })
    }

    fn verify_d1_parity(&self) -> ReleaseBoxFuture<'_, D1ParityReport> {
        Box::pin(async move { self.verify_d1_parity_inner().await })
    }

    fn save_org(&self, org: OrgAccount) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let stored = StoredOrgAccount::from(org);
        let mirror = vec![sql_save_org(&stored)];
        guard.orgs.insert(stored.org_id.clone(), stored.clone());
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::SaveOrg { org: stored }, mirror)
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
        let mirror = vec![sql_save_seat(&seat)];
        guard.seats.insert(seat.seat_id.clone(), seat.clone());
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::SaveSeat { seat }, mirror)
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
        let mirror = vec![sql_record_org_audit(&entry)];
        guard.org_audit_log.push(entry.clone());
        if guard.org_audit_log.len() > 5000 {
            let drain = guard.org_audit_log.len() - 5000;
            guard.org_audit_log.drain(0..drain);
        }
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::RecordOrgAudit { entry }, mirror)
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
        let mirror = vec![sql_save_user(&stored)];
        guard
            .users
            .insert(stored.account_id.clone(), stored.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveUser { user: stored },
            mirror,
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
        let mirror = vec![sql_save_session(&session)];
        guard
            .sessions
            .insert(session.session_id.clone(), session.clone());
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::SaveSession { session }, mirror)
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
                let mirror = vec![sql_revoke_session(account_id, session_id, now)];
                self.commit_wal_and_mirror(
                    &mut guard,
                    LedgerWalEntry::RevokeSession {
                        account_id: account_id.to_string(),
                        session_id: session_id.to_string(),
                        revoked_at: now,
                    },
                    mirror,
                )?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn save_scoped_token(&self, token: ScopedApiToken) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let mirror = vec![sql_save_scoped_token(&token)];
        guard
            .scoped_tokens
            .insert(token.token_id.clone(), token.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveScopedToken { token },
            mirror,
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
                let mirror = vec![sql_revoke_scoped_token(org_id, token_id, now)];
                self.commit_wal_and_mirror(
                    &mut guard,
                    LedgerWalEntry::RevokeScopedToken {
                        org_id: org_id.to_string(),
                        token_id: token_id.to_string(),
                        revoked_at: now,
                    },
                    mirror,
                )?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn save_org_billing(&self, record: OrgBillingRecord) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let mirror = vec![sql_save_org_billing(&record)];
        guard
            .org_billing
            .insert(record.org_id.clone(), record.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveOrgBilling { record },
            mirror,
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
        let mirror = vec![sql_save_checkout_session(&session)];
        guard
            .checkout_sessions
            .insert(session.session_id.clone(), session.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveCheckoutSession { session },
            mirror,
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
        let mirror = vec![sql_save_billing_invoice(&invoice)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveBillingInvoice { invoice },
            mirror,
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
        let mirror = vec![sql_claim_webhook_event(&event)];
        guard
            .webhook_events
            .insert(event.event_id.clone(), event.clone());
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::ClaimWebhookEvent { event },
            mirror,
        )?;
        Ok(true)
    }

    fn release_webhook_event_claim(&self, event_id: &str) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        if guard.webhook_events.remove(event_id).is_some() {
            let mirror = vec![sql_release_webhook_claim(event_id)];
            self.commit_wal_and_mirror(
                &mut guard,
                LedgerWalEntry::ReleaseWebhookClaim {
                    event_id: event_id.to_string(),
                },
                mirror,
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
            let mirror = vec![sql_update_webhook_outcome(
                event_id,
                org_id.as_deref(),
                &outcome,
                detail.as_deref(),
            )];
            self.commit_wal_and_mirror(
                &mut guard,
                LedgerWalEntry::UpdateWebhookOutcome {
                    event_id: event_id.to_string(),
                    org_id,
                    outcome,
                    detail,
                },
                mirror,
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

    fn upsert_user_telemetry_session(
        &self,
        session: UserTelemetrySessionRecord,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let key = user_session_key(&session.account_id, &session.session_id);
        guard.user_telemetry_sessions.insert(key, session.clone());
        // Cap in-memory sessions per ledger defensively if an account generates huge volume.
        if guard.user_telemetry_sessions.len() > 25_000 {
            if let Some(oldest_key) = guard
                .user_telemetry_sessions
                .iter()
                .min_by_key(|(_, s)| s.last_event_at_ms)
                .map(|(k, _)| k.clone())
            {
                guard.user_telemetry_sessions.remove(&oldest_key);
            }
        }
        let stmts = vec![sql_upsert_user_telemetry_session(&session)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::UpsertUserTelemetrySession {
                session: Box::new(session),
            },
            stmts,
        )
    }

    fn get_user_telemetry_session(
        &self,
        account_id: &str,
        session_id: &str,
    ) -> Option<UserTelemetrySessionRecord> {
        let guard = self.state.read();
        let key = user_session_key(account_id, session_id);
        guard.user_telemetry_sessions.get(&key).cloned()
    }

    fn list_user_telemetry_sessions(
        &self,
        account_id: Option<&str>,
        org_id: Option<&str>,
        limit: usize,
    ) -> Vec<UserTelemetrySessionRecord> {
        let guard = self.state.read();
        let mut items: Vec<UserTelemetrySessionRecord> = guard
            .user_telemetry_sessions
            .values()
            .filter(|s| {
                account_id.is_none_or(|aid| s.account_id == aid)
                    && org_id.is_none_or(|oid| s.org_id == oid)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.last_event_at_ms.cmp(&a.last_event_at_ms));
        items.truncate(limit.clamp(1, 2000));
        items
    }

    fn upsert_user_daily_activity(&self, day: UserDailyActivityRecord) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let key = user_daily_key(&day.account_id, &day.org_id, &day.day_utc);
        guard.user_daily_activity.insert(key, day.clone());
        let stmts = vec![sql_upsert_user_daily_activity(&day)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::UpsertUserDailyActivity { day },
            stmts,
        )
    }

    fn get_user_daily_activity(
        &self,
        account_id: &str,
        org_id: &str,
        day_utc: &str,
    ) -> Option<UserDailyActivityRecord> {
        let guard = self.state.read();
        let key = user_daily_key(account_id, org_id, day_utc);
        guard.user_daily_activity.get(&key).cloned()
    }

    fn list_user_daily_activity(
        &self,
        account_id: Option<&str>,
        org_id: Option<&str>,
    ) -> Vec<UserDailyActivityRecord> {
        let guard = self.state.read();
        let mut items: Vec<UserDailyActivityRecord> = guard
            .user_daily_activity
            .values()
            .filter(|d| {
                account_id.is_none_or(|aid| d.account_id == aid)
                    && org_id.is_none_or(|oid| d.org_id == oid)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| a.day_utc.cmp(&b.day_utc));
        items
    }

    fn upsert_user_error_code(&self, record: UserErrorCodeRecord) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let key = user_error_key(&record.account_id, &record.org_id, &record.code);
        guard.user_error_codes.insert(key, record.clone());
        let stmts = vec![sql_upsert_user_error_code(&record)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::UpsertUserErrorCode { record },
            stmts,
        )
    }

    fn get_user_error_code(
        &self,
        account_id: &str,
        org_id: &str,
        code: &str,
    ) -> Option<UserErrorCodeRecord> {
        let guard = self.state.read();
        let key = user_error_key(account_id, org_id, code);
        guard.user_error_codes.get(&key).cloned()
    }

    fn update_user_error_code_status(
        &self,
        account_id: &str,
        org_id: &str,
        code: &str,
        status: ErrorResolutionStatus,
        resolution_note: Option<String>,
        resolved_at_ms: Option<u64>,
    ) -> Result<Option<UserErrorCodeRecord>, StudioError> {
        let mut guard = self.state.write();
        let key = user_error_key(account_id, org_id, code);
        let updated = match guard.user_error_codes.get_mut(&key) {
            Some(rec) => {
                rec.resolution_status = status;
                rec.resolution_note = resolution_note.clone();
                rec.resolved_at_ms = resolved_at_ms;
                rec.clone()
            }
            None => return Ok(None),
        };
        let stmts = vec![sql_update_user_error_code_status(
            account_id,
            org_id,
            &updated.code,
            status,
            resolution_note.as_deref(),
            resolved_at_ms,
        )];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::UpdateUserErrorCodeStatus {
                account_id: account_id.to_string(),
                org_id: org_id.to_string(),
                code: updated.code.clone(),
                status,
                resolution_note,
                resolved_at_ms,
            },
            stmts,
        )?;
        Ok(Some(updated))
    }

    fn list_user_error_codes(
        &self,
        account_id: Option<&str>,
        org_id: Option<&str>,
    ) -> Vec<UserErrorCodeRecord> {
        let guard = self.state.read();
        let mut items: Vec<UserErrorCodeRecord> = guard
            .user_error_codes
            .values()
            .filter(|e| {
                account_id.is_none_or(|aid| e.account_id == aid)
                    && org_id.is_none_or(|oid| e.org_id == oid)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            b.severity
                .rank()
                .cmp(&a.severity.rank())
                .then(b.occurrences.cmp(&a.occurrences))
                .then(b.last_seen_ms.cmp(&a.last_seen_ms))
        });
        items
    }

    fn record_session_crash_event(
        &self,
        crash: SessionCrashEventRecord,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .session_crash_events
            .retain(|c| c.crash_event_id != crash.crash_event_id);
        guard.session_crash_events.push(crash.clone());
        guard
            .session_crash_events
            .sort_by(|a, b| b.occurred_at_ms.cmp(&a.occurred_at_ms));
        if guard.session_crash_events.len() > 5000 {
            guard.session_crash_events.truncate(5000);
        }
        let stmts = vec![sql_record_session_crash_event(&crash)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::RecordSessionCrashEvent { crash },
            stmts,
        )
    }

    fn list_session_crash_events(
        &self,
        account_id: Option<&str>,
        org_id: Option<&str>,
        limit: usize,
    ) -> Vec<SessionCrashEventRecord> {
        let guard = self.state.read();
        let mut items: Vec<SessionCrashEventRecord> = guard
            .session_crash_events
            .iter()
            .filter(|c| {
                account_id.is_none_or(|aid| c.account_id == aid)
                    && org_id.is_none_or(|oid| c.org_id == oid)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.occurred_at_ms.cmp(&a.occurred_at_ms));
        items.truncate(limit.clamp(1, 2000));
        items
    }

    fn save_chess_player_rating(&self, rating: ChessPlayerRating) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let key = chess_rating_key(&rating.account_id, rating.pool);
        guard.chess_player_ratings.insert(key, rating.clone());
        let stmts = vec![sql_save_chess_player_rating(&rating)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveChessPlayerRating { rating },
            stmts,
        )
    }

    fn get_chess_player_rating(
        &self,
        account_id: &str,
        pool: ChessPool,
    ) -> Option<ChessPlayerRating> {
        let key = chess_rating_key(account_id, pool);
        self.state.read().chess_player_ratings.get(&key).cloned()
    }

    fn list_chess_player_ratings(&self, pool: Option<ChessPool>) -> Vec<ChessPlayerRating> {
        self.state
            .read()
            .chess_player_ratings
            .values()
            .filter(|r| pool.is_none_or(|p| r.pool == p))
            .cloned()
            .collect()
    }

    fn save_chess_match(&self, record: ChessMatchRecord) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .chess_matches
            .insert(record.match_id.clone(), record.clone());
        let stmts = vec![sql_save_chess_match(&record)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::SaveChessMatch {
                record: Box::new(record),
            },
            stmts,
        )
    }

    fn get_chess_match(&self, match_id: &str) -> Option<ChessMatchRecord> {
        self.state.read().chess_matches.get(match_id).cloned()
    }

    fn list_chess_matches(
        &self,
        account_id: Option<&str>,
        pool: Option<ChessPool>,
        limit: usize,
    ) -> Vec<ChessMatchRecord> {
        let guard = self.state.read();
        let mut items: Vec<ChessMatchRecord> = guard
            .chess_matches
            .values()
            .filter(|m| {
                account_id.is_none_or(|aid| m.white_account_id == aid || m.black_account_id == aid)
                    && pool.is_none_or(|p| m.pool == p)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
        items.truncate(limit.clamp(1, 500));
        items
    }

    fn record_chess_rating_history(
        &self,
        entry: ChessRatingHistoryEntry,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard
            .chess_rating_history
            .retain(|h| h.history_id != entry.history_id);
        guard.chess_rating_history.push(entry.clone());
        guard
            .chess_rating_history
            .sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
        if guard.chess_rating_history.len() > 20_000 {
            guard.chess_rating_history.truncate(20_000);
        }
        let stmts = vec![sql_record_chess_rating_history(&entry)];
        self.commit_wal_and_mirror(
            &mut guard,
            LedgerWalEntry::RecordChessRatingHistory { entry },
            stmts,
        )
    }

    fn list_chess_rating_history(
        &self,
        account_id: &str,
        pool: Option<ChessPool>,
        limit: usize,
    ) -> Vec<ChessRatingHistoryEntry> {
        let guard = self.state.read();
        let mut items: Vec<ChessRatingHistoryEntry> = guard
            .chess_rating_history
            .iter()
            .filter(|h| h.account_id == account_id && pool.is_none_or(|p| h.pool == p))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
        items.truncate(limit.clamp(1, 200));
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

fn sql_upsert_user_telemetry_session(
    s: &UserTelemetrySessionRecord,
) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO user_telemetry_sessions (
            account_id, org_id, session_id, harness, primary_provider, primary_model,
            os_family, arch, started_at_ms, last_event_at_ms, ended_at_ms,
            active_duration_ms, wall_duration_ms, llm_wait_ms, tool_exec_ms, approval_wait_ms,
            turn_count, completed_turns, failed_turns, verified_shipped_turns,
            prompt_tokens, cached_prompt_tokens, completion_tokens, reasoning_tokens,
            metered_prompt_tokens, metered_cached_prompt_tokens, metered_tokens, non_metered_tokens,
            estimated_usd, lines_added, lines_removed, files_changed,
            status, crashed, crash_stage, crash_component, crash_signal, crash_error_code,
            crash_at_ms, crash_fatal, recovered_via, error_codes_json,
            recorded_days_utc_json, crashed_days_utc_json
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28,?29,?30,?31,?32,?33,?34,?35,?36,?37,?38,?39,?40,?41,?42,?43,?44)"
            .to_string(),
        vec![
            serde_json::json!(s.account_id),
            serde_json::json!(s.org_id),
            serde_json::json!(s.session_id),
            serde_json::json!(s.harness),
            serde_json::json!(s.primary_provider),
            serde_json::json!(s.primary_model),
            serde_json::json!(s.os_family),
            serde_json::json!(s.arch),
            serde_json::json!(s.started_at_ms),
            serde_json::json!(s.last_event_at_ms),
            serde_json::json!(s.ended_at_ms),
            serde_json::json!(s.active_duration_ms),
            serde_json::json!(s.wall_duration_ms),
            serde_json::json!(s.llm_wait_ms),
            serde_json::json!(s.tool_exec_ms),
            serde_json::json!(s.approval_wait_ms),
            serde_json::json!(s.turn_count),
            serde_json::json!(s.completed_turns),
            serde_json::json!(s.failed_turns),
            serde_json::json!(s.verified_shipped_turns),
            serde_json::json!(s.prompt_tokens),
            serde_json::json!(s.cached_prompt_tokens),
            serde_json::json!(s.completion_tokens),
            serde_json::json!(s.reasoning_tokens),
            serde_json::json!(s.metered_prompt_tokens),
            serde_json::json!(s.metered_cached_prompt_tokens),
            serde_json::json!(s.metered_tokens),
            serde_json::json!(s.non_metered_tokens),
            serde_json::json!(s.estimated_usd),
            serde_json::json!(s.lines_added),
            serde_json::json!(s.lines_removed),
            serde_json::json!(s.files_changed),
            serde_json::json!(s.status.as_str()),
            serde_json::json!(i32::from(s.crashed)),
            serde_json::json!(s.crash_stage.map(|st| st.as_str())),
            serde_json::json!(s.crash_component),
            serde_json::json!(s.crash_signal),
            serde_json::json!(s.crash_error_code),
            serde_json::json!(s.crash_at_ms),
            serde_json::json!(i32::from(s.crash_fatal)),
            serde_json::json!(s.recovered_via),
            serde_json::json!(serde_json::to_string(&s.error_codes).unwrap_or_else(|_| "[]".to_string())),
            serde_json::json!(serde_json::to_string(&s.recorded_days_utc).unwrap_or_else(|_| "[]".to_string())),
            serde_json::json!(serde_json::to_string(&s.crashed_days_utc).unwrap_or_else(|_| "[]".to_string())),
        ],
    )
}

fn sql_upsert_user_daily_activity(d: &UserDailyActivityRecord) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO user_daily_activity (
            account_id, org_id, day_utc, sessions_count, crashed_sessions_count,
            turns_count, verified_ships_count, active_time_ms, total_tokens,
            prompt_tokens, cached_prompt_tokens, completion_tokens, reasoning_tokens,
            estimated_usd, error_events_count, lines_changed, top_model, top_harness,
            seen_session_ids_json, crashed_session_ids_json
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20)"
            .to_string(),
        vec![
            serde_json::json!(d.account_id),
            serde_json::json!(d.org_id),
            serde_json::json!(d.day_utc),
            serde_json::json!(d.sessions_count),
            serde_json::json!(d.crashed_sessions_count),
            serde_json::json!(d.turns_count),
            serde_json::json!(d.verified_ships_count),
            serde_json::json!(d.active_time_ms),
            serde_json::json!(d.total_tokens),
            serde_json::json!(d.prompt_tokens),
            serde_json::json!(d.cached_prompt_tokens),
            serde_json::json!(d.completion_tokens),
            serde_json::json!(d.reasoning_tokens),
            serde_json::json!(d.estimated_usd),
            serde_json::json!(d.error_events_count),
            serde_json::json!(d.lines_changed),
            serde_json::json!(d.top_model),
            serde_json::json!(d.top_harness),
            serde_json::json!(
                serde_json::to_string(&d.seen_session_ids).unwrap_or_else(|_| "[]".to_string())
            ),
            serde_json::json!(
                serde_json::to_string(&d.crashed_session_ids).unwrap_or_else(|_| "[]".to_string())
            ),
        ],
    )
}

fn sql_upsert_user_error_code(e: &UserErrorCodeRecord) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO user_error_code_diagnostics (
            account_id, org_id, code, source, severity, stage, http_status, exit_code,
            retryable, occurrences, affected_sessions, crashed_sessions,
            first_seen_ms, last_seen_ms, last_session_id, last_provider, last_model,
            last_harness, resolution_status, resolution_note, resolved_at_ms,
            affected_session_ids_json
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22)"
            .to_string(),
        vec![
            serde_json::json!(e.account_id),
            serde_json::json!(e.org_id),
            serde_json::json!(e.code),
            serde_json::json!(e.source.as_str()),
            serde_json::json!(e.severity.as_str()),
            serde_json::json!(e.stage.as_str()),
            serde_json::json!(e.http_status),
            serde_json::json!(e.exit_code),
            serde_json::json!(i32::from(e.retryable)),
            serde_json::json!(e.occurrences),
            serde_json::json!(e.affected_sessions),
            serde_json::json!(e.crashed_sessions),
            serde_json::json!(e.first_seen_ms),
            serde_json::json!(e.last_seen_ms),
            serde_json::json!(e.last_session_id),
            serde_json::json!(e.last_provider),
            serde_json::json!(e.last_model),
            serde_json::json!(e.last_harness),
            serde_json::json!(e.resolution_status.as_str()),
            serde_json::json!(e.resolution_note),
            serde_json::json!(e.resolved_at_ms),
            serde_json::json!(
                serde_json::to_string(&e.affected_session_ids).unwrap_or_else(|_| "[]".to_string())
            ),
        ],
    )
}

fn sql_update_user_error_code_status(
    account_id: &str,
    org_id: &str,
    code: &str,
    status: ErrorResolutionStatus,
    resolution_note: Option<&str>,
    resolved_at_ms: Option<u64>,
) -> (String, Vec<serde_json::Value>) {
    (
        "UPDATE user_error_code_diagnostics
         SET resolution_status = ?4, resolution_note = ?5, resolved_at_ms = ?6
         WHERE account_id = ?1 AND org_id = ?2 AND code = ?3"
            .to_string(),
        vec![
            serde_json::json!(account_id),
            serde_json::json!(org_id),
            serde_json::json!(code),
            serde_json::json!(status.as_str()),
            serde_json::json!(resolution_note),
            serde_json::json!(resolved_at_ms),
        ],
    )
}

fn sql_record_session_crash_event(c: &SessionCrashEventRecord) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO session_crash_events (
            crash_event_id, account_id, org_id, session_id, occurred_at_ms,
            stage, component, signal, error_code, fatal, recovered_via,
            provider, model, harness
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)"
            .to_string(),
        vec![
            serde_json::json!(c.crash_event_id),
            serde_json::json!(c.account_id),
            serde_json::json!(c.org_id),
            serde_json::json!(c.session_id),
            serde_json::json!(c.occurred_at_ms),
            serde_json::json!(c.stage.as_str()),
            serde_json::json!(c.component),
            serde_json::json!(c.signal),
            serde_json::json!(c.error_code),
            serde_json::json!(i32::from(c.fatal)),
            serde_json::json!(c.recovered_via),
            serde_json::json!(c.provider),
            serde_json::json!(c.model),
            serde_json::json!(c.harness),
        ],
    )
}
