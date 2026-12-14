// [LAYER: CORE]
//! Personal session lifecycle stitching, crash forensics, error-code triage,
//! GitHub-inspired contribution square calendar computation, and plain-English
//! pedagogical insights engine (`meowacc.account.insights/v1`).

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Datelike, Duration, NaiveDate, TimeZone, Utc};

use crate::core::telemetry_kernel::DedupDecision;
use crate::core::StudioService;
use crate::domain::{
    explain_error_code, validate_canonical_error_code, validate_session_diagnostics,
    validate_zero_pii_event, AccountInsightsKpis, AccountInsightsQuery, AccountInsightsResponse,
    AuthPrincipal, BillingKind, ContributionCalendar, ContributionDayCell, CrashLocationBreakdown,
    CrashStage, DagAndToolsMetrics, DurationBucket, EnrichedErrorCodeDiagnostic, ErgonomicsMetrics,
    ErrorCodeSource, ErrorResolutionStatus, ErrorSeverity, ExecutionFlowMetrics,
    InsightsHealthGrade, PersonalHarnessUsage, PersonalModelUsage, PersonalSessionIngestRequest,
    PlainEnglishInsight, PrefixStabilityKind, ProviderCreditTelemetry, SafetyAndOutcomeMetrics,
    SessionCrashEventRecord, SessionCrashReport, SessionDiagnosticsTelemetry,
    SessionLifecycleStatus, SessionTimelineEntry, StudioError, TelemetryErrorCode, TelemetryEvent,
    TokenAndCacheMetrics, TurnKind, TurnOutcome, UserDailyActivityRecord, UserErrorCodeRecord,
    UserTelemetrySessionRecord, MAX_SINGLE_EVENT_DURATION_MS, PERSONAL_INSIGHTS_SCHEMA_V1,
    TELEMETRY_SCHEMA_V2,
};
use crate::plumbing::sha256_hex;

/// Gaps longer than 30 minutes between consecutive turns in the same session are treated as idle
/// pauses so wall-clock breaks never inflate active coding time.
const IDLE_GAP_CAP_MS: u64 = 30 * 60 * 1000;
const MAX_TRACKED_SESSIONS_PER_DAY: usize = 512;
const MAX_TRACKED_SESSIONS_PER_ERROR: usize = 256;

fn push_error_code(merged: &mut BTreeMap<String, TelemetryErrorCode>, item: TelemetryErrorCode) {
    let key = item.code.trim().to_ascii_uppercase();
    if key.is_empty() {
        return;
    }
    merged
        .entry(key.clone())
        .and_modify(|existing| {
            existing.count = existing.count.saturating_add(item.count.max(1));
            if item.severity.rank() > existing.severity.rank() {
                existing.severity = item.severity;
            }
            if existing.http_status.is_none() {
                existing.http_status = item.http_status;
            }
            if existing.exit_code.is_none() {
                existing.exit_code = item.exit_code;
            }
            if existing.stage == CrashStage::Unknown && item.stage != CrashStage::Unknown {
                existing.stage = item.stage;
            }
        })
        .or_insert_with(|| TelemetryErrorCode {
            code: key,
            count: item.count.max(1),
            ..item
        });
}

/// Synthesizes structured zero-PII error codes from both explicit Pillar 8 `diagnostics.error_codes`
/// and implicit runtime signals (`provider_credit`, `safety`, `tokens.prefix_status`, `outcome`).
pub fn extract_canonical_error_codes(ev: &TelemetryEvent) -> Vec<TelemetryErrorCode> {
    let mut merged: BTreeMap<String, TelemetryErrorCode> = BTreeMap::new();

    for ec in &ev.diagnostics.error_codes {
        let mut norm = ec.clone();
        norm.code = ec.code.trim().to_ascii_uppercase();
        let knowledge = explain_error_code(&norm.code);
        if norm.source == ErrorCodeSource::Unknown {
            norm.source = knowledge.default_source;
        }
        if norm.stage == CrashStage::Unknown {
            norm.stage = knowledge.default_stage;
        }
        push_error_code(&mut merged, norm);
    }

    if let Some(ref crash) = ev.diagnostics.crash {
        if let Some(ref ec) = crash.error_code {
            let norm = ec.trim().to_ascii_uppercase();
            if !norm.is_empty() && !merged.contains_key(&norm) {
                let k = explain_error_code(&norm);
                push_error_code(
                    &mut merged,
                    TelemetryErrorCode {
                        code: norm,
                        source: k.default_source,
                        severity: if crash.fatal {
                            ErrorSeverity::Critical
                        } else {
                            k.default_severity
                        },
                        stage: if crash.stage != CrashStage::Unknown {
                            crash.stage
                        } else {
                            k.default_stage
                        },
                        http_status: ev.provider_credit.last_http_status,
                        exit_code: None,
                        retryable: k.default_retryable,
                        count: 1,
                    },
                );
            }
        }
    }

    let pc = &ev.provider_credit;
    if pc.rate_limit_hits > 0 && !merged.contains_key("HTTP_429") {
        push_error_code(
            &mut merged,
            TelemetryErrorCode {
                code: "HTTP_429".to_string(),
                source: ErrorCodeSource::Provider,
                severity: ErrorSeverity::Medium,
                stage: CrashStage::ProviderTransport,
                http_status: Some(429),
                exit_code: None,
                retryable: true,
                count: pc.rate_limit_hits.min(u32::MAX as usize) as u32,
            },
        );
    }
    if pc.server_error_hits > 0 {
        let code = match pc.last_http_status {
            Some(s @ 500..=599) => format!("HTTP_{s}"),
            _ => "HTTP_5XX".to_string(),
        };
        if !merged.contains_key(&code) {
            push_error_code(
                &mut merged,
                TelemetryErrorCode {
                    code,
                    source: ErrorCodeSource::Provider,
                    severity: ErrorSeverity::High,
                    stage: CrashStage::ProviderTransport,
                    http_status: pc.last_http_status.filter(|s| (500..=599).contains(s)),
                    exit_code: None,
                    retryable: true,
                    count: pc.server_error_hits.min(u32::MAX as usize) as u32,
                },
            );
        }
    }
    if pc.timeout_hits > 0 && !merged.contains_key("ERR_TIMEOUT") {
        push_error_code(
            &mut merged,
            TelemetryErrorCode {
                code: "ERR_TIMEOUT".to_string(),
                source: ErrorCodeSource::Transport,
                severity: ErrorSeverity::High,
                stage: CrashStage::ProviderTransport,
                http_status: None,
                exit_code: None,
                retryable: true,
                count: pc.timeout_hits.min(u32::MAX as usize) as u32,
            },
        );
    }
    if pc.network_error_hits > 0 && !merged.contains_key("ERR_NETWORK") {
        push_error_code(
            &mut merged,
            TelemetryErrorCode {
                code: "ERR_NETWORK".to_string(),
                source: ErrorCodeSource::Transport,
                severity: ErrorSeverity::Medium,
                stage: CrashStage::StreamDecode,
                http_status: None,
                exit_code: None,
                retryable: true,
                count: pc.network_error_hits.min(u32::MAX as usize) as u32,
            },
        );
    }
    if pc.budget_error_hits > 0 && !merged.contains_key("HTTP_402_BUDGET") {
        push_error_code(
            &mut merged,
            TelemetryErrorCode {
                code: "HTTP_402_BUDGET".to_string(),
                source: ErrorCodeSource::Provider,
                severity: ErrorSeverity::Critical,
                stage: CrashStage::ProviderTransport,
                http_status: Some(402),
                exit_code: None,
                retryable: false,
                count: pc.budget_error_hits.min(u32::MAX as usize) as u32,
            },
        );
    }
    if pc.contract_error_hits > 0 && !merged.contains_key("HTTP_400_CONTRACT") {
        push_error_code(
            &mut merged,
            TelemetryErrorCode {
                code: "HTTP_400_CONTRACT".to_string(),
                source: ErrorCodeSource::Provider,
                severity: ErrorSeverity::High,
                stage: CrashStage::PromptAssembly,
                http_status: pc.last_http_status.filter(|&s| s == 400 || s == 422),
                exit_code: None,
                retryable: false,
                count: pc.contract_error_hits.min(u32::MAX as usize) as u32,
            },
        );
    }
    if pc.auth_error_hits > 0 && !merged.contains_key("HTTP_401") {
        push_error_code(
            &mut merged,
            TelemetryErrorCode {
                code: "HTTP_401".to_string(),
                source: ErrorCodeSource::Auth,
                severity: ErrorSeverity::Critical,
                stage: CrashStage::AuthHandshake,
                http_status: Some(401),
                exit_code: None,
                retryable: false,
                count: pc.auth_error_hits.min(u32::MAX as usize) as u32,
            },
        );
    }

    if ev.safety.ci_gate_ran && !ev.safety.ci_gate_passed && !merged.contains_key("CI_GATE_BLOCKED")
    {
        push_error_code(
            &mut merged,
            TelemetryErrorCode {
                code: "CI_GATE_BLOCKED".to_string(),
                source: ErrorCodeSource::CiGate,
                severity: ErrorSeverity::High,
                stage: CrashStage::CiGate,
                http_status: None,
                exit_code: None,
                retryable: true,
                count: ev.safety.ci_gate_blocking_count.max(1) as u32,
            },
        );
    }
    if ev.safety.commands_failed > 0 && !merged.contains_key("TOOL_CMD_FAILED") {
        push_error_code(
            &mut merged,
            TelemetryErrorCode {
                code: "TOOL_CMD_FAILED".to_string(),
                source: ErrorCodeSource::Tool,
                severity: ErrorSeverity::Medium,
                stage: CrashStage::ToolExecution,
                http_status: None,
                exit_code: Some(1),
                retryable: true,
                count: ev.safety.commands_failed.min(u32::MAX as usize) as u32,
            },
        );
    }
    if ev.tokens.prefix_status == PrefixStabilityKind::Drift
        && !merged.contains_key("KV_PREFIX_DRIFT")
    {
        push_error_code(
            &mut merged,
            TelemetryErrorCode {
                code: "KV_PREFIX_DRIFT".to_string(),
                source: ErrorCodeSource::Runtime,
                severity: ErrorSeverity::Low,
                stage: CrashStage::PromptAssembly,
                http_status: None,
                exit_code: None,
                retryable: true,
                count: 1,
            },
        );
    }
    if ev.execution.outcome == TurnOutcome::Failed && merged.is_empty() {
        push_error_code(
            &mut merged,
            TelemetryErrorCode {
                code: "TURN_EXEC_FAILED".to_string(),
                source: ErrorCodeSource::Runtime,
                severity: ErrorSeverity::High,
                stage: infer_crash_stage_from_event(ev),
                http_status: pc.last_http_status,
                exit_code: None,
                retryable: true,
                count: 1,
            },
        );
    }

    merged.into_values().collect()
}

/// Infers the most accurate zero-PII crash stage when an event crashed or failed without an
/// explicit `diagnostics.crash` payload.
pub fn infer_crash_stage_from_event(ev: &TelemetryEvent) -> CrashStage {
    if let Some(ref c) = ev.diagnostics.crash {
        if c.stage != CrashStage::Unknown {
            return c.stage;
        }
    }
    if ev.provider_credit.auth_error_hits > 0 {
        return CrashStage::AuthHandshake;
    }
    if ev.provider_credit.network_error_hits > 0 {
        return CrashStage::StreamDecode;
    }
    if ev.provider_credit.rate_limit_hits > 0
        || ev.provider_credit.server_error_hits > 0
        || ev.provider_credit.timeout_hits > 0
        || ev.provider_credit.budget_error_hits > 0
    {
        return CrashStage::ProviderTransport;
    }
    if ev.provider_credit.contract_error_hits > 0 {
        return CrashStage::PromptAssembly;
    }
    if ev.safety.ci_gate_ran && !ev.safety.ci_gate_passed {
        return CrashStage::CiGate;
    }
    if ev.safety.commands_failed > 0 {
        return CrashStage::SandboxRuntime;
    }
    if ev.dag.tool_summaries.iter().any(|t| t.calls > t.successes) {
        return CrashStage::ToolExecution;
    }
    if ev.tokens.compaction_triggered {
        return CrashStage::Compaction;
    }
    if ev.safety.cas_undo_invoked {
        return CrashStage::CasCheckpoint;
    }
    CrashStage::Unknown
}

/// Determines whether a telemetry event signals a session crash, and returns the resolved report.
pub fn resolve_crash_report(
    ev: &TelemetryEvent,
    error_codes: &[TelemetryErrorCode],
) -> Option<SessionCrashReport> {
    if let Some(ref explicit) = ev.diagnostics.crash {
        let mut rep = explicit.clone();
        if rep.stage == CrashStage::Unknown {
            rep.stage = infer_crash_stage_from_event(ev);
        }
        if rep.error_code.is_none() {
            rep.error_code = error_codes.first().map(|e| e.code.clone());
        }
        return Some(rep);
    }

    let is_crashed = ev.diagnostics.session_status == SessionLifecycleStatus::Crashed
        || (ev.execution.outcome == TurnOutcome::Failed
            && (ev.provider_credit.server_error_hits > 0
                || ev.provider_credit.timeout_hits > 0
                || ev.provider_credit.network_error_hits > 0
                || ev.provider_credit.auth_error_hits > 0
                || ev.provider_credit.budget_error_hits > 0
                || ev.safety.commands_failed > 0
                || (ev.safety.ci_gate_ran && !ev.safety.ci_gate_passed)
                || ev.dag.tool_summaries.iter().any(|t| t.calls > t.successes)));

    if !is_crashed {
        return None;
    }

    let stage = infer_crash_stage_from_event(ev);
    let failing_tool = ev
        .dag
        .tool_summaries
        .iter()
        .find(|t| t.calls > t.successes)
        .map(|t| t.name.clone());
    let recovered_via = if ev.safety.cas_undo_invoked {
        Some("cas_undo".to_string())
    } else if ev.provider_credit.provider_failover_triggered {
        Some("provider_failover".to_string())
    } else if ev.provider_credit.fallback_model_triggered {
        Some("model_fallback".to_string())
    } else {
        None
    };

    Some(SessionCrashReport {
        stage,
        component: failing_tool,
        signal: ev.provider_credit.last_error_category.clone(),
        error_code: error_codes.first().map(|e| e.code.clone()),
        fatal: ev.diagnostics.session_status == SessionLifecycleStatus::Crashed
            || recovered_via.is_none(),
        recovered_via,
    })
}

fn day_utc_from_ms(ts_ms: u64) -> String {
    let secs = (ts_ms / 1000) as i64;
    Utc.timestamp_opt(secs, 0)
        .single()
        .unwrap_or_else(Utc::now)
        .format("%Y-%m-%d")
        .to_string()
}

fn canonical_session_id_for_event(ev: &TelemetryEvent) -> String {
    let trimmed = ev.session_hash.trim();
    if !trimmed.is_empty() {
        trimmed.chars().take(64).collect()
    } else {
        let day = day_utc_from_ms(ev.timestamp_ms);
        let harness = if ev.harness.trim().is_empty() {
            "meowacc"
        } else {
            ev.harness.trim()
        };
        format!(
            "sess-{}",
            &sha256_hex(format!("{harness}:{}:{day}", ev.client_install_hash).as_bytes())[..16]
        )
    }
}

fn format_duration_plain(ms: u64) -> String {
    let total_secs = ms / 1000;
    if total_secs < 60 {
        return format!("{total_secs}s");
    }
    let mins = total_secs / 60;
    let rem_secs = total_secs % 60;
    if mins < 60 {
        return if rem_secs > 0 {
            format!("{mins}m {rem_secs}s")
        } else {
            format!("{mins}m")
        };
    }
    let hrs = mins / 60;
    let rem_mins = mins % 60;
    if rem_mins > 0 {
        format!("{hrs}h {rem_mins}m")
    } else {
        format!("{hrs}h")
    }
}

fn format_tokens_plain(tokens: u64) -> String {
    if tokens >= 1_000_000_000 {
        format!("{:.2}B", tokens as f64 / 1_000_000_000.0)
    } else if tokens >= 1_000_000 {
        format!("{:.2}M", tokens as f64 / 1_000_000.0)
    } else if tokens >= 1_000 {
        format!("{:.1}K", tokens as f64 / 1_000.0)
    } else {
        tokens.to_string()
    }
}

/// Computes a 0..=4 intensity bucket using quartile thresholds over non-zero values
/// (same perceptual scaling principle as GitHub's contribution graph, guarded against 0/outliers).
fn intensity_level(value: u64, thresholds: [u64; 4]) -> u8 {
    if value == 0 {
        return 0;
    }
    if value >= thresholds[3] {
        4
    } else if value >= thresholds[2] {
        3
    } else if value >= thresholds[1] {
        2
    } else {
        1
    }
}

fn compute_quartile_thresholds(values: &[u64]) -> [u64; 4] {
    let mut nz: Vec<u64> = values.iter().copied().filter(|&v| v > 0).collect();
    if nz.is_empty() {
        return [1, 2, 3, 4];
    }
    nz.sort_unstable();
    let pick = |pct: f64| -> u64 {
        let idx = ((nz.len() - 1) as f64 * pct).round() as usize;
        nz[idx.min(nz.len() - 1)].max(1)
    };
    let q1 = pick(0.25);
    let q2 = pick(0.50).max(q1);
    let q3 = pick(0.75).max(q2);
    let q4 = pick(0.92).max(q3);
    [q1, q2, q3, q4]
}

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

    /// Builds the complete personalized analytics, GitHub-inspired contribution squares,
    /// crash location forensics, and actionable error-code triage dashboard (`meowacc.account.insights/v1`).
    ///
    /// Enforces fail-closed RBAC: `scope=workspace` requires the `ops:read` permission on the active workspace.
    pub fn build_account_insights(
        &self,
        principal: &AuthPrincipal,
        query: &AccountInsightsQuery,
    ) -> Result<AccountInsightsResponse, StudioError> {
        let now = Utc::now();
        let now_ms = now.timestamp_millis().max(1) as u64;
        let window_days = query.days.unwrap_or(365).clamp(7, 365);
        let scope = match query
            .scope
            .as_deref()
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("workspace") => {
                self.authorize_org_principal(&principal.active_org_id, principal, "ops:read")?;
                "workspace"
            }
            _ => "personal",
        };

        let account_filter = if scope == "workspace" {
            None
        } else {
            Some(principal.account_id.as_str())
        };
        let org_filter = Some(principal.active_org_id.as_str());

        let today = now.date_naive();
        let from_date = today - Duration::days(i64::from(window_days) - 1);
        let from_ms = from_date
            .and_hms_opt(0, 0, 0)
            .map(|dt| dt.and_utc().timestamp_millis().max(0) as u64)
            .unwrap_or(0);

        let all_sessions =
            self.ledger()
                .list_user_telemetry_sessions(account_filter, org_filter, 2000);
        let window_sessions: Vec<UserTelemetrySessionRecord> = all_sessions
            .into_iter()
            .filter(|s| s.last_event_at_ms >= from_ms)
            .collect();

        let all_days = self
            .ledger()
            .list_user_daily_activity(account_filter, org_filter);
        let mut day_map: HashMap<String, UserDailyActivityRecord> = HashMap::new();
        for d in all_days {
            if let Ok(parsed) = NaiveDate::parse_from_str(&d.day_utc, "%Y-%m-%d") {
                if parsed < from_date || parsed > today {
                    continue;
                }
            }
            day_map
                .entry(d.day_utc.clone())
                .and_modify(|existing| {
                    existing.sessions_count =
                        existing.sessions_count.saturating_add(d.sessions_count);
                    existing.crashed_sessions_count = existing
                        .crashed_sessions_count
                        .saturating_add(d.crashed_sessions_count);
                    existing.turns_count = existing.turns_count.saturating_add(d.turns_count);
                    existing.verified_ships_count = existing
                        .verified_ships_count
                        .saturating_add(d.verified_ships_count);
                    existing.active_time_ms =
                        existing.active_time_ms.saturating_add(d.active_time_ms);
                    existing.total_tokens = existing.total_tokens.saturating_add(d.total_tokens);
                    existing.prompt_tokens = existing.prompt_tokens.saturating_add(d.prompt_tokens);
                    existing.cached_prompt_tokens = existing
                        .cached_prompt_tokens
                        .saturating_add(d.cached_prompt_tokens);
                    existing.completion_tokens = existing
                        .completion_tokens
                        .saturating_add(d.completion_tokens);
                    existing.reasoning_tokens =
                        existing.reasoning_tokens.saturating_add(d.reasoning_tokens);
                    existing.estimated_usd += d.estimated_usd;
                    existing.error_events_count = existing
                        .error_events_count
                        .saturating_add(d.error_events_count);
                    existing.lines_changed = existing.lines_changed.saturating_add(d.lines_changed);
                    if existing.top_model.is_empty() && !d.top_model.is_empty() {
                        existing.top_model = d.top_model.clone();
                    }
                    if existing.top_harness.is_empty() && !d.top_harness.is_empty() {
                        existing.top_harness = d.top_harness.clone();
                    }
                })
                .or_insert(d);
        }

        // Merge error codes (aggregating across accounts when scope=workspace)
        let raw_errors = self
            .ledger()
            .list_user_error_codes(account_filter, org_filter);
        let mut merged_errors: HashMap<String, UserErrorCodeRecord> = HashMap::new();
        for err in raw_errors {
            merged_errors
                .entry(err.code.clone())
                .and_modify(|existing| {
                    existing.occurrences = existing.occurrences.saturating_add(err.occurrences);
                    existing.affected_sessions = existing
                        .affected_sessions
                        .saturating_add(err.affected_sessions);
                    existing.crashed_sessions = existing
                        .crashed_sessions
                        .saturating_add(err.crashed_sessions);
                    existing.first_seen_ms = existing.first_seen_ms.min(err.first_seen_ms);
                    if err.last_seen_ms > existing.last_seen_ms {
                        existing.last_seen_ms = err.last_seen_ms;
                        existing.last_session_id = err.last_session_id.clone();
                        existing.last_provider = err.last_provider.clone();
                        existing.last_model = err.last_model.clone();
                        existing.last_harness = err.last_harness.clone();
                    }
                    if err.severity.rank() > existing.severity.rank() {
                        existing.severity = err.severity;
                    }
                    if err.resolution_status == ErrorResolutionStatus::NeedsAttention {
                        existing.resolution_status = ErrorResolutionStatus::NeedsAttention;
                    }
                })
                .or_insert(err);
        }

        let mut enriched_errors: Vec<EnrichedErrorCodeDiagnostic> = merged_errors
            .into_values()
            .map(enrich_error_code_record)
            .collect();
        enriched_errors.sort_by(|a, b| {
            let status_ord = |s: ErrorResolutionStatus| match s {
                ErrorResolutionStatus::NeedsAttention => 0u8,
                ErrorResolutionStatus::Acknowledged => 1u8,
                ErrorResolutionStatus::Resolved => 2u8,
            };
            status_ord(a.resolution_status)
                .cmp(&status_ord(b.resolution_status))
                .then(b.severity.rank().cmp(&a.severity.rank()))
                .then(b.occurrences.cmp(&a.occurrences))
                .then(b.last_seen_ms.cmp(&a.last_seen_ms))
        });

        let crashes = self
            .ledger()
            .list_session_crash_events(account_filter, org_filter, 2000)
            .into_iter()
            .filter(|c| c.occurred_at_ms >= from_ms)
            .collect::<Vec<_>>();

        // Build full calendar days array + quantile intensity ramps.
        let mut raw_day_rows: Vec<(NaiveDate, Option<&UserDailyActivityRecord>)> =
            Vec::with_capacity(window_days as usize);
        for offset in 0..i64::from(window_days) {
            let d = from_date + Duration::days(offset);
            let key = d.format("%Y-%m-%d").to_string();
            raw_day_rows.push((d, day_map.get(&key)));
        }

        let activity_vals: Vec<u64> = raw_day_rows
            .iter()
            .map(|(_, rec)| {
                rec.map_or(0, |r| {
                    r.turns_count
                        .saturating_add(r.sessions_count.saturating_mul(2))
                })
            })
            .collect();
        let token_vals: Vec<u64> = raw_day_rows
            .iter()
            .map(|(_, rec)| rec.map_or(0, |r| r.total_tokens))
            .collect();
        let time_vals: Vec<u64> = raw_day_rows
            .iter()
            .map(|(_, rec)| rec.map_or(0, |r| r.active_time_ms))
            .collect();
        let error_vals: Vec<u64> = raw_day_rows
            .iter()
            .map(|(_, rec)| {
                rec.map_or(0, |r| {
                    r.error_events_count
                        .saturating_add(r.crashed_sessions_count.saturating_mul(3))
                })
            })
            .collect();

        let act_thresh = compute_quartile_thresholds(&activity_vals);
        let tok_thresh = compute_quartile_thresholds(&token_vals);
        let time_thresh = compute_quartile_thresholds(&time_vals);
        let err_thresh = compute_quartile_thresholds(&error_vals);

        let mut calendar_days = Vec::with_capacity(raw_day_rows.len());
        let mut active_days = 0usize;
        let mut max_day_tokens = 0u64;
        let mut max_day_time_ms = 0u64;
        let mut max_day_sessions = 0u64;
        let mut weekday_time = [0u64; 7];
        let mut longest_streak = 0u32;
        let mut running_streak = 0u32;

        for (d, rec_opt) in raw_day_rows {
            let weekday = d.weekday().num_days_from_sunday() as u8;
            let day_utc = d.format("%Y-%m-%d").to_string();
            let (
                sessions,
                crashed_sessions,
                turns,
                verified_ships,
                active_time_ms,
                total_tokens,
                cached_prompt_tokens,
                estimated_usd,
                error_count,
                lines_changed,
                top_model,
                top_harness,
            ) = match rec_opt {
                Some(r) => (
                    r.sessions_count,
                    r.crashed_sessions_count,
                    r.turns_count,
                    r.verified_ships_count,
                    r.active_time_ms,
                    r.total_tokens,
                    r.cached_prompt_tokens,
                    r.estimated_usd,
                    r.error_events_count,
                    r.lines_changed,
                    r.top_model.clone(),
                    r.top_harness.clone(),
                ),
                None => (0, 0, 0, 0, 0, 0, 0, 0.0, 0, 0, String::new(), String::new()),
            };

            let is_active = sessions > 0 || turns > 0 || total_tokens > 0;
            if is_active {
                active_days += 1;
                running_streak = running_streak.saturating_add(1);
                longest_streak = longest_streak.max(running_streak);
                weekday_time[weekday as usize] = weekday_time[weekday as usize]
                    .saturating_add(active_time_ms.max(turns.saturating_mul(1000)));
            } else {
                running_streak = 0;
            }
            max_day_tokens = max_day_tokens.max(total_tokens);
            max_day_time_ms = max_day_time_ms.max(active_time_ms);
            max_day_sessions = max_day_sessions.max(sessions);

            let act_score = turns.saturating_add(sessions.saturating_mul(2));
            let err_score = error_count.saturating_add(crashed_sessions.saturating_mul(3));

            calendar_days.push(ContributionDayCell {
                day_utc,
                weekday,
                sessions,
                crashed_sessions,
                turns,
                verified_ships,
                active_time_ms,
                total_tokens,
                cached_prompt_tokens,
                estimated_usd: (estimated_usd * 10_000.0).round() / 10_000.0,
                error_count,
                lines_changed,
                activity_level: intensity_level(act_score, act_thresh),
                tokens_level: intensity_level(total_tokens, tok_thresh),
                time_level: intensity_level(active_time_ms, time_thresh),
                error_level: intensity_level(err_score, err_thresh),
                has_crash: crashed_sessions > 0,
                top_model,
                top_harness,
            });
        }

        // Current streak: count backwards from today (allowing today to be 0 if yesterday was active).
        let mut current_streak = 0u32;
        if let Some(last) = calendar_days.last() {
            let start_idx = if last.sessions > 0 || last.turns > 0 {
                calendar_days.len()
            } else {
                calendar_days.len().saturating_sub(1)
            };
            for cell in calendar_days[..start_idx].iter().rev() {
                if cell.sessions > 0 || cell.turns > 0 {
                    current_streak = current_streak.saturating_add(1);
                } else {
                    break;
                }
            }
        }

        let weekday_names = [
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
        ];
        let peak_weekday_idx = weekday_time
            .iter()
            .enumerate()
            .max_by_key(|(_, &v)| v)
            .filter(|(_, &v)| v > 0)
            .map(|(i, _)| i);
        let peak_weekday = peak_weekday_idx
            .map(|i| weekday_names[i].to_string())
            .unwrap_or_else(|| "—".to_string());

        // Aggregate KPIs, duration buckets, model breakdown, and harness breakdown from sessions.
        let total_sessions = window_sessions.len() as u64;
        let crashed_sessions = window_sessions.iter().filter(|s| s.crashed).count() as u64;
        let completed_sessions = window_sessions
            .iter()
            .filter(|s| !s.crashed && s.status != SessionLifecycleStatus::Aborted)
            .count() as u64;
        let active_time_ms: u64 = window_sessions.iter().map(|s| s.active_duration_ms).sum();
        let avg_session_ms = if total_sessions > 0 {
            active_time_ms / total_sessions
        } else {
            0
        };
        let longest_session_ms = window_sessions
            .iter()
            .map(|s| s.active_duration_ms)
            .max()
            .unwrap_or(0);
        let total_turns: u64 = window_sessions.iter().map(|s| s.turn_count).sum();
        let verified_ships: u64 = window_sessions
            .iter()
            .map(|s| s.verified_shipped_turns)
            .sum();
        let prompt_tokens: u64 = window_sessions.iter().map(|s| s.prompt_tokens).sum();
        let cached_prompt_tokens: u64 =
            window_sessions.iter().map(|s| s.cached_prompt_tokens).sum();
        let completion_tokens: u64 = window_sessions.iter().map(|s| s.completion_tokens).sum();
        let reasoning_tokens: u64 = window_sessions.iter().map(|s| s.reasoning_tokens).sum();
        let metered_prompt_tokens: u64 = window_sessions
            .iter()
            .map(|s| s.metered_prompt_tokens)
            .sum();
        let metered_cached_prompt_tokens: u64 = window_sessions
            .iter()
            .map(|s| s.metered_cached_prompt_tokens)
            .sum();
        let metered_tokens: u64 = window_sessions.iter().map(|s| s.metered_tokens).sum();
        let non_metered_tokens: u64 = window_sessions.iter().map(|s| s.non_metered_tokens).sum();
        let total_tokens = prompt_tokens.saturating_add(completion_tokens);
        let estimated_usd: f64 = window_sessions.iter().map(|s| s.estimated_usd).sum();
        let lines_changed: u64 = window_sessions
            .iter()
            .map(|s| s.lines_added.saturating_add(s.lines_removed))
            .sum();

        let cache_reuse_pct = if prompt_tokens > 0 {
            ((cached_prompt_tokens as f64 / prompt_tokens as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        let verified_ship_rate_pct = if total_turns > 0 {
            ((verified_ships as f64 / total_turns as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        let crash_free_session_rate_pct = if total_sessions > 0 {
            (((total_sessions.saturating_sub(crashed_sessions)) as f64 / total_sessions as f64)
                * 1000.0)
                .round()
                / 10.0
        } else {
            100.0
        };
        // Honest Billing Invariant: NEVER guess USD savings from a hardcoded price constant.
        // Only derive cache savings algebraically from actual metered USD + metered cached prompt tokens;
        // return None when usage is subscription or local-no-bill.
        let estimated_cache_saved_usd =
            if estimated_usd > 0.0 && metered_cached_prompt_tokens > 0 && metered_prompt_tokens > 0
            {
                let uncached_prompt =
                    metered_prompt_tokens.saturating_sub(metered_cached_prompt_tokens) as f64;
                let cached = metered_cached_prompt_tokens as f64;
                let metered_comp = metered_tokens.saturating_sub(metered_prompt_tokens) as f64;
                let billed_prompt_equiv = uncached_prompt + (cached * 0.1) + (metered_comp * 4.0);
                if billed_prompt_equiv > 0.0 {
                    let effective_prompt_rate = estimated_usd / billed_prompt_equiv;
                    let saved = cached * 0.9 * effective_prompt_rate;
                    if saved.is_finite() && saved > 0.0 {
                        Some((saved * 100.0).round() / 100.0)
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };

        let total_error_hits: u64 = enriched_errors.iter().map(|e| e.occurrences).sum();
        let open_error_codes_count = enriched_errors
            .iter()
            .filter(|e| e.resolution_status == ErrorResolutionStatus::NeedsAttention)
            .count();
        let critical_open_errors_count = enriched_errors
            .iter()
            .filter(|e| {
                e.resolution_status == ErrorResolutionStatus::NeedsAttention
                    && matches!(e.severity, ErrorSeverity::Critical | ErrorSeverity::High)
            })
            .count();

        let kpis = AccountInsightsKpis {
            total_sessions,
            completed_sessions,
            crashed_sessions,
            crash_free_session_rate_pct,
            active_time_ms,
            avg_session_ms,
            longest_session_ms,
            total_turns,
            verified_ships,
            verified_ship_rate_pct,
            total_tokens,
            prompt_tokens,
            cached_prompt_tokens,
            completion_tokens,
            reasoning_tokens,
            cache_reuse_pct,
            metered_tokens,
            non_metered_tokens,
            estimated_usd: (estimated_usd * 100.0).round() / 100.0,
            estimated_cache_saved_usd,
            lines_changed,
            total_error_hits,
            open_error_codes_count,
            critical_open_errors_count,
            current_streak_days: current_streak,
            longest_streak_days: longest_streak,
            active_days_count: active_days as u32,
            peak_weekday,
        };

        // Session length rhythm buckets
        let mut b_quick = 0u64;
        let mut b_feature = 0u64;
        let mut b_deep = 0u64;
        let mut b_marathon = 0u64;
        for s in &window_sessions {
            let mins = s.active_duration_ms / 60_000;
            if mins < 5 {
                b_quick += 1;
            } else if mins < 20 {
                b_feature += 1;
            } else if mins < 60 {
                b_deep += 1;
            } else {
                b_marathon += 1;
            }
        }
        let share = |n: u64| -> f64 {
            if total_sessions > 0 {
                ((n as f64 / total_sessions as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            }
        };
        let duration_buckets = vec![
            DurationBucket {
                id: "quick".to_string(),
                label: "Quick Fixes".to_string(),
                range_label: "Under 5 min".to_string(),
                sessions: b_quick,
                share_pct: share(b_quick),
            },
            DurationBucket {
                id: "feature".to_string(),
                label: "Focused Bursts".to_string(),
                range_label: "5–20 min".to_string(),
                sessions: b_feature,
                share_pct: share(b_feature),
            },
            DurationBucket {
                id: "deep".to_string(),
                label: "Deep Builds".to_string(),
                range_label: "20–60 min".to_string(),
                sessions: b_deep,
                share_pct: share(b_deep),
            },
            DurationBucket {
                id: "marathon".to_string(),
                label: "Marathon Sessions".to_string(),
                range_label: "60+ min".to_string(),
                sessions: b_marathon,
                share_pct: share(b_marathon),
            },
        ];

        // Crash stage breakdown ("Where sessions crashed")
        let crash_locations = build_crash_location_breakdown(&crashes, &window_sessions);

        // Model & Harness personal usage breakdowns
        let models = build_personal_model_usage(&window_sessions, total_tokens);
        let harnesses = build_personal_harness_usage(&window_sessions, total_sessions);

        // Filtered session timeline
        let status_filter = query
            .status
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase());
        let harness_filter = query
            .harness
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());
        let model_filter = query
            .model
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());
        let q_filter = query
            .q
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());
        let session_limit = query.limit.unwrap_or(40).clamp(1, 200);

        let recent_sessions: Vec<SessionTimelineEntry> = window_sessions
            .iter()
            .filter(|s| {
                if let Some(ref st) = status_filter {
                    match st.as_str() {
                        "crashed" => {
                            if !s.crashed {
                                return false;
                            }
                        }
                        "healthy" | "clean" => {
                            if s.crashed || !s.error_codes.is_empty() {
                                return false;
                            }
                        }
                        "errors" => {
                            if s.error_codes.is_empty() {
                                return false;
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(ref hf) = harness_filter {
                    if !s.harness.to_ascii_lowercase().contains(hf) {
                        return false;
                    }
                }
                if let Some(ref mf) = model_filter {
                    if !s.primary_model.to_ascii_lowercase().contains(mf)
                        && !s.primary_provider.to_ascii_lowercase().contains(mf)
                    {
                        return false;
                    }
                }
                if let Some(ref q) = q_filter {
                    let matches_code = s
                        .error_codes
                        .iter()
                        .any(|c| c.to_ascii_lowercase().contains(q));
                    let matches_stage = s
                        .crash_stage
                        .map(|st| st.plain_label().to_ascii_lowercase().contains(q))
                        .unwrap_or(false);
                    if !s.session_id.to_ascii_lowercase().contains(q)
                        && !s.primary_model.to_ascii_lowercase().contains(q)
                        && !s.harness.to_ascii_lowercase().contains(q)
                        && !matches_code
                        && !matches_stage
                    {
                        return false;
                    }
                }
                true
            })
            .take(session_limit)
            .map(session_to_timeline_entry)
            .collect();

        let has_personal_data = total_sessions > 0 || !enriched_errors.is_empty();
        let (health_grade, headline_story, takeaways) = build_plain_english_story(
            has_personal_data,
            window_days,
            &kpis,
            &crash_locations,
            &enriched_errors,
            &models,
        );

        Ok(AccountInsightsResponse {
            schema: PERSONAL_INSIGHTS_SCHEMA_V1.to_string(),
            generated_at_ms: now_ms,
            account_id: principal.account_id.clone(),
            org_id: principal.active_org_id.clone(),
            scope: scope.to_string(),
            window_days,
            has_personal_data,
            health_grade,
            headline_story,
            takeaways,
            kpis,
            calendar: ContributionCalendar {
                from_day_utc: from_date.format("%Y-%m-%d").to_string(),
                to_day_utc: today.format("%Y-%m-%d").to_string(),
                total_days: calendar_days.len(),
                active_days,
                max_day_tokens,
                max_day_time_ms,
                max_day_sessions,
                days: calendar_days,
            },
            duration_buckets,
            crash_locations,
            error_codes: enriched_errors,
            recent_sessions,
            models,
            harnesses,
        })
    }
}

fn enrich_error_code_record(r: UserErrorCodeRecord) -> EnrichedErrorCodeDiagnostic {
    let k = explain_error_code(&r.code);
    let source = if r.source == ErrorCodeSource::Unknown {
        k.default_source
    } else {
        r.source
    };
    let stage = if r.stage == CrashStage::Unknown {
        k.default_stage
    } else {
        r.stage
    };
    EnrichedErrorCodeDiagnostic {
        code: r.code,
        plain_title: k.plain_title.to_string(),
        what_happened: k.what_happened.to_string(),
        how_to_fix: k.how_to_fix.to_string(),
        source,
        source_label: source.plain_label().to_string(),
        severity: r.severity,
        stage,
        stage_label: stage.plain_label().to_string(),
        http_status: r.http_status,
        exit_code: r.exit_code,
        retryable: r.retryable,
        occurrences: r.occurrences,
        affected_sessions: r.affected_sessions,
        crashed_sessions: r.crashed_sessions,
        first_seen_ms: r.first_seen_ms,
        last_seen_ms: r.last_seen_ms,
        last_session_id: r.last_session_id,
        last_provider: r.last_provider,
        last_model: r.last_model,
        last_harness: r.last_harness,
        resolution_status: r.resolution_status,
        resolution_note: r.resolution_note,
        resolved_at_ms: r.resolved_at_ms,
    }
}

fn build_crash_location_breakdown(
    crashes: &[SessionCrashEventRecord],
    sessions: &[UserTelemetrySessionRecord],
) -> Vec<CrashLocationBreakdown> {
    struct Acc {
        count: u64,
        fatal: u64,
        recovered: u64,
        last_ms: u64,
        components: HashMap<String, u64>,
        codes: HashMap<String, u64>,
    }
    let mut by_stage: BTreeMap<CrashStage, Acc> = BTreeMap::new();

    if !crashes.is_empty() {
        for c in crashes {
            let entry = by_stage.entry(c.stage).or_insert_with(|| Acc {
                count: 0,
                fatal: 0,
                recovered: 0,
                last_ms: 0,
                components: HashMap::new(),
                codes: HashMap::new(),
            });
            entry.count += 1;
            if c.fatal && c.recovered_via.is_none() {
                entry.fatal += 1;
            } else {
                entry.recovered += 1;
            }
            entry.last_ms = entry.last_ms.max(c.occurred_at_ms);
            if let Some(ref comp) = c.component {
                *entry.components.entry(comp.clone()).or_insert(0) += 1;
            }
            if let Some(ref code) = c.error_code {
                *entry.codes.entry(code.clone()).or_insert(0) += 1;
            }
        }
    } else {
        for s in sessions.iter().filter(|s| s.crashed) {
            let stage = s.crash_stage.unwrap_or(CrashStage::Unknown);
            let entry = by_stage.entry(stage).or_insert_with(|| Acc {
                count: 0,
                fatal: 0,
                recovered: 0,
                last_ms: 0,
                components: HashMap::new(),
                codes: HashMap::new(),
            });
            entry.count += 1;
            if s.crash_fatal && s.recovered_via.is_none() {
                entry.fatal += 1;
            } else {
                entry.recovered += 1;
            }
            entry.last_ms = entry
                .last_ms
                .max(s.crash_at_ms.unwrap_or(s.last_event_at_ms));
            if let Some(ref comp) = s.crash_component {
                *entry.components.entry(comp.clone()).or_insert(0) += 1;
            }
            if let Some(ref code) = s.crash_error_code {
                *entry.codes.entry(code.clone()).or_insert(0) += 1;
            }
        }
    }

    let total: u64 = by_stage.values().map(|a| a.count).sum();
    let mut rows: Vec<CrashLocationBreakdown> = by_stage
        .into_iter()
        .map(|(stage, acc)| {
            let top_component = acc
                .components
                .into_iter()
                .max_by_key(|(_, c)| *c)
                .map(|(k, _)| k);
            let top_error_code = acc
                .codes
                .into_iter()
                .max_by_key(|(_, c)| *c)
                .map(|(k, _)| k);
            let share_pct = if total > 0 {
                ((acc.count as f64 / total as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            CrashLocationBreakdown {
                stage,
                plain_label: stage.plain_label().to_string(),
                plain_explanation: stage.plain_explanation().to_string(),
                recommended_action: stage.recommended_action().to_string(),
                crash_count: acc.count,
                fatal_count: acc.fatal,
                recovered_count: acc.recovered,
                share_pct,
                top_component,
                top_error_code,
                last_crashed_at_ms: acc.last_ms,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.crash_count
            .cmp(&a.crash_count)
            .then(b.last_crashed_at_ms.cmp(&a.last_crashed_at_ms))
    });
    rows
}

fn build_personal_model_usage(
    sessions: &[UserTelemetrySessionRecord],
    grand_total_tokens: u64,
) -> Vec<PersonalModelUsage> {
    struct Acc {
        sessions: u64,
        turns: u64,
        prompt_tokens: u64,
        cached_prompt_tokens: u64,
        completion_tokens: u64,
        active_time_ms: u64,
        estimated_usd: f64,
        crashed_sessions: u64,
    }
    let mut map: HashMap<(String, String), Acc> = HashMap::new();
    for s in sessions {
        let e = map
            .entry((s.primary_provider.clone(), s.primary_model.clone()))
            .or_insert_with(|| Acc {
                sessions: 0,
                turns: 0,
                prompt_tokens: 0,
                cached_prompt_tokens: 0,
                completion_tokens: 0,
                active_time_ms: 0,
                estimated_usd: 0.0,
                crashed_sessions: 0,
            });
        e.sessions += 1;
        e.turns = e.turns.saturating_add(s.turn_count);
        e.prompt_tokens = e.prompt_tokens.saturating_add(s.prompt_tokens);
        e.cached_prompt_tokens = e
            .cached_prompt_tokens
            .saturating_add(s.cached_prompt_tokens);
        e.completion_tokens = e.completion_tokens.saturating_add(s.completion_tokens);
        e.active_time_ms = e.active_time_ms.saturating_add(s.active_duration_ms);
        e.estimated_usd += s.estimated_usd;
        if s.crashed {
            e.crashed_sessions += 1;
        }
    }

    let mut rows: Vec<PersonalModelUsage> = map
        .into_iter()
        .map(|((provider, model), a)| {
            let total_tokens = a.prompt_tokens.saturating_add(a.completion_tokens);
            let cache_reuse_pct = if a.prompt_tokens > 0 {
                ((a.cached_prompt_tokens as f64 / a.prompt_tokens as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            let token_share_pct = if grand_total_tokens > 0 {
                ((total_tokens as f64 / grand_total_tokens as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            PersonalModelUsage {
                provider,
                model,
                sessions: a.sessions,
                turns: a.turns,
                total_tokens,
                cached_prompt_tokens: a.cached_prompt_tokens,
                cache_reuse_pct,
                active_time_ms: a.active_time_ms,
                estimated_usd: (a.estimated_usd * 100.0).round() / 100.0,
                crashed_sessions: a.crashed_sessions,
                token_share_pct,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.total_tokens
            .cmp(&a.total_tokens)
            .then(b.sessions.cmp(&a.sessions))
    });
    rows.truncate(12);
    rows
}

fn build_personal_harness_usage(
    sessions: &[UserTelemetrySessionRecord],
    grand_total_sessions: u64,
) -> Vec<PersonalHarnessUsage> {
    struct Acc {
        sessions: u64,
        turns: u64,
        active_time_ms: u64,
        total_tokens: u64,
        crashed_sessions: u64,
    }
    let mut map: HashMap<String, Acc> = HashMap::new();
    for s in sessions {
        let e = map.entry(s.harness.clone()).or_insert_with(|| Acc {
            sessions: 0,
            turns: 0,
            active_time_ms: 0,
            total_tokens: 0,
            crashed_sessions: 0,
        });
        e.sessions += 1;
        e.turns = e.turns.saturating_add(s.turn_count);
        e.active_time_ms = e.active_time_ms.saturating_add(s.active_duration_ms);
        e.total_tokens = e
            .total_tokens
            .saturating_add(s.prompt_tokens.saturating_add(s.completion_tokens));
        if s.crashed {
            e.crashed_sessions += 1;
        }
    }
    let mut rows: Vec<PersonalHarnessUsage> = map
        .into_iter()
        .map(|(harness, a)| PersonalHarnessUsage {
            harness,
            sessions: a.sessions,
            turns: a.turns,
            active_time_ms: a.active_time_ms,
            total_tokens: a.total_tokens,
            crashed_sessions: a.crashed_sessions,
            session_share_pct: if grand_total_sessions > 0 {
                ((a.sessions as f64 / grand_total_sessions as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            },
        })
        .collect();
    rows.sort_by(|a, b| {
        b.sessions
            .cmp(&a.sessions)
            .then(b.active_time_ms.cmp(&a.active_time_ms))
    });
    rows
}

fn session_to_timeline_entry(s: &UserTelemetrySessionRecord) -> SessionTimelineEntry {
    let total_tokens = s.prompt_tokens.saturating_add(s.completion_tokens);
    let cache_reuse_pct = if s.prompt_tokens > 0 {
        ((s.cached_prompt_tokens as f64 / s.prompt_tokens as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };
    let lines_changed = s.lines_added.saturating_add(s.lines_removed);
    let plain_verdict = if s.crashed {
        let stage_name = s.crash_stage.unwrap_or(CrashStage::Unknown).plain_label();
        if let Some(ref rec) = s.recovered_via {
            format!("Hit a snag at {stage_name}, then recovered via {rec}.")
        } else {
            format!("Stopped unexpectedly during {stage_name}.")
        }
    } else if !s.error_codes.is_empty() {
        format!(
            "Finished in {}, with {} error code{} logged along the way.",
            format_duration_plain(s.active_duration_ms),
            s.error_codes.len(),
            if s.error_codes.len() == 1 { "" } else { "s" }
        )
    } else if s.verified_shipped_turns > 0 {
        format!(
            "Smooth {} session — shipped {} verified turn{} ({} lines).",
            format_duration_plain(s.active_duration_ms),
            s.verified_shipped_turns,
            if s.verified_shipped_turns == 1 {
                ""
            } else {
                "s"
            },
            lines_changed
        )
    } else {
        format!(
            "Active {} session across {} turn{}.",
            format_duration_plain(s.active_duration_ms),
            s.turn_count,
            if s.turn_count == 1 { "" } else { "s" }
        )
    };

    SessionTimelineEntry {
        session_id: s.session_id.clone(),
        harness: s.harness.clone(),
        primary_provider: s.primary_provider.clone(),
        primary_model: s.primary_model.clone(),
        started_at_ms: s.started_at_ms,
        last_event_at_ms: s.last_event_at_ms,
        active_duration_ms: s.active_duration_ms,
        wall_duration_ms: s.wall_duration_ms,
        llm_wait_ms: s.llm_wait_ms,
        tool_exec_ms: s.tool_exec_ms,
        approval_wait_ms: s.approval_wait_ms,
        turn_count: s.turn_count,
        verified_shipped_turns: s.verified_shipped_turns,
        total_tokens,
        cached_prompt_tokens: s.cached_prompt_tokens,
        cache_reuse_pct,
        estimated_usd: (s.estimated_usd * 10_000.0).round() / 10_000.0,
        lines_changed,
        status: s.status,
        status_label: s.status.plain_label().to_string(),
        crashed: s.crashed,
        crash_stage: s.crash_stage,
        crash_stage_label: s.crash_stage.map(|st| st.plain_label().to_string()),
        crash_component: s.crash_component.clone(),
        crash_signal: s.crash_signal.clone(),
        crash_error_code: s.crash_error_code.clone(),
        crash_fatal: s.crash_fatal,
        recovered_via: s.recovered_via.clone(),
        error_codes: s.error_codes.clone(),
        plain_verdict,
    }
}

fn build_plain_english_story(
    has_data: bool,
    window_days: u32,
    kpis: &AccountInsightsKpis,
    crash_locations: &[CrashLocationBreakdown],
    error_codes: &[EnrichedErrorCodeDiagnostic],
    models: &[PersonalModelUsage],
) -> (InsightsHealthGrade, String, Vec<PlainEnglishInsight>) {
    if !has_data {
        return (
            InsightsHealthGrade::GettingStarted,
            "No coding sessions have reported to your account yet. Connect HEAV3NS-CODE or any MCP coding harness to fill your activity squares, track session time, and catch crashes automatically.".to_string(),
            vec![
                PlainEnglishInsight {
                    id: "connect-harness".to_string(),
                    tone: "info".to_string(),
                    headline: "Connect your first coding harness".to_string(),
                    plain_summary: "Every turn synced with your scoped API token automatically logs time spent, token cache reuse, crash locations, and error codes — without ever uploading your source code or prompts.".to_string(),
                    metric_badge: "Zero-PII telemetry".to_string(),
                    next_step: "Create a scoped token in Account -> API Tokens or log a test session below.".to_string(),
                    target_section: Some("quickstart".to_string()),
                },
            ],
        );
    }

    let grade = if kpis.critical_open_errors_count > 0 || kpis.crash_free_session_rate_pct < 80.0 {
        InsightsHealthGrade::NeedsAttention
    } else if kpis.crash_free_session_rate_pct >= 95.0 && kpis.open_error_codes_count == 0 {
        InsightsHealthGrade::Thriving
    } else {
        InsightsHealthGrade::Steady
    };

    let open_phrase = if kpis.open_error_codes_count == 0 {
        "no open error codes".to_string()
    } else if kpis.open_error_codes_count == 1 {
        "1 error code waiting to be addressed".to_string()
    } else {
        format!(
            "{} error codes waiting to be addressed",
            kpis.open_error_codes_count
        )
    };

    let headline = format!(
        "You spent {} across {} coding session{} in the last {} days ({} tokens). {:.1}% ran crash-free, with {}.",
        format_duration_plain(kpis.active_time_ms),
        kpis.total_sessions,
        if kpis.total_sessions == 1 { "" } else { "s" },
        window_days,
        format_tokens_plain(kpis.total_tokens),
        kpis.crash_free_session_rate_pct,
        open_phrase,
    );

    let mut takeaways = Vec::new();

    // 1. Crash hotspot or clean stability celebration
    if let Some(top_crash) = crash_locations.first() {
        takeaways.push(PlainEnglishInsight {
            id: "crash-hotspot".to_string(),
            tone: "action".to_string(),
            headline: format!("Most crashes happened during {}", top_crash.plain_label),
            plain_summary: format!(
                "{} of your crashes ({:.0}%) occurred at {}. {}",
                top_crash.crash_count,
                top_crash.share_pct,
                top_crash.plain_label,
                top_crash.plain_explanation
            ),
            metric_badge: format!(
                "{} crash{}",
                top_crash.crash_count,
                if top_crash.crash_count == 1 { "" } else { "es" }
            ),
            next_step: top_crash.recommended_action.clone(),
            target_section: Some("crashes".to_string()),
        });
    } else {
        takeaways.push(PlainEnglishInsight {
            id: "crash-free".to_string(),
            tone: "positive".to_string(),
            headline: "Zero session crashes in this window".to_string(),
            plain_summary: format!(
                "All {} sessions completed without a fatal runtime, tool, or provider crash. Your average session lasted {}.",
                kpis.total_sessions,
                format_duration_plain(kpis.avg_session_ms)
            ),
            metric_badge: "100% crash-free".to_string(),
            next_step: "Keep your current harness and checkpoint posture active.".to_string(),
            target_section: Some("sessions".to_string()),
        });
    }

    // 2. Prompt cache reuse plain-English insight
    if kpis.prompt_tokens > 0 {
        let tone = if kpis.cache_reuse_pct >= 50.0 {
            "positive"
        } else {
            "warning"
        };
        let headline_cache = if kpis.cache_reuse_pct >= 50.0 {
            format!(
                "Prompt caching reused {:.0}% of your context",
                kpis.cache_reuse_pct
            )
        } else {
            format!(
                "Only {:.0}% of your prompt tokens hit cache",
                kpis.cache_reuse_pct
            )
        };
        let summary_cache = if kpis.cache_reuse_pct >= 50.0 {
            if let Some(saved_usd) = kpis.estimated_cache_saved_usd {
                format!(
                    "{} out of {} prompt tokens were served from cache, saving roughly ${:.2} on metered runs and cutting wait time.",
                    format_tokens_plain(kpis.cached_prompt_tokens),
                    format_tokens_plain(kpis.prompt_tokens),
                    saved_usd
                )
            } else {
                format!(
                    "{} out of {} prompt tokens were served directly from cache, cutting wait time across your sessions.",
                    format_tokens_plain(kpis.cached_prompt_tokens),
                    format_tokens_plain(kpis.prompt_tokens)
                )
            }
        } else {
            "Most turns are re-sending full repository context at full token cost. Keeping sessions focused instead of editing system prompts mid-run lifts cache reuse quickly.".to_string()
        };
        takeaways.push(PlainEnglishInsight {
            id: "cache-economics".to_string(),
            tone: tone.to_string(),
            headline: headline_cache,
            plain_summary: summary_cache,
            metric_badge: format!("{:.1}% cached", kpis.cache_reuse_pct),
            next_step: if kpis.cache_reuse_pct >= 50.0 {
                "Your prefix stability is paying off — keep long feature work in steady sessions."
                    .to_string()
            } else {
                "Compact long threads before context drift resets your prompt cache.".to_string()
            },
            target_section: Some("models".to_string()),
        });
    }

    // 3. Top open error code OR rhythm/model insight
    if let Some(top_err) = error_codes
        .iter()
        .find(|e| e.resolution_status == ErrorResolutionStatus::NeedsAttention)
    {
        takeaways.push(PlainEnglishInsight {
            id: format!("err-{}", top_err.code.to_ascii_lowercase()),
            tone: if matches!(
                top_err.severity,
                ErrorSeverity::Critical | ErrorSeverity::High
            ) {
                "action"
            } else {
                "warning"
            }
            .to_string(),
            headline: format!("{}: {}", top_err.code, top_err.plain_title),
            plain_summary: format!(
                "Seen {} time{} across {} session{}. {}",
                top_err.occurrences,
                if top_err.occurrences == 1 { "" } else { "s" },
                top_err.affected_sessions,
                if top_err.affected_sessions == 1 {
                    ""
                } else {
                    "s"
                },
                top_err.what_happened
            ),
            metric_badge: format!("{}× open", top_err.occurrences),
            next_step: top_err.how_to_fix.clone(),
            target_section: Some("errors".to_string()),
        });
    } else if let Some(top_model) = models.first() {
        takeaways.push(PlainEnglishInsight {
            id: "top-model-rhythm".to_string(),
            tone: "info".to_string(),
            headline: format!("Your go-to model is {}", top_model.model),
            plain_summary: format!(
                "It powered {:.0}% of your token spend across {} session{} ({} active time). Your peak coding day is {}.",
                top_model.token_share_pct,
                top_model.sessions,
                if top_model.sessions == 1 { "" } else { "s" },
                format_duration_plain(top_model.active_time_ms),
                kpis.peak_weekday
            ),
            metric_badge: format!("{} streak: {}d", if kpis.current_streak_days > 0 { "Current" } else { "Best" }, kpis.current_streak_days.max(kpis.longest_streak_days)),
            next_step: "Compare this model against alternatives on the Rankings leaderboard.".to_string(),
            target_section: Some("models".to_string()),
        });
    }

    (grade, headline, takeaways)
}
