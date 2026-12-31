// [LAYER: INFRASTRUCTURE]
//! Cold-boot Cloudflare D1 hydration and startup foreign-key-ordered backfill for `D1Ledger`.

use std::collections::HashSet;
use std::sync::atomic::Ordering;

use crate::domain::StudioError;
use crate::infrastructure::ledger::d1_hydration_parsers::{
    parse_creditwatch_action_row, parse_creditwatch_case_row,
    parse_creditwatch_external_evidence_row, parse_creditwatch_publication_row,
    parse_creditwatch_state_row, parse_curated_publication_row, parse_glxb_shard_catalog_row,
    parse_session_crash_event_row, parse_telemetry_shard_row, parse_user_daily_activity_row,
    parse_user_error_code_row, parse_user_telemetry_session_row,
};
use crate::infrastructure::ledger::state::{
    chess_rating_key, glxb_catalog_key, user_daily_key, user_error_key, user_session_key, D1Ledger,
};
use crate::infrastructure::ledger_auth_sql::{
    parse_audit_event_row, parse_billing_invoice_row, parse_catalog_row,
    parse_checkout_session_row, parse_manifest_row, parse_org_audit_row, parse_org_billing_row,
    parse_org_row, parse_scoped_token_row, parse_seat_row, parse_session_row, parse_user_row,
    parse_webhook_event_row, sql_claim_webhook_event, sql_record_audit_event, sql_record_org_audit,
    sql_save_billing_invoice, sql_save_checkout_session, sql_save_manifest, sql_save_org,
    sql_save_org_billing, sql_save_scoped_token, sql_save_seat, sql_save_session, sql_save_user,
    sql_upsert_catalog_entry,
};
use crate::infrastructure::ledger_chess_sql::{
    parse_chess_match_row, parse_chess_player_rating_row, parse_chess_rating_history_row,
};
use crate::infrastructure::ledger_d1_mirror::UnresolvedMirrorBatch;
use crate::infrastructure::ledger_wal::now_ms_utc;

impl D1Ledger {
    pub(crate) async fn hydrate_from_d1_inner(&self) -> Result<usize, StudioError> {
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
                        if let Some(desc) = parse_telemetry_shard_row(&row) {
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
                        if let Some(rec) = parse_curated_publication_row(&row) {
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
                        if let Some(rec) = parse_glxb_shard_catalog_row(&row) {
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
                        if let Some(state) = parse_creditwatch_state_row(&row) {
                            guard
                                .creditwatch_states
                                .insert(state.provider_id.to_ascii_lowercase(), state);
                            hydrated += 1;
                        }
                    }
                }
                Err(err) => record_err("creditwatch_provider_ratings", err),
            }

            match cw_actions_res {
                Ok(rows) => {
                    for row in rows {
                        if let Some(rec) = parse_creditwatch_action_row(&row) {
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
                        if let Some(rec) = parse_creditwatch_case_row(&row) {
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
                        if let Some(rec) = parse_creditwatch_publication_row(&row) {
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
                        if let Some(rec) = parse_creditwatch_external_evidence_row(&row) {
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
                        if let Some(rec) = parse_user_telemetry_session_row(&row) {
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
                        if let Some(rec) = parse_user_daily_activity_row(&row) {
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
                        if let Some(rec) = parse_user_error_code_row(&row) {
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
                        if let Some(rec) = parse_session_crash_event_row(&row) {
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
}
