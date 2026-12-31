// [LAYER: INFRASTRUCTURE]
//! `IReleaseLedger` trait implementation for `D1Ledger`, delegating to domain-focused
//! inherent methods across the `ledger/` submodules.

use std::time::Duration;

use crate::domain::{
    BillingCheckoutSession, BillingInvoiceRecord, BillingWebhookEventRecord, CatalogEntry,
    ChessMatchRecord, ChessPlayerRating, ChessPool, ChessRatingHistoryEntry, CreditPublication,
    CreditWatchCase, CuratedPublicationRecord, D1GlxbShardCatalogRecord, D1ParityReport,
    D1PersistenceStats, ErrorResolutionStatus, ExternalEvidenceRecord, IReleaseLedger, OrgAccount,
    OrgAuditEntry, OrgBillingRecord, ProviderRatingState, RatingActionRecord, ReleaseAuditEvent,
    ReleaseBoxFuture, ReleaseManifestRecord, ScopedApiToken, SessionCrashEventRecord, StudioError,
    TeamSeat, TelemetryShardDescriptor, UserAccount, UserDailyActivityRecord, UserErrorCodeRecord,
    UserSession, UserTelemetrySessionRecord,
};
use crate::infrastructure::ledger::state::D1Ledger;
use crate::infrastructure::ledger_d1_mirror::replay_unresolved_batches;

impl IReleaseLedger for D1Ledger {
    fn upsert_catalog_entry(&self, entry: CatalogEntry) -> Result<(), StudioError> {
        self.upsert_catalog_entry_inner(entry)
    }

    fn list_catalog(&self) -> Vec<CatalogEntry> {
        self.list_catalog_inner()
    }

    fn get_catalog_entry(&self, slug: &str) -> Result<CatalogEntry, StudioError> {
        self.get_catalog_entry_inner(slug)
    }

    fn save_manifest_snapshot(&self, record: ReleaseManifestRecord) -> Result<(), StudioError> {
        self.save_manifest_snapshot_inner(record)
    }

    fn get_manifest_snapshot(&self, slug: &str) -> Option<ReleaseManifestRecord> {
        self.get_manifest_snapshot_inner(slug)
    }

    fn count_cached_manifests(&self) -> usize {
        self.count_cached_manifests_inner()
    }

    fn record_audit_event(&self, event: ReleaseAuditEvent) -> Result<(), StudioError> {
        self.record_audit_event_inner(event)
    }

    fn list_audit_events(&self, slug: &str, limit: usize) -> Vec<ReleaseAuditEvent> {
        self.list_audit_events_inner(slug, limit)
    }

    fn save_telemetry_shard(&self, desc: TelemetryShardDescriptor) -> Result<(), StudioError> {
        self.save_telemetry_shard_inner(desc)
    }

    fn list_telemetry_shards(&self) -> Vec<TelemetryShardDescriptor> {
        self.list_telemetry_shards_inner()
    }

    fn delete_telemetry_shard(&self, r2_key: &str) -> Result<bool, StudioError> {
        self.delete_telemetry_shard_inner(r2_key)
    }

    fn save_curated_publication(
        &self,
        record: CuratedPublicationRecord,
    ) -> Result<(), StudioError> {
        self.save_curated_publication_inner(record)
    }

    fn latest_curated_publication(&self) -> Option<CuratedPublicationRecord> {
        self.latest_curated_publication_inner()
    }

    fn list_curated_publications(&self, limit: usize) -> Vec<CuratedPublicationRecord> {
        self.list_curated_publications_inner(limit)
    }

    fn save_glxb_shard_catalog(
        &self,
        records: Vec<D1GlxbShardCatalogRecord>,
    ) -> Result<(), StudioError> {
        self.save_glxb_shard_catalog_inner(records)
    }

    fn list_glxb_shard_catalog(&self) -> Vec<D1GlxbShardCatalogRecord> {
        self.list_glxb_shard_catalog_inner()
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
        self.save_org_inner(org)
    }

    fn get_org(&self, org_id: &str) -> Result<OrgAccount, StudioError> {
        self.get_org_inner(org_id)
    }

    fn find_org_by_desk_key_hash(&self, sha256_hex: &str) -> Option<OrgAccount> {
        self.find_org_by_desk_key_hash_inner(sha256_hex)
    }

    fn list_orgs(&self) -> Vec<OrgAccount> {
        self.list_orgs_inner()
    }

    fn save_seat(&self, seat: TeamSeat) -> Result<(), StudioError> {
        self.save_seat_inner(seat)
    }

    fn get_seat(&self, org_id: &str, seat_id: &str) -> Result<TeamSeat, StudioError> {
        self.get_seat_inner(org_id, seat_id)
    }

    fn list_seats(&self, org_id: &str) -> Vec<TeamSeat> {
        self.list_seats_inner(org_id)
    }

    fn record_org_audit(&self, entry: OrgAuditEntry) -> Result<(), StudioError> {
        self.record_org_audit_inner(entry)
    }

    fn list_org_audit(&self, org_id: &str, limit: usize) -> Vec<OrgAuditEntry> {
        self.list_org_audit_inner(org_id, limit)
    }

    fn save_user(&self, user: UserAccount) -> Result<(), StudioError> {
        self.save_user_inner(user)
    }

    fn get_user(&self, account_id: &str) -> Result<UserAccount, StudioError> {
        self.get_user_inner(account_id)
    }

    fn find_user_by_email(&self, email_lower: &str) -> Option<UserAccount> {
        self.find_user_by_email_inner(email_lower)
    }

    fn save_session(&self, session: UserSession) -> Result<(), StudioError> {
        self.save_session_inner(session)
    }

    fn find_session_by_token_hash(&self, sha256_hex: &str) -> Option<UserSession> {
        self.find_session_by_token_hash_inner(sha256_hex)
    }

    fn list_user_sessions(&self, account_id: &str) -> Vec<UserSession> {
        self.list_user_sessions_inner(account_id)
    }

    fn revoke_session(&self, account_id: &str, session_id: &str) -> Result<bool, StudioError> {
        self.revoke_session_inner(account_id, session_id)
    }

    fn save_scoped_token(&self, token: ScopedApiToken) -> Result<(), StudioError> {
        self.save_scoped_token_inner(token)
    }

    fn find_scoped_token_by_hash(&self, sha256_hex: &str) -> Option<ScopedApiToken> {
        self.find_scoped_token_by_hash_inner(sha256_hex)
    }

    fn list_scoped_tokens(&self, org_id: &str) -> Vec<ScopedApiToken> {
        self.list_scoped_tokens_inner(org_id)
    }

    fn revoke_scoped_token(&self, org_id: &str, token_id: &str) -> Result<bool, StudioError> {
        self.revoke_scoped_token_inner(org_id, token_id)
    }

    fn save_org_billing(&self, record: OrgBillingRecord) -> Result<(), StudioError> {
        self.save_org_billing_inner(record)
    }

    fn get_org_billing(&self, org_id: &str) -> Option<OrgBillingRecord> {
        self.get_org_billing_inner(org_id)
    }

    fn list_all_org_billing(&self) -> Vec<OrgBillingRecord> {
        self.list_all_org_billing_inner()
    }

    fn find_org_billing_by_customer(&self, customer_id: &str) -> Option<OrgBillingRecord> {
        self.find_org_billing_by_customer_inner(customer_id)
    }

    fn find_org_billing_by_subscription(&self, subscription_id: &str) -> Option<OrgBillingRecord> {
        self.find_org_billing_by_subscription_inner(subscription_id)
    }

    fn save_checkout_session(&self, session: BillingCheckoutSession) -> Result<(), StudioError> {
        self.save_checkout_session_inner(session)
    }

    fn get_checkout_session(&self, session_id: &str) -> Option<BillingCheckoutSession> {
        self.get_checkout_session_inner(session_id)
    }

    fn save_billing_invoice(&self, invoice: BillingInvoiceRecord) -> Result<(), StudioError> {
        self.save_billing_invoice_inner(invoice)
    }

    fn list_billing_invoices(&self, org_id: &str, limit: usize) -> Vec<BillingInvoiceRecord> {
        self.list_billing_invoices_inner(org_id, limit)
    }

    fn claim_webhook_event(&self, event: BillingWebhookEventRecord) -> Result<bool, StudioError> {
        self.claim_webhook_event_inner(event)
    }

    fn release_webhook_event_claim(&self, event_id: &str) -> Result<(), StudioError> {
        self.release_webhook_event_claim_inner(event_id)
    }

    fn update_webhook_event_outcome(
        &self,
        event_id: &str,
        org_id: Option<String>,
        outcome: String,
        detail: Option<String>,
    ) -> Result<(), StudioError> {
        self.update_webhook_event_outcome_inner(event_id, org_id, outcome, detail)
    }

    fn list_webhook_events(
        &self,
        org_id: Option<&str>,
        limit: usize,
    ) -> Vec<BillingWebhookEventRecord> {
        self.list_webhook_events_inner(org_id, limit)
    }

    fn save_creditwatch_provider_state(
        &self,
        state: ProviderRatingState,
    ) -> Result<(), StudioError> {
        self.save_creditwatch_provider_state_inner(state)
    }

    fn get_creditwatch_provider_state(&self, provider_id: &str) -> Option<ProviderRatingState> {
        self.get_creditwatch_provider_state_inner(provider_id)
    }

    fn list_creditwatch_provider_states(&self) -> Vec<ProviderRatingState> {
        self.list_creditwatch_provider_states_inner()
    }

    fn save_creditwatch_rating_action(
        &self,
        action: RatingActionRecord,
    ) -> Result<(), StudioError> {
        self.save_creditwatch_rating_action_inner(action)
    }

    fn list_creditwatch_rating_actions(
        &self,
        provider_id: Option<&str>,
        limit: usize,
    ) -> Vec<RatingActionRecord> {
        self.list_creditwatch_rating_actions_inner(provider_id, limit)
    }

    fn save_creditwatch_case(&self, case: CreditWatchCase) -> Result<(), StudioError> {
        self.save_creditwatch_case_inner(case)
    }

    fn get_creditwatch_case(&self, case_id: &str) -> Option<CreditWatchCase> {
        self.get_creditwatch_case_inner(case_id)
    }

    fn list_creditwatch_cases(&self, provider_id: Option<&str>) -> Vec<CreditWatchCase> {
        self.list_creditwatch_cases_inner(provider_id)
    }

    fn save_creditwatch_publication(&self, pub_doc: CreditPublication) -> Result<(), StudioError> {
        self.save_creditwatch_publication_inner(pub_doc)
    }

    fn get_creditwatch_publication(&self, publication_id: &str) -> Option<CreditPublication> {
        self.get_creditwatch_publication_inner(publication_id)
    }

    fn list_creditwatch_publications(
        &self,
        provider_id: Option<&str>,
        limit: usize,
    ) -> Vec<CreditPublication> {
        self.list_creditwatch_publications_inner(provider_id, limit)
    }

    fn save_creditwatch_external_evidence(
        &self,
        item: ExternalEvidenceRecord,
    ) -> Result<(), StudioError> {
        self.save_creditwatch_external_evidence_inner(item)
    }

    fn resolve_creditwatch_external_evidence(
        &self,
        evidence_id: &str,
        resolution_note: String,
        resolved_at_ms: u64,
    ) -> Result<Option<ExternalEvidenceRecord>, StudioError> {
        self.resolve_creditwatch_external_evidence_inner(
            evidence_id,
            resolution_note,
            resolved_at_ms,
        )
    }

    fn list_creditwatch_external_evidence(
        &self,
        provider_id: Option<&str>,
    ) -> Vec<ExternalEvidenceRecord> {
        self.list_creditwatch_external_evidence_inner(provider_id)
    }

    fn upsert_user_telemetry_session(
        &self,
        session: UserTelemetrySessionRecord,
    ) -> Result<(), StudioError> {
        self.upsert_user_telemetry_session_inner(session)
    }

    fn get_user_telemetry_session(
        &self,
        account_id: &str,
        session_id: &str,
    ) -> Option<UserTelemetrySessionRecord> {
        self.get_user_telemetry_session_inner(account_id, session_id)
    }

    fn list_user_telemetry_sessions(
        &self,
        account_id: Option<&str>,
        org_id: Option<&str>,
        limit: usize,
    ) -> Vec<UserTelemetrySessionRecord> {
        self.list_user_telemetry_sessions_inner(account_id, org_id, limit)
    }

    fn upsert_user_daily_activity(&self, day: UserDailyActivityRecord) -> Result<(), StudioError> {
        self.upsert_user_daily_activity_inner(day)
    }

    fn get_user_daily_activity(
        &self,
        account_id: &str,
        org_id: &str,
        day_utc: &str,
    ) -> Option<UserDailyActivityRecord> {
        self.get_user_daily_activity_inner(account_id, org_id, day_utc)
    }

    fn list_user_daily_activity(
        &self,
        account_id: Option<&str>,
        org_id: Option<&str>,
    ) -> Vec<UserDailyActivityRecord> {
        self.list_user_daily_activity_inner(account_id, org_id)
    }

    fn upsert_user_error_code(&self, record: UserErrorCodeRecord) -> Result<(), StudioError> {
        self.upsert_user_error_code_inner(record)
    }

    fn get_user_error_code(
        &self,
        account_id: &str,
        org_id: &str,
        code: &str,
    ) -> Option<UserErrorCodeRecord> {
        self.get_user_error_code_inner(account_id, org_id, code)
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
        self.update_user_error_code_status_inner(
            account_id,
            org_id,
            code,
            status,
            resolution_note,
            resolved_at_ms,
        )
    }

    fn list_user_error_codes(
        &self,
        account_id: Option<&str>,
        org_id: Option<&str>,
    ) -> Vec<UserErrorCodeRecord> {
        self.list_user_error_codes_inner(account_id, org_id)
    }

    fn record_session_crash_event(
        &self,
        crash: SessionCrashEventRecord,
    ) -> Result<(), StudioError> {
        self.record_session_crash_event_inner(crash)
    }

    fn list_session_crash_events(
        &self,
        account_id: Option<&str>,
        org_id: Option<&str>,
        limit: usize,
    ) -> Vec<SessionCrashEventRecord> {
        self.list_session_crash_events_inner(account_id, org_id, limit)
    }

    fn save_chess_player_rating(&self, rating: ChessPlayerRating) -> Result<(), StudioError> {
        self.save_chess_player_rating_inner(rating)
    }

    fn get_chess_player_rating(
        &self,
        account_id: &str,
        pool: ChessPool,
    ) -> Option<ChessPlayerRating> {
        self.get_chess_player_rating_inner(account_id, pool)
    }

    fn list_chess_player_ratings(&self, pool: Option<ChessPool>) -> Vec<ChessPlayerRating> {
        self.list_chess_player_ratings_inner(pool)
    }

    fn save_chess_match(&self, record: ChessMatchRecord) -> Result<(), StudioError> {
        self.save_chess_match_inner(record)
    }

    fn get_chess_match(&self, match_id: &str) -> Option<ChessMatchRecord> {
        self.get_chess_match_inner(match_id)
    }

    fn list_chess_matches(
        &self,
        account_id: Option<&str>,
        pool: Option<ChessPool>,
        limit: usize,
    ) -> Vec<ChessMatchRecord> {
        self.list_chess_matches_inner(account_id, pool, limit)
    }

    fn record_chess_rating_history(
        &self,
        entry: ChessRatingHistoryEntry,
    ) -> Result<(), StudioError> {
        self.record_chess_rating_history_inner(entry)
    }

    fn list_chess_rating_history(
        &self,
        account_id: &str,
        pool: Option<ChessPool>,
        limit: usize,
    ) -> Vec<ChessRatingHistoryEntry> {
        self.list_chess_rating_history_inner(account_id, pool, limit)
    }

    fn ping(&self) -> Result<(), StudioError> {
        let _guard = self.state.read();
        Ok(())
    }
}
