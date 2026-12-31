// [LAYER: CORE]
//! Personal session lifecycle stitching, direct diagnostic ingestion, and error-code triage updates.

use std::collections::HashSet;

use chrono::Utc;

use crate::core::studio_service::StudioService;
use crate::core::telemetry::error_extractors::{
    extract_canonical_error_codes, resolve_crash_report,
};
use crate::core::telemetry::kernel::DedupDecision;
use crate::core::telemetry::session_insights::formatting::{
    canonical_session_id_for_event, day_utc_from_ms, enrich_error_code_record,
};
use crate::domain::{
    validate_canonical_error_code, validate_session_diagnostics, validate_zero_pii_event,
    AuthPrincipal, BillingKind, CrashStage, DagAndToolsMetrics, EnrichedErrorCodeDiagnostic,
    ErgonomicsMetrics, ErrorResolutionStatus, ExecutionFlowMetrics, PersonalSessionIngestRequest,
    PrefixStabilityKind, ProviderCreditTelemetry, SafetyAndOutcomeMetrics, SessionCrashEventRecord,
    SessionDiagnosticsTelemetry, SessionLifecycleStatus, StudioError, TelemetryEvent,
    TokenAndCacheMetrics, TurnKind, TurnOutcome, UserDailyActivityRecord, UserErrorCodeRecord,
    UserTelemetrySessionRecord, MAX_SINGLE_EVENT_DURATION_MS, TELEMETRY_SCHEMA_V2,
};
use crate::plumbing::sha256_hex;

/// Gaps longer than 30 minutes between consecutive turns in the same session are treated as idle
/// pauses so wall-clock breaks never inflate active coding time.
const IDLE_GAP_CAP_MS: u64 = 30 * 60 * 1000;
const MAX_TRACKED_SESSIONS_PER_DAY: usize = 512;
const MAX_TRACKED_SESSIONS_PER_ERROR: usize = 256;

impl StudioService {
    /// Attributes a batch of validated `TelemetryEvent`s to a user account + workspace,
    /// stitching session durations, crash locations, daily contribution squares, and error-code
    /// diagnostics durably into `IReleaseLedger`.
    ///
    /// Guarantees:
    /// - Serialized per-account via `StripedLocks<32>` (zero lost updates under concurrency)
    /// - Exact-once per `(account_id, event_id)` via bounded dedup ring (zero double-counting on replay)
    /// - Monotonic timestamp ordering before stitching (immune to out-of-order batch arrivals)
    /// - Exact session & error affected counts without bounded-set overcounting
    pub fn record_user_telemetry_events(
        &self,
        account_id: &str,
        org_id: &str,
        events: &[TelemetryEvent],
    ) {
        if account_id.trim().is_empty() || org_id.trim().is_empty() || events.is_empty() {
            return;
        }

        let _acct_guard = self.account_insights_locks().lock_key(account_id);

        let mut fresh_events: Vec<&TelemetryEvent> = Vec::with_capacity(events.len());
        {
            let mut dedup = self.account_insights_dedup().write();
            for ev in events {
                let dedup_key = format!("{account_id}::{}", ev.event_id);
                if matches!(dedup.insert_or_enrich(&dedup_key, 1), DedupDecision::New) {
                    fresh_events.push(ev);
                }
            }
        }
        if fresh_events.is_empty() {
            return;
        }
        fresh_events.sort_by_key(|ev| ev.timestamp_ms);

        for ev in fresh_events {
            let session_id = canonical_session_id_for_event(ev);
            let day_utc = day_utc_from_ms(ev.timestamp_ms);
            let error_codes = extract_canonical_error_codes(ev);
            let crash_report = resolve_crash_report(ev, &error_codes);
            let harness = if ev.harness.trim().is_empty() {
                "meowacc".to_string()
            } else {
                ev.harness.trim().to_string()
            };
            let turn_tokens = ev
                .tokens
                .prompt_tokens
                .saturating_add(ev.tokens.completion_tokens);
            let is_metered = ev.tokens.billing_kind == BillingKind::Metered;
            let turn_usd = if is_metered {
                ev.tokens
                    .estimated_usd
                    .filter(|u| u.is_finite() && *u >= 0.0)
                    .unwrap_or(0.0)
            } else {
                0.0
            };
            let ci_ok = !ev.safety.ci_gate_ran || ev.safety.ci_gate_passed;
            let verified_shipped = ev.execution.outcome == TurnOutcome::Completed
                && ci_ok
                && !ev.safety.cas_undo_invoked;
            let lines_changed =
                (ev.safety.lines_added as u64).saturating_add(ev.safety.lines_removed as u64);

            // 1. Stitch durable session lifecycle record (monotonic bounds + idle-gap safety).
            let mut session = self
                .ledger()
                .get_user_telemetry_session(account_id, &session_id)
                .unwrap_or_else(|| UserTelemetrySessionRecord {
                    account_id: account_id.to_string(),
                    org_id: org_id.to_string(),
                    session_id: session_id.clone(),
                    harness: harness.clone(),
                    primary_provider: ev.provider.clone(),
                    primary_model: ev.model.clone(),
                    os_family: ev.os_family.clone(),
                    arch: ev.arch.clone(),
                    started_at_ms: ev.diagnostics.session_started_at_ms.unwrap_or_else(|| {
                        ev.timestamp_ms.saturating_sub(ev.execution.duration_ms)
                    }),
                    last_event_at_ms: ev.timestamp_ms,
                    ended_at_ms: ev.diagnostics.session_ended_at_ms,
                    active_duration_ms: 0,
                    wall_duration_ms: 0,
                    llm_wait_ms: 0,
                    tool_exec_ms: 0,
                    approval_wait_ms: 0,
                    turn_count: 0,
                    completed_turns: 0,
                    failed_turns: 0,
                    verified_shipped_turns: 0,
                    prompt_tokens: 0,
                    cached_prompt_tokens: 0,
                    completion_tokens: 0,
                    reasoning_tokens: 0,
                    metered_prompt_tokens: 0,
                    metered_cached_prompt_tokens: 0,
                    metered_tokens: 0,
                    non_metered_tokens: 0,
                    estimated_usd: 0.0,
                    lines_added: 0,
                    lines_removed: 0,
                    files_changed: 0,
                    status: SessionLifecycleStatus::Active,
                    crashed: false,
                    crash_stage: None,
                    crash_component: None,
                    crash_signal: None,
                    crash_error_code: None,
                    crash_at_ms: None,
                    crash_fatal: false,
                    recovered_via: None,
                    error_codes: Vec::new(),
                    recorded_days_utc: Vec::new(),
                    crashed_days_utc: Vec::new(),
                });

            let prev_last_ts = session.last_event_at_ms;
            let prev_active_ms = session.active_duration_ms;
            if let Some(s_start) = ev.diagnostics.session_started_at_ms {
                session.started_at_ms = session.started_at_ms.min(s_start);
            } else {
                session.started_at_ms = session
                    .started_at_ms
                    .min(ev.timestamp_ms.saturating_sub(ev.execution.duration_ms));
            }
            session.last_event_at_ms = session.last_event_at_ms.max(ev.timestamp_ms);
            if let Some(s_end) = ev.diagnostics.session_ended_at_ms {
                session.ended_at_ms = Some(session.ended_at_ms.map_or(s_end, |p| p.max(s_end)));
            }

            // Compute active coding duration cleanly:
            // - Prefer explicit client-reported `session_active_ms` if monotonic
            // - Otherwise add bounded turn execution duration + bounded active inter-turn cadence (<=30m)
            let bounded_turn_ms = ev.execution.duration_ms.min(MAX_SINGLE_EVENT_DURATION_MS);
            if ev.diagnostics.session_active_ms > session.active_duration_ms {
                session.active_duration_ms = ev.diagnostics.session_active_ms;
            } else if session.turn_count == 0 {
                session.active_duration_ms =
                    session.active_duration_ms.saturating_add(bounded_turn_ms);
            } else {
                let gap = ev.timestamp_ms.saturating_sub(prev_last_ts);
                let incremental = if gap > 0 && gap <= IDLE_GAP_CAP_MS {
                    gap.max(bounded_turn_ms)
                } else {
                    bounded_turn_ms
                };
                session.active_duration_ms = session.active_duration_ms.saturating_add(incremental);
            }
            let delta_active_ms = session
                .active_duration_ms
                .saturating_sub(prev_active_ms)
                .max(if prev_active_ms == 0 {
                    bounded_turn_ms
                } else {
                    0
                });

            let effective_end = session.ended_at_ms.unwrap_or(session.last_event_at_ms);
            session.wall_duration_ms = effective_end
                .saturating_sub(session.started_at_ms)
                .max(session.active_duration_ms);

            session.llm_wait_ms = session.llm_wait_ms.saturating_add(ev.execution.llm_wait_ms);
            session.tool_exec_ms = session
                .tool_exec_ms
                .saturating_add(ev.execution.tool_exec_ms);
            session.approval_wait_ms = session
                .approval_wait_ms
                .saturating_add(ev.execution.approval_wait_ms);

            session.turn_count = session.turn_count.saturating_add(1);
            match ev.execution.outcome {
                TurnOutcome::Completed => session.completed_turns += 1,
                TurnOutcome::Failed => session.failed_turns += 1,
                _ => {}
            }
            if verified_shipped {
                session.verified_shipped_turns += 1;
            }

            session.prompt_tokens = session
                .prompt_tokens
                .saturating_add(ev.tokens.prompt_tokens);
            session.cached_prompt_tokens = session
                .cached_prompt_tokens
                .saturating_add(ev.tokens.cached_prompt_tokens);
            session.completion_tokens = session
                .completion_tokens
                .saturating_add(ev.tokens.completion_tokens);
            session.reasoning_tokens = session
                .reasoning_tokens
                .saturating_add(ev.tokens.reasoning_tokens);
            if is_metered {
                session.metered_prompt_tokens = session
                    .metered_prompt_tokens
                    .saturating_add(ev.tokens.prompt_tokens);
                session.metered_cached_prompt_tokens = session
                    .metered_cached_prompt_tokens
                    .saturating_add(ev.tokens.cached_prompt_tokens);
                session.metered_tokens = session.metered_tokens.saturating_add(turn_tokens);
            } else {
                session.non_metered_tokens = session.non_metered_tokens.saturating_add(turn_tokens);
            }
            session.estimated_usd += turn_usd;
            session.lines_added = session
                .lines_added
                .saturating_add(ev.safety.lines_added as u64);
            session.lines_removed = session
                .lines_removed
                .saturating_add(ev.safety.lines_removed as u64);
            session.files_changed = session
                .files_changed
                .saturating_add(ev.safety.files_changed_count as u64);
            session.harness = harness.clone();
            session.primary_provider = ev.provider.clone();
            session.primary_model = ev.model.clone();

            let mut new_errors_for_session: HashSet<String> = HashSet::new();
            for ec in &error_codes {
                if !session.error_codes.contains(&ec.code) {
                    new_errors_for_session.insert(ec.code.clone());
                    if session.error_codes.len() < 64 {
                        session.error_codes.push(ec.code.clone());
                    }
                }
            }

            let is_new_session_for_day = !session.recorded_days_utc.contains(&day_utc);
            if is_new_session_for_day && session.recorded_days_utc.len() < 32 {
                session.recorded_days_utc.push(day_utc.clone());
            }

            let mut recorded_new_crash = false;
            if let Some(ref crash) = crash_report {
                session.crashed = true;
                session.crash_stage = Some(crash.stage);
                if crash.component.is_some() {
                    session.crash_component = crash.component.clone();
                }
                if crash.signal.is_some() {
                    session.crash_signal = crash.signal.clone();
                }
                if crash.error_code.is_some() {
                    session.crash_error_code = crash.error_code.clone();
                }
                session.crash_at_ms = Some(ev.timestamp_ms);
                session.crash_fatal = session.crash_fatal || crash.fatal;
                if crash.recovered_via.is_some() {
                    session.recovered_via = crash.recovered_via.clone();
                }
                session.status = SessionLifecycleStatus::Crashed;
                recorded_new_crash = true;

                let crash_event_id = format!(
                    "cr-{}",
                    &sha256_hex(
                        format!(
                            "{account_id}:{session_id}:{}:{}:{}",
                            ev.event_id,
                            crash.stage.as_str(),
                            ev.timestamp_ms
                        )
                        .as_bytes()
                    )[..20]
                );
                let _ = self
                    .ledger()
                    .record_session_crash_event(SessionCrashEventRecord {
                        crash_event_id,
                        account_id: account_id.to_string(),
                        org_id: org_id.to_string(),
                        session_id: session_id.clone(),
                        occurred_at_ms: ev.timestamp_ms,
                        stage: crash.stage,
                        component: crash.component.clone(),
                        signal: crash.signal.clone(),
                        error_code: crash.error_code.clone(),
                        fatal: crash.fatal,
                        recovered_via: crash.recovered_via.clone(),
                        provider: ev.provider.clone(),
                        model: ev.model.clone(),
                        harness: harness.clone(),
                    });
            } else if ev.diagnostics.session_status != SessionLifecycleStatus::Active {
                if !session.crashed
                    || ev.diagnostics.session_status == SessionLifecycleStatus::Crashed
                {
                    session.status = ev.diagnostics.session_status;
                }
            } else if !session.crashed && ev.execution.outcome == TurnOutcome::Completed {
                session.status = SessionLifecycleStatus::Completed;
            }

            let is_new_crash_for_day =
                recorded_new_crash && !session.crashed_days_utc.contains(&day_utc);
            if is_new_crash_for_day && session.crashed_days_utc.len() < 32 {
                session.crashed_days_utc.push(day_utc.clone());
            }

            let _ = self.ledger().upsert_user_telemetry_session(session);

            // 2. Update daily contribution square rollup (`user_daily_activity`).
            let mut day = self
                .ledger()
                .get_user_daily_activity(account_id, org_id, &day_utc)
                .unwrap_or_else(|| UserDailyActivityRecord {
                    account_id: account_id.to_string(),
                    org_id: org_id.to_string(),
                    day_utc: day_utc.clone(),
                    sessions_count: 0,
                    crashed_sessions_count: 0,
                    turns_count: 0,
                    verified_ships_count: 0,
                    active_time_ms: 0,
                    total_tokens: 0,
                    prompt_tokens: 0,
                    cached_prompt_tokens: 0,
                    completion_tokens: 0,
                    reasoning_tokens: 0,
                    estimated_usd: 0.0,
                    error_events_count: 0,
                    lines_changed: 0,
                    top_model: ev.model.clone(),
                    top_harness: harness.clone(),
                    seen_session_ids: Vec::new(),
                    crashed_session_ids: Vec::new(),
                });

            if is_new_session_for_day {
                if day.seen_session_ids.len() < MAX_TRACKED_SESSIONS_PER_DAY
                    && !day.seen_session_ids.contains(&session_id)
                {
                    day.seen_session_ids.push(session_id.clone());
                }
                day.sessions_count = day.sessions_count.saturating_add(1);
            }
            if is_new_crash_for_day {
                if day.crashed_session_ids.len() < MAX_TRACKED_SESSIONS_PER_DAY
                    && !day.crashed_session_ids.contains(&session_id)
                {
                    day.crashed_session_ids.push(session_id.clone());
                }
                day.crashed_sessions_count = day.crashed_sessions_count.saturating_add(1);
            }

            day.turns_count = day.turns_count.saturating_add(1);
            if verified_shipped {
                day.verified_ships_count = day.verified_ships_count.saturating_add(1);
            }
            day.active_time_ms = day.active_time_ms.saturating_add(delta_active_ms);
            day.total_tokens = day.total_tokens.saturating_add(turn_tokens);
            day.prompt_tokens = day.prompt_tokens.saturating_add(ev.tokens.prompt_tokens);
            day.cached_prompt_tokens = day
                .cached_prompt_tokens
                .saturating_add(ev.tokens.cached_prompt_tokens);
            day.completion_tokens = day
                .completion_tokens
                .saturating_add(ev.tokens.completion_tokens);
            day.reasoning_tokens = day
                .reasoning_tokens
                .saturating_add(ev.tokens.reasoning_tokens);
            day.estimated_usd += turn_usd;
            day.error_events_count = day.error_events_count.saturating_add(
                error_codes
                    .iter()
                    .map(|e| u64::from(e.count.max(1)))
                    .sum::<u64>(),
            );
            day.lines_changed = day.lines_changed.saturating_add(lines_changed);
            day.top_model = ev.model.clone();
            day.top_harness = harness.clone();

            let _ = self.ledger().upsert_user_daily_activity(day);

            // 3. Upsert per-account actionable error-code diagnostics (`user_error_code_diagnostics`).
            for ec in &error_codes {
                let mut rec = self
                    .ledger()
                    .get_user_error_code(account_id, org_id, &ec.code)
                    .unwrap_or_else(|| UserErrorCodeRecord {
                        account_id: account_id.to_string(),
                        org_id: org_id.to_string(),
                        code: ec.code.clone(),
                        source: ec.source,
                        severity: ec.severity,
                        stage: ec.stage,
                        http_status: ec.http_status,
                        exit_code: ec.exit_code,
                        retryable: ec.retryable,
                        occurrences: 0,
                        affected_sessions: 0,
                        crashed_sessions: 0,
                        first_seen_ms: ev.timestamp_ms,
                        last_seen_ms: ev.timestamp_ms,
                        last_session_id: session_id.clone(),
                        last_provider: ev.provider.clone(),
                        last_model: ev.model.clone(),
                        last_harness: harness.clone(),
                        resolution_status: ErrorResolutionStatus::NeedsAttention,
                        resolution_note: None,
                        resolved_at_ms: None,
                        affected_session_ids: Vec::new(),
                    });

                rec.occurrences = rec.occurrences.saturating_add(u64::from(ec.count.max(1)));
                if new_errors_for_session.contains(&ec.code) {
                    if rec.affected_session_ids.len() < MAX_TRACKED_SESSIONS_PER_ERROR
                        && !rec.affected_session_ids.contains(&session_id)
                    {
                        rec.affected_session_ids.push(session_id.clone());
                    }
                    rec.affected_sessions = rec.affected_sessions.saturating_add(1);
                }
                if is_new_crash_for_day {
                    rec.crashed_sessions = rec.crashed_sessions.saturating_add(1);
                }
                if ec.severity.rank() > rec.severity.rank() {
                    rec.severity = ec.severity;
                }
                if rec.http_status.is_none() {
                    rec.http_status = ec.http_status;
                }
                if rec.exit_code.is_none() {
                    rec.exit_code = ec.exit_code;
                }
                if rec.stage == CrashStage::Unknown && ec.stage != CrashStage::Unknown {
                    rec.stage = ec.stage;
                }
                rec.first_seen_ms = rec.first_seen_ms.min(ev.timestamp_ms);
                rec.last_seen_ms = rec.last_seen_ms.max(ev.timestamp_ms);
                rec.last_session_id = session_id.clone();
                rec.last_provider = ev.provider.clone();
                rec.last_model = ev.model.clone();
                rec.last_harness = harness.clone();

                // Regression protection: if a previously resolved error recurs AFTER resolution,
                // automatically reopen it to NeedsAttention so critical regressions are never hidden!
                if rec.resolution_status == ErrorResolutionStatus::Resolved
                    && rec.resolved_at_ms.is_some_and(|r| ev.timestamp_ms > r)
                {
                    rec.resolution_status = ErrorResolutionStatus::NeedsAttention;
                    rec.resolved_at_ms = None;
                }

                let _ = self.ledger().upsert_user_error_code(rec);
            }
        }
    }

    /// Converts a direct personal session diagnostic payload (`POST /api/account/insights/sessions/ingest`)
    /// into a zero-PII validated `TelemetryEvent`, ingests it into `TelemetryKernel`, and attributes it
    /// to the caller's personal insights ledger.
    pub fn ingest_personal_session_diagnostic(
        &self,
        principal: &AuthPrincipal,
        req: PersonalSessionIngestRequest,
    ) -> Result<TelemetryEvent, StudioError> {
        let now_ms = Utc::now().timestamp_millis().max(1) as u64;
        let ts_ms = req.timestamp_ms.filter(|&t| t > 0).unwrap_or(now_ms);
        let session_id = req.session_id.trim();
        if session_id.is_empty() || session_id.len() > 64 {
            return Err(StudioError::BadRequest(
                "sessionId must be 1..=64 characters".to_string(),
            ));
        }

        let harness = if req.harness.trim().is_empty() {
            "meowacc".to_string()
        } else {
            req.harness.trim().to_string()
        };
        let billing_kind = if req.estimated_usd.is_some() {
            BillingKind::Metered
        } else {
            BillingKind::Subscription
        };
        let outcome =
            if req.session_status == SessionLifecycleStatus::Crashed || req.crash.is_some() {
                TurnOutcome::Failed
            } else if req.session_status == SessionLifecycleStatus::Aborted {
                TurnOutcome::Cancelled
            } else {
                TurnOutcome::Completed
            };

        let diagnostics = SessionDiagnosticsTelemetry {
            session_started_at_ms: req.session_started_at_ms,
            session_ended_at_ms: req.session_ended_at_ms,
            session_active_ms: req.active_duration_ms,
            session_idle_ms: 0,
            session_status: if req.crash.is_some() {
                SessionLifecycleStatus::Crashed
            } else {
                req.session_status
            },
            crash: req.crash,
            error_codes: req.error_codes,
        };
        validate_session_diagnostics(&diagnostics)?;

        let turn_duration_ms = req
            .active_duration_ms
            .min(MAX_SINGLE_EVENT_DURATION_MS)
            .max(req.llm_wait_ms.saturating_add(req.tool_exec_ms));

        let event_id = format!(
            "ps-{}",
            &sha256_hex(
                format!(
                    "{}:{}:{}:{}:{}",
                    principal.account_id,
                    session_id,
                    ts_ms,
                    req.prompt_tokens,
                    req.completion_tokens
                )
                .as_bytes()
            )[..24]
        );
        let turn_id = format!("turn-{}", &event_id[3..15]);

        let mut ev = TelemetryEvent {
            schema: TELEMETRY_SCHEMA_V2.to_string(),
            event_id,
            turn_id,
            frame_index: 1,
            timestamp_ms: ts_ms,
            provider: req.provider.trim().to_string(),
            model: req.model.trim().to_string(),
            harness,
            harness_version: "16.4.9".to_string(),
            classification_source: "account_insights_api".to_string(),
            provider_inference_source: "explicit_provider".to_string(),
            runtime_version: "heav3ns-micro".to_string(),
            app_version: "16.4.9".to_string(),
            arch: std::env::consts::ARCH.to_string(),
            os_family: std::env::consts::OS.to_string(),
            client_install_hash: format!(
                "acct-{}",
                &sha256_hex(principal.account_id.as_bytes())[..16]
            ),
            session_hash: session_id.to_string(),
            privacy_class: "structural_only".to_string(),
            execution: ExecutionFlowMetrics {
                outcome,
                turn_kind: TurnKind::Interactive,
                duration_ms: turn_duration_ms,
                ttft_ms: None,
                llm_rounds: 1,
                llm_wait_ms: req.llm_wait_ms,
                tool_exec_ms: req.tool_exec_ms,
                cas_ms: 0,
                approval_wait_ms: req.approval_wait_ms,
                ..Default::default()
            },
            dag: DagAndToolsMetrics::default(),
            tokens: TokenAndCacheMetrics {
                prompt_tokens: req.prompt_tokens,
                cached_prompt_tokens: req.cached_prompt_tokens.min(req.prompt_tokens),
                cache_creation_tokens: 0,
                completion_tokens: req.completion_tokens,
                reasoning_tokens: req.reasoning_tokens,
                tokens_exact: true,
                billing_kind,
                estimated_usd: if billing_kind == BillingKind::Metered {
                    req.estimated_usd
                } else {
                    None
                },
                prefix_status: PrefixStabilityKind::Stable,
                compaction_triggered: false,
                compaction_input_tokens: 0,
                compaction_output_tokens: 0,
            },
            ergonomics: ErgonomicsMetrics::default(),
            safety: SafetyAndOutcomeMetrics {
                files_changed_count: req.files_changed_count,
                lines_added: req.lines_added,
                lines_removed: req.lines_removed,
                ci_gate_ran: req.ci_gate_ran,
                ci_gate_passed: req.ci_gate_passed,
                ..Default::default()
            },
            provider_credit: ProviderCreditTelemetry::default(),
            diagnostics,
        };

        validate_zero_pii_event(&ev)?;
        let resolved = self
            .telemetry()
            .provider_factory()
            .resolve_model(&ev.provider, &ev.model);
        ev.provider = resolved.provider_id;
        ev.model = resolved.model_id;

        let (_report, accepted_events) = self.telemetry().ingest_batch_detailed(vec![ev.clone()]);
        if !accepted_events.is_empty() {
            self.record_user_telemetry_events(
                &principal.account_id,
                &principal.active_org_id,
                &accepted_events,
            );
        }
        Ok(ev)
    }

    /// Updates the user's triage status (`needs_attention` | `acknowledged` | `resolved`) for an error code.
    pub fn update_personal_error_code_status(
        &self,
        principal: &AuthPrincipal,
        raw_code: &str,
        raw_status: &str,
        note: Option<String>,
    ) -> Result<EnrichedErrorCodeDiagnostic, StudioError> {
        let code = validate_canonical_error_code("code", raw_code)?;
        let status = ErrorResolutionStatus::from_token(raw_status).ok_or_else(|| {
            StudioError::BadRequest(
                "status must be 'needs_attention', 'acknowledged', or 'resolved'".to_string(),
            )
        })?;
        let clean_note = note.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
        if let Some(ref n) = clean_note {
            if n.len() > 240 || n.contains('\0') {
                return Err(StudioError::BadRequest(
                    "resolution_note must be at most 240 characters".to_string(),
                ));
            }
        }
        let now_ms = Utc::now().timestamp_millis().max(1) as u64;
        let resolved_at_ms = match status {
            ErrorResolutionStatus::Resolved => Some(now_ms),
            ErrorResolutionStatus::NeedsAttention | ErrorResolutionStatus::Acknowledged => None,
        };

        let updated = self
            .ledger()
            .update_user_error_code_status(
                &principal.account_id,
                &principal.active_org_id,
                &code,
                status,
                clean_note,
                resolved_at_ms,
            )?
            .ok_or_else(|| {
                StudioError::NotFound(format!(
                    "error code '{code}' was not found for this account"
                ))
            })?;

        Ok(enrich_error_code_record(updated))
    }
}
