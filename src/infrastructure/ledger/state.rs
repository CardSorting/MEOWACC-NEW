// [LAYER: INFRASTRUCTURE]
//! Core in-memory snapshot state, WAL operation enum, composite key helpers,
//! WAL replay reducer, and `D1Ledger` struct definition.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::domain::{
    BillingCheckoutSession, BillingInvoiceRecord, BillingWebhookEventRecord, CatalogEntry,
    ChessMatchRecord, ChessPlayerRating, ChessPool, ChessRatingHistoryEntry, CreditPublication,
    CreditWatchCase, CuratedPublicationRecord, D1GlxbShardCatalogRecord, ErrorResolutionStatus,
    ExternalEvidenceRecord, OrgAuditEntry, OrgBillingRecord, ProviderRatingState,
    RatingActionRecord, ReleaseAuditEvent, ReleaseManifestRecord, ScopedApiToken,
    SessionCrashEventRecord, StoredOrgAccount, StoredUserAccount, TeamSeat,
    TelemetryShardDescriptor, UserDailyActivityRecord, UserErrorCodeRecord, UserSession,
    UserTelemetrySessionRecord,
};
use crate::infrastructure::cloudflare_d1::CloudflareD1Client;
use crate::infrastructure::ledger_d1_mirror::{D1MirrorState, MirrorBatchItem};
use crate::infrastructure::ledger_wal::{PersistenceMetrics, WalGenerationManifest};
use crate::plumbing::SharedState;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub(crate) struct LedgerSnapshot {
    #[serde(default)]
    pub(crate) compacted_seq: u64,
    #[serde(default)]
    pub(crate) state_version: u64,
    pub(crate) catalog: HashMap<String, CatalogEntry>,
    pub(crate) manifests: HashMap<String, ReleaseManifestRecord>,
    pub(crate) audit_events: Vec<ReleaseAuditEvent>,
    #[serde(default)]
    pub(crate) telemetry_shards: HashMap<String, TelemetryShardDescriptor>,
    #[serde(default)]
    pub(crate) curated_publications: Vec<CuratedPublicationRecord>,
    #[serde(default)]
    pub(crate) glxb_shard_catalog: HashMap<String, D1GlxbShardCatalogRecord>,
    #[serde(default)]
    pub(crate) orgs: HashMap<String, StoredOrgAccount>,
    #[serde(default)]
    pub(crate) seats: HashMap<String, TeamSeat>,
    #[serde(default)]
    pub(crate) org_audit_log: Vec<OrgAuditEntry>,
    #[serde(default)]
    pub(crate) users: HashMap<String, StoredUserAccount>,
    #[serde(default)]
    pub(crate) sessions: HashMap<String, UserSession>,
    #[serde(default)]
    pub(crate) scoped_tokens: HashMap<String, ScopedApiToken>,
    #[serde(default)]
    pub(crate) org_billing: HashMap<String, OrgBillingRecord>,
    #[serde(default)]
    pub(crate) checkout_sessions: HashMap<String, BillingCheckoutSession>,
    #[serde(default)]
    pub(crate) billing_invoices: HashMap<String, Vec<BillingInvoiceRecord>>,
    #[serde(default)]
    pub(crate) webhook_events: HashMap<String, BillingWebhookEventRecord>,
    #[serde(default)]
    pub(crate) creditwatch_states: HashMap<String, ProviderRatingState>,
    #[serde(default)]
    pub(crate) creditwatch_actions: Vec<RatingActionRecord>,
    #[serde(default)]
    pub(crate) creditwatch_cases: HashMap<String, CreditWatchCase>,
    #[serde(default)]
    pub(crate) creditwatch_publications: HashMap<String, CreditPublication>,
    #[serde(default)]
    pub(crate) creditwatch_external_evidence: HashMap<String, ExternalEvidenceRecord>,
    #[serde(default)]
    pub(crate) user_telemetry_sessions: HashMap<String, UserTelemetrySessionRecord>,
    #[serde(default)]
    pub(crate) user_daily_activity: HashMap<String, UserDailyActivityRecord>,
    #[serde(default)]
    pub(crate) user_error_codes: HashMap<String, UserErrorCodeRecord>,
    #[serde(default)]
    pub(crate) session_crash_events: Vec<SessionCrashEventRecord>,
    #[serde(default)]
    pub(crate) chess_player_ratings: HashMap<String, ChessPlayerRating>,
    #[serde(default)]
    pub(crate) chess_matches: HashMap<String, ChessMatchRecord>,
    #[serde(default)]
    pub(crate) chess_rating_history: Vec<ChessRatingHistoryEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(crate) enum LedgerWalEntry {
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

pub(crate) fn chess_rating_key(account_id: &str, pool: ChessPool) -> String {
    format!("{account_id}::{}", pool.as_str())
}

pub(crate) fn user_session_key(account_id: &str, session_id: &str) -> String {
    format!("{account_id}::{session_id}")
}

pub(crate) fn user_daily_key(account_id: &str, org_id: &str, day_utc: &str) -> String {
    format!("{account_id}::{org_id}::{day_utc}")
}

pub(crate) fn user_error_key(account_id: &str, org_id: &str, code: &str) -> String {
    format!("{account_id}::{org_id}::{}", code.to_ascii_uppercase())
}

pub(crate) fn glxb_catalog_key(rec: &D1GlxbShardCatalogRecord) -> String {
    format!("{}:{}:{}", rec.revision, rec.route, rec.shard_id)
}

pub(crate) fn apply_wal_entry(snap: &mut LedgerSnapshot, entry: LedgerWalEntry) {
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
    pub(crate) state: SharedState<LedgerSnapshot>,
    pub(crate) data_dir: Option<PathBuf>,
    pub(crate) lock_path: Option<PathBuf>,
    pub(crate) wal_gen: Arc<Mutex<WalGenerationManifest>>,
    pub(crate) metrics: Arc<PersistenceMetrics>,
    pub(crate) cf_d1: Option<Arc<CloudflareD1Client>>,
    pub(crate) cf_write_tx: Arc<Mutex<Option<tokio::sync::mpsc::Sender<MirrorBatchItem>>>>,
    pub(crate) mirror_state: Arc<D1MirrorState>,
}
