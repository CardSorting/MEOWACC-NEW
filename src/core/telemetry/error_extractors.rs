// [LAYER: CORE]
//! Pure zero-PII telemetry error-code & crash-stage extraction helpers (leaf module — zero cycles).

use std::collections::BTreeMap;

use crate::domain::{
    explain_error_code, CrashStage, ErrorCodeSource, ErrorSeverity, PrefixStabilityKind,
    SessionCrashReport, SessionLifecycleStatus, TelemetryErrorCode, TelemetryEvent, TurnOutcome,
};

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
