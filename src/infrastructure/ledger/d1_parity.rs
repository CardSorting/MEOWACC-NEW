// [LAYER: INFRASTRUCTURE]
//! Full local-to-D1 backfill synchronization and 28-table remote parity verification for `D1Ledger`.

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use crate::domain::{D1GlxbShardCatalogRecord, D1ParityReport, D1TableParityRow, StudioError};
use crate::infrastructure::ledger::sql_builders::{
    sql_record_session_crash_event, sql_save_creditwatch_action, sql_save_creditwatch_case,
    sql_save_creditwatch_external_evidence, sql_save_creditwatch_publication,
    sql_save_creditwatch_state, sql_save_curated_publication, sql_save_glxb_shard_catalog,
    sql_save_telemetry_shard, sql_upsert_user_daily_activity, sql_upsert_user_error_code,
    sql_upsert_user_telemetry_session,
};
use crate::infrastructure::ledger::state::D1Ledger;
use crate::infrastructure::ledger_auth_sql::{
    sql_claim_webhook_event, sql_record_audit_event, sql_record_org_audit,
    sql_save_billing_invoice, sql_save_checkout_session, sql_save_manifest, sql_save_org,
    sql_save_org_billing, sql_save_scoped_token, sql_save_seat, sql_save_session, sql_save_user,
    sql_upsert_catalog_entry, sql_upsert_d1_mirror_checkpoint,
};
use crate::infrastructure::ledger_chess_sql::{
    sql_record_chess_rating_history, sql_save_chess_match, sql_save_chess_player_rating,
};
use crate::infrastructure::ledger_wal::now_ms_utc;

impl D1Ledger {
    pub(crate) async fn backfill_local_state_to_d1_inner(&self) -> Result<usize, StudioError> {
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

    pub(crate) async fn verify_d1_parity_inner(&self) -> Result<D1ParityReport, StudioError> {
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
