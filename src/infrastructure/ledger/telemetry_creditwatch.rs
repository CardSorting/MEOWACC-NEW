// [LAYER: INFRASTRUCTURE]
//! Catalog, manifest, telemetry shard, curated publication, CreditWatch surveillance,
//! and personal session telemetry persistence operations for `D1Ledger`.

use std::sync::atomic::Ordering;

use crate::domain::{
    CatalogEntry, CreditPublication, CreditWatchCase, CuratedPublicationRecord,
    D1GlxbShardCatalogRecord, ErrorResolutionStatus, ExternalEvidenceRecord, ProviderRatingState,
    RatingActionRecord, ReleaseAuditEvent, ReleaseManifestRecord, SessionCrashEventRecord,
    StudioError, TelemetryShardDescriptor, UserDailyActivityRecord, UserErrorCodeRecord,
    UserTelemetrySessionRecord,
};
use crate::infrastructure::ledger::sql_builders::{
    sql_record_session_crash_event, sql_resolve_creditwatch_external_evidence,
    sql_save_creditwatch_action, sql_save_creditwatch_case, sql_save_creditwatch_external_evidence,
    sql_save_creditwatch_publication, sql_save_creditwatch_state, sql_save_curated_publication,
    sql_save_glxb_shard_catalog, sql_save_telemetry_shard, sql_update_user_error_code_status,
    sql_upsert_user_daily_activity, sql_upsert_user_error_code, sql_upsert_user_telemetry_session,
};
use crate::infrastructure::ledger::state::{
    glxb_catalog_key, user_daily_key, user_error_key, user_session_key, D1Ledger, LedgerWalEntry,
};
use crate::infrastructure::ledger_auth_sql::{
    sql_record_audit_event, sql_save_manifest, sql_upsert_catalog_entry,
};

impl D1Ledger {
    pub(crate) fn upsert_catalog_entry_inner(
        &self,
        entry: CatalogEntry,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        guard.catalog.insert(entry.slug.clone(), entry.clone());
        let stmts = vec![sql_upsert_catalog_entry(&entry)];
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::UpsertCatalog { entry }, stmts)
    }

    pub(crate) fn list_catalog_inner(&self) -> Vec<CatalogEntry> {
        let guard = self.state.read();
        let mut items: Vec<CatalogEntry> = guard.catalog.values().cloned().collect();
        items.sort_by(|a, b| a.catalog.cmp(&b.catalog));
        items
    }

    pub(crate) fn get_catalog_entry_inner(&self, slug: &str) -> Result<CatalogEntry, StudioError> {
        let guard = self.state.read();
        guard
            .catalog
            .get(slug)
            .cloned()
            .ok_or_else(|| StudioError::NotFound(format!("release '{slug}' not found")))
    }

    pub(crate) fn save_manifest_snapshot_inner(
        &self,
        record: ReleaseManifestRecord,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let mirror = vec![sql_save_manifest(&record)];
        guard.manifests.insert(record.slug.clone(), record.clone());
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::SaveManifest { record }, mirror)
    }

    pub(crate) fn get_manifest_snapshot_inner(&self, slug: &str) -> Option<ReleaseManifestRecord> {
        let guard = self.state.read();
        guard.manifests.get(slug).cloned()
    }

    pub(crate) fn count_cached_manifests_inner(&self) -> usize {
        self.state.read().manifests.len()
    }

    pub(crate) fn record_audit_event_inner(
        &self,
        event: ReleaseAuditEvent,
    ) -> Result<(), StudioError> {
        let mut guard = self.state.write();
        let mirror = vec![sql_record_audit_event(&event)];
        guard.audit_events.push(event.clone());
        if guard.audit_events.len() > 2000 {
            let drain_count = guard.audit_events.len() - 2000;
            guard.audit_events.drain(0..drain_count);
        }
        self.commit_wal_and_mirror(&mut guard, LedgerWalEntry::RecordAudit { event }, mirror)
    }

    pub(crate) fn list_audit_events_inner(
        &self,
        slug: &str,
        limit: usize,
    ) -> Vec<ReleaseAuditEvent> {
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

    pub(crate) fn save_telemetry_shard_inner(
        &self,
        desc: TelemetryShardDescriptor,
    ) -> Result<(), StudioError> {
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

    pub(crate) fn list_telemetry_shards_inner(&self) -> Vec<TelemetryShardDescriptor> {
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

    pub(crate) fn delete_telemetry_shard_inner(&self, r2_key: &str) -> Result<bool, StudioError> {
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

    pub(crate) fn save_curated_publication_inner(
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

    pub(crate) fn latest_curated_publication_inner(&self) -> Option<CuratedPublicationRecord> {
        let guard = self.state.read();
        guard.curated_publications.first().cloned()
    }

    pub(crate) fn list_curated_publications_inner(
        &self,
        limit: usize,
    ) -> Vec<CuratedPublicationRecord> {
        let guard = self.state.read();
        guard
            .curated_publications
            .iter()
            .take(limit)
            .cloned()
            .collect()
    }

    pub(crate) fn save_glxb_shard_catalog_inner(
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

    pub(crate) fn list_glxb_shard_catalog_inner(&self) -> Vec<D1GlxbShardCatalogRecord> {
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

    pub(crate) fn save_creditwatch_provider_state_inner(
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

    pub(crate) fn get_creditwatch_provider_state_inner(
        &self,
        provider_id: &str,
    ) -> Option<ProviderRatingState> {
        let guard = self.state.read();
        guard.creditwatch_states.get(provider_id).cloned()
    }

    pub(crate) fn list_creditwatch_provider_states_inner(&self) -> Vec<ProviderRatingState> {
        let guard = self.state.read();
        guard.creditwatch_states.values().cloned().collect()
    }

    pub(crate) fn save_creditwatch_rating_action_inner(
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

    pub(crate) fn list_creditwatch_rating_actions_inner(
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

    pub(crate) fn save_creditwatch_case_inner(
        &self,
        case: CreditWatchCase,
    ) -> Result<(), StudioError> {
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

    pub(crate) fn get_creditwatch_case_inner(&self, case_id: &str) -> Option<CreditWatchCase> {
        let guard = self.state.read();
        guard.creditwatch_cases.get(case_id).cloned()
    }

    pub(crate) fn list_creditwatch_cases_inner(
        &self,
        provider_id: Option<&str>,
    ) -> Vec<CreditWatchCase> {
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

    pub(crate) fn save_creditwatch_publication_inner(
        &self,
        pub_doc: CreditPublication,
    ) -> Result<(), StudioError> {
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

    pub(crate) fn get_creditwatch_publication_inner(
        &self,
        publication_id: &str,
    ) -> Option<CreditPublication> {
        let guard = self.state.read();
        guard.creditwatch_publications.get(publication_id).cloned()
    }

    pub(crate) fn list_creditwatch_publications_inner(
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

    pub(crate) fn save_creditwatch_external_evidence_inner(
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

    pub(crate) fn resolve_creditwatch_external_evidence_inner(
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

    pub(crate) fn list_creditwatch_external_evidence_inner(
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

    pub(crate) fn upsert_user_telemetry_session_inner(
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

    pub(crate) fn get_user_telemetry_session_inner(
        &self,
        account_id: &str,
        session_id: &str,
    ) -> Option<UserTelemetrySessionRecord> {
        let guard = self.state.read();
        let key = user_session_key(account_id, session_id);
        guard.user_telemetry_sessions.get(&key).cloned()
    }

    pub(crate) fn list_user_telemetry_sessions_inner(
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

    pub(crate) fn upsert_user_daily_activity_inner(
        &self,
        day: UserDailyActivityRecord,
    ) -> Result<(), StudioError> {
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

    pub(crate) fn get_user_daily_activity_inner(
        &self,
        account_id: &str,
        org_id: &str,
        day_utc: &str,
    ) -> Option<UserDailyActivityRecord> {
        let guard = self.state.read();
        let key = user_daily_key(account_id, org_id, day_utc);
        guard.user_daily_activity.get(&key).cloned()
    }

    pub(crate) fn list_user_daily_activity_inner(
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

    pub(crate) fn upsert_user_error_code_inner(
        &self,
        record: UserErrorCodeRecord,
    ) -> Result<(), StudioError> {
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

    pub(crate) fn get_user_error_code_inner(
        &self,
        account_id: &str,
        org_id: &str,
        code: &str,
    ) -> Option<UserErrorCodeRecord> {
        let guard = self.state.read();
        let key = user_error_key(account_id, org_id, code);
        guard.user_error_codes.get(&key).cloned()
    }

    pub(crate) fn update_user_error_code_status_inner(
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

    pub(crate) fn list_user_error_codes_inner(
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

    pub(crate) fn record_session_crash_event_inner(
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

    pub(crate) fn list_session_crash_events_inner(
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
}
