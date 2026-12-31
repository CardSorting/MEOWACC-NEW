// [LAYER: INFRASTRUCTURE]
//! Zero-PII structural projection and authenticity gating for `HEAV3NS-MICRO` turn receipts.

use serde_json::Value;

use crate::domain::{
    BillingKind, CrashStage, DagAndToolsMetrics, ErgonomicsMetrics, ErrorCodeSource, ErrorSeverity,
    ExecutionFlowMetrics, PostureKind, PrefixStabilityKind, ProviderCreditTelemetry,
    RankingProviderFactory, SafetyAndOutcomeMetrics, SessionCrashReport,
    SessionDiagnosticsTelemetry, SessionLifecycleStatus, TelemetryErrorCode, TelemetryEvent,
    TimingPrecision, TokenAndCacheMetrics, TurnKind, TurnOutcome, TELEMETRY_SCHEMA_V2,
};
use crate::infrastructure::heav3ns_collector::cursors::canonical_heav3ns_event_id;

pub(crate) fn event_richness_score(ev: &TelemetryEvent) -> usize {
    let tools = ev.dag.tool_summaries.len() * 8;
    let ttft = usize::from(ev.execution.ttft_ms.is_some()) * 4;
    let waterfall = usize::from(ev.resolved_timing().precision.has_split()) * 4;
    let rt = usize::from(
        ev.ergonomics.direct_fast_path_hits > 0
            || ev.ergonomics.fresh_cache_hits > 0
            || ev.ergonomics.not_modified_304_hits > 0
            || ev.ergonomics.negative_cache_hits > 0
            || ev.ergonomics.single_flight_coalesced > 0
            || ev.ergonomics.subprocesses_avoided > 0
            || ev.ergonomics.origin_loads > 0,
    ) * 2;
    let reasoning = usize::from(ev.tokens.reasoning_tokens > 0) * 2;
    let exact = usize::from(ev.tokens.tokens_exact) * 2;
    let diag = usize::from(ev.diagnostics.has_any_signal()) * 2;
    let comp = usize::from(ev.tokens.compaction_triggered);
    tools + ttft + waterfall + rt + reasoning + exact + diag + comp
}

pub(crate) fn is_local_test_artifact_event(ev: &TelemetryEvent, is_local_provider: bool) -> bool {
    let duration_ms = ev.execution.duration_ms;
    let llm_wait_ms = ev.execution.llm_wait_ms;
    let tokens_exact = ev.tokens.tokens_exact;
    if !is_local_provider && (duration_ms < 250 || (llm_wait_ms > 0 && llm_wait_ms < 50)) {
        return true;
    }
    if duration_ms < 500 && !tokens_exact && llm_wait_ms == 0 {
        return true;
    }
    false
}

/// Physics-based authenticity gate rejecting local loopback mock-HTTP and in-memory
/// `ScriptedProvider` unit-test artifacts while preserving every real cloud & local turn.
pub(crate) fn is_local_test_artifact(v: &Value, is_local_provider: bool) -> bool {
    let duration_ms = v.get("durationMs").and_then(Value::as_u64).unwrap_or(0);
    let usage = v.get("usage");
    let tokens_exact = usage
        .and_then(|u| u.get("isExact"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let llm_wait_ms = v
        .get("orchestration")
        .and_then(|o| o.get("llmWaitMs"))
        .and_then(Value::as_u64)
        .unwrap_or(0);

    // 1. Remote cloud providers cannot execute TLS + LLM inference in < 250ms total or < 50ms llmWaitMs
    //    (loopback 127.0.0.1 mock HTTP servers in `cargo test` answer in 3-180ms).
    if !is_local_provider && (duration_ms < 250 || (llm_wait_ms > 0 && llm_wait_ms < 50)) {
        return true;
    }

    // 2. Sub-500ms non-exact turns with zero recorded LLM wait are in-memory `ScriptedProvider` tests
    //    that left `config.provider` at its default value.
    if duration_ms < 500 && !tokens_exact && llm_wait_ms == 0 {
        return true;
    }

    false
}

pub(crate) fn project_receipt_json_to_telemetry(
    v: &Value,
    session_hash: &str,
    factory: &RankingProviderFactory,
) -> Option<TelemetryEvent> {
    let raw_provider = v.get("provider")?.as_str()?.trim();
    let raw_model = v.get("model")?.as_str()?.trim();
    let resolved = factory.resolve_model(raw_provider, raw_model);
    let provider = resolved.provider_id.as_str();
    let model = resolved.model_id.as_str();
    let turn_id = v
        .get("turnId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("turn-0");
    let frame_index = v.get("frameIndex").and_then(Value::as_u64).unwrap_or(1);
    let timestamp_ms = v.get("timestampMs").and_then(Value::as_u64).unwrap_or(0);
    if timestamp_ms == 0 {
        return None;
    }

    let event_id = canonical_heav3ns_event_id(turn_id, frame_index, timestamp_ms, provider, model);

    let outcome = match v
        .get("outcome")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "completed" | "ok" | "success" => TurnOutcome::Completed,
        "cancelled" | "canceled" => TurnOutcome::Cancelled,
        "deferred" => TurnOutcome::Deferred,
        "rolled_back" | "rollback" => TurnOutcome::RolledBack,
        _ => TurnOutcome::Failed,
    };

    let posture = match v
        .get("posture")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "ask" => PostureKind::Ask,
        "auto" | "full_auto" | "autonomous" | "auto_review" => PostureKind::Auto,
        _ => PostureKind::AcceptEdits,
    };

    let duration_ms = v.get("durationMs").and_then(Value::as_u64).unwrap_or(0);
    let orch = v.get("orchestration");
    let llm_rounds = orch
        .and_then(|o| o.get("llmRounds"))
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .max(1) as usize;
    let llm_wait_ms = orch
        .and_then(|o| o.get("llmWaitMs"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let tool_exec_ms = orch
        .and_then(|o| o.get("toolExecMs"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let cas_ms = orch
        .and_then(|o| o.get("casMs"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let parallel_tool_rounds = orch
        .and_then(|o| o.get("parallelToolRounds"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let max_parallel_tools = orch
        .and_then(|o| o.get("maxParallelTools"))
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .max(1) as usize;
    let coalesced_reads = orch
        .and_then(|o| o.get("coalescedReads"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let retries = orch
        .and_then(|o| o.get("retries"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let ttft_ms = orch.and_then(|o| o.get("ttftMs")).and_then(Value::as_u64);
    let serialized_edges = orch
        .and_then(|o| o.get("serializedEdges"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;

    let usage = v.get("usage");
    let prompt_tokens = usage
        .and_then(|u| u.get("promptTokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let completion_tokens = usage
        .and_then(|u| u.get("completionTokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let reasoning_tokens = usage
        .and_then(|u| u.get("reasoningTokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let raw_cached = usage
        .and_then(|u| u.get("cachedPromptTokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let cached_prompt_tokens = if prompt_tokens > 0 {
        raw_cached.min(prompt_tokens)
    } else {
        0
    };
    let raw_cache_creation = usage
        .and_then(|u| {
            u.get("cacheCreationTokens")
                .or_else(|| u.get("cache_creation_tokens"))
        })
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let cache_creation_tokens = if prompt_tokens > 0 {
        raw_cache_creation.min(prompt_tokens)
    } else {
        0
    };
    let tokens_exact = usage
        .and_then(|u| u.get("isExact"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let billing_kind = match v
        .get("billingKind")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "metered" => BillingKind::Metered,
        "local_no_bill" | "free" => BillingKind::LocalNoBill,
        "subscription" => BillingKind::Subscription,
        _ => match resolved.default_billing_kind {
            BillingKind::LocalNoBill => BillingKind::LocalNoBill,
            BillingKind::Subscription => BillingKind::Subscription,
            _ => BillingKind::Unknown,
        },
    };

    let estimated_usd = if billing_kind == BillingKind::Metered {
        v.get("estimatedUsd")
            .or_else(|| v.get("estimated_usd"))
            .and_then(Value::as_f64)
            .filter(|u| u.is_finite() && *u >= 0.0)
            .or_else(|| {
                v.get("billingDisplay")
                    .and_then(Value::as_str)
                    .and_then(parse_usd_display)
            })
    } else {
        None
    };

    let prefix_status = match v
        .get("prefixStatus")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        s if s.starts_with("drift") => PrefixStabilityKind::Drift,
        s if s.starts_with("repin") => PrefixStabilityKind::Repinned,
        "stable" => PrefixStabilityKind::Stable,
        _ => PrefixStabilityKind::PinnedInitial,
    };

    // Pure structural diff & command counts — NEVER touch paths, commands, or approval text.
    let file_changes = v.get("fileChanges").and_then(Value::as_array);
    let files_changed_count = file_changes.map(Vec::len).unwrap_or(0);
    let lines_added: usize = file_changes
        .map(|arr| {
            arr.iter()
                .filter_map(|fc| fc.get("linesAdded").and_then(Value::as_u64))
                .sum::<u64>() as usize
        })
        .unwrap_or(0);
    let lines_removed: usize = file_changes
        .map(|arr| {
            arr.iter()
                .filter_map(|fc| fc.get("linesRemoved").and_then(Value::as_u64))
                .sum::<u64>() as usize
        })
        .unwrap_or(0);

    let commands = v.get("commands").and_then(Value::as_array);
    let commands_run = commands.map(Vec::len).unwrap_or(0);
    let commands_sandboxed = commands
        .map(|arr| {
            arr.iter()
                .filter(|c| c.get("sandboxed").and_then(Value::as_bool).unwrap_or(false))
                .count()
        })
        .unwrap_or(0);
    let commands_failed = commands
        .map(|arr| {
            arr.iter()
                .filter(|c| {
                    let o = c.get("outcome").and_then(Value::as_str).unwrap_or("");
                    !o.eq_ignore_ascii_case("ok") && !o.eq_ignore_ascii_case("success")
                })
                .count()
        })
        .unwrap_or(0);

    let approvals = v.get("approvals").and_then(Value::as_array);
    let approvals_requested = approvals.map(Vec::len).unwrap_or(0);
    let approvals_denied = approvals
        .map(|arr| {
            arr.iter()
                .filter(|a| {
                    a.as_str()
                        .map(|s| {
                            let l = s.to_ascii_lowercase();
                            l.contains("deny") || l.contains("denied")
                        })
                        .unwrap_or(false)
                })
                .count()
        })
        .unwrap_or(0);
    let approvals_granted = approvals_requested.saturating_sub(approvals_denied);

    let ci_gate = v.get("ciGate").filter(|g| g.is_object());
    let ci_gate_ran = ci_gate.is_some();
    let ci_gate_passed = ci_gate
        .and_then(|g| g.get("passed"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let ci_gate_blocking_count = ci_gate
        .and_then(|g| g.get("blockingCount"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let ci_gate_duration_ms = ci_gate
        .and_then(|g| g.get("durationMs"))
        .and_then(Value::as_u64)
        .unwrap_or(0);

    let tools_run = v.get("toolsRun").and_then(Value::as_u64).unwrap_or(0) as usize;

    // Infer real HEAV3NS-MICRO workflow TurnKind from structural signals
    let turn_kind = if ci_gate_ran || commands_failed > 0 || retries > 0 {
        TurnKind::Repair
    } else if files_changed_count == 0 && commands_run == 0 && tools_run > 0 {
        TurnKind::Inspect
    } else if posture == PostureKind::Auto && llm_rounds >= 3 {
        TurnKind::Autonomous
    } else {
        TurnKind::Interactive
    };

    // Derive realistic model-wait fallback when older receipts recorded durationMs without orchestration.llmWaitMs
    let effective_llm_wait_ms = if llm_wait_ms > 0 {
        llm_wait_ms
    } else {
        duration_ms.saturating_sub(tool_exec_ms.saturating_add(cas_ms))
    };

    let provider_credit = ProviderCreditTelemetry {
        rate_limit_hits: orch
            .and_then(|o| o.get("rateLimitHits"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        server_error_hits: orch
            .and_then(|o| o.get("serverErrorHits"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        timeout_hits: orch
            .and_then(|o| o.get("timeoutHits"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        network_error_hits: orch
            .and_then(|o| o.get("networkErrorHits"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        budget_error_hits: orch
            .and_then(|o| o.get("budgetErrorHits"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        contract_error_hits: orch
            .and_then(|o| o.get("contractErrorHits"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        auth_error_hits: orch
            .and_then(|o| o.get("authErrorHits"))
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        fallback_model_triggered: orch
            .and_then(|o| o.get("fallbackModelTriggered"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
        provider_failover_triggered: orch
            .and_then(|o| o.get("providerFailoverTriggered"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
        failed_primary_provider: orch
            .and_then(|o| o.get("failedPrimaryProvider"))
            .and_then(Value::as_str)
            .map(|s| factory.normalize_provider_id(s))
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 64
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            }),
        backoff_wait_ms: orch
            .and_then(|o| o.get("backoffWaitMs"))
            .and_then(Value::as_u64)
            .unwrap_or(0),
        min_round_llm_ms: orch
            .and_then(|o| o.get("minRoundLlmMs"))
            .and_then(Value::as_u64)
            .unwrap_or(0),
        max_round_llm_ms: orch
            .and_then(|o| o.get("maxRoundLlmMs"))
            .and_then(Value::as_u64)
            .unwrap_or(0),
        last_http_status: orch
            .and_then(|o| o.get("lastHttpStatus"))
            .and_then(Value::as_u64)
            .and_then(|s| u16::try_from(s).ok())
            .filter(|s| (100..=599).contains(s)),
        last_error_category: orch
            .and_then(|o| o.get("lastErrorCategory"))
            .and_then(Value::as_str)
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 40
                    && s.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            }),
    };

    let dispatch_ms = orch
        .and_then(|o| o.get("dispatchMs").or_else(|| o.get("dispatch_ms")))
        .and_then(Value::as_u64);
    let orchestration_ms = orch
        .and_then(|o| {
            o.get("orchestrationMs")
                .or_else(|| o.get("orchestration_ms"))
        })
        .and_then(Value::as_u64);
    let local_overhead_ms = orch
        .and_then(|o| {
            o.get("localOverheadMs")
                .or_else(|| o.get("local_overhead_ms"))
        })
        .and_then(Value::as_u64);
    let approval_wait_ms = orch
        .and_then(|o| {
            o.get("approvalWaitMs")
                .or_else(|| o.get("approval_wait_ms"))
        })
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let provider_stream_ms = orch
        .and_then(|o| {
            o.get("providerStreamMs")
                .or_else(|| o.get("provider_stream_ms"))
        })
        .and_then(Value::as_u64);
    let network_rtt_ms = orch
        .and_then(|o| o.get("networkRttMs").or_else(|| o.get("network_rtt_ms")))
        .and_then(Value::as_u64);
    let streaming = orch
        .and_then(|o| o.get("streaming"))
        .and_then(Value::as_bool);
    let timing_precision = if dispatch_ms.is_some()
        || orchestration_ms.is_some()
        || local_overhead_ms.is_some()
    {
        TimingPrecision::FullWaterfall
    } else if effective_llm_wait_ms > 0 || tool_exec_ms > 0 || cas_ms > 0 || approval_wait_ms > 0 {
        TimingPrecision::PartialSplit
    } else {
        TimingPrecision::E2eOnly
    };

    Some(TelemetryEvent {
        schema: TELEMETRY_SCHEMA_V2.to_string(),
        event_id,
        turn_id: turn_id.chars().take(64).collect(),
        frame_index,
        timestamp_ms,
        provider: provider.chars().take(64).collect(),
        model: model.chars().take(64).collect(),
        harness: "meowacc".to_string(),
        harness_version: "16.4.9".to_string(),
        classification_source: "native_glxb".to_string(),
        provider_inference_source: "explicit_provider".to_string(),
        runtime_version: "heav3ns-micro".to_string(),
        app_version: "16.4.9".to_string(),
        arch: std::env::consts::ARCH.to_string(),
        os_family: std::env::consts::OS.to_string(),
        client_install_hash: "heav3ns-local".to_string(),
        session_hash: session_hash.to_string(),
        privacy_class: "structural_only".to_string(),
        execution: ExecutionFlowMetrics {
            outcome,
            turn_kind,
            duration_ms,
            ttft_ms,
            llm_rounds,
            llm_wait_ms: effective_llm_wait_ms,
            tool_exec_ms,
            cas_ms,
            approval_wait_ms,
            timing_precision,
            dispatch_ms,
            orchestration_ms,
            local_overhead_ms,
            provider_stream_ms,
            network_rtt_ms,
            streaming,
        },
        dag: DagAndToolsMetrics {
            tools_run,
            parallel_tool_rounds,
            max_parallel_tools,
            coalesced_reads,
            serialized_edges,
            retries,
            tool_summaries: Vec::new(),
        },
        tokens: TokenAndCacheMetrics {
            prompt_tokens,
            cached_prompt_tokens,
            cache_creation_tokens,
            completion_tokens,
            reasoning_tokens,
            tokens_exact,
            billing_kind,
            estimated_usd,
            prefix_status,
            compaction_triggered: false,
            compaction_input_tokens: 0,
            compaction_output_tokens: 0,
        },
        ergonomics: ErgonomicsMetrics {
            posture,
            approvals_requested,
            approvals_granted,
            approvals_denied,
            stale_file_saves: 0,
            read_before_write_guards: 0,
            direct_fast_path_hits: 0,
            fresh_cache_hits: 0,
            not_modified_304_hits: 0,
            negative_cache_hits: 0,
            single_flight_coalesced: 0,
            subprocesses_avoided: 0,
            origin_loads: 0,
            lane_rejections: 0,
            active_pods: 0,
        },
        safety: SafetyAndOutcomeMetrics {
            files_changed_count,
            lines_added,
            lines_removed,
            cas_snapshot_created: v.get("snapshotAfter").and_then(Value::as_str).is_some(),
            cas_undo_invoked: outcome == TurnOutcome::RolledBack,
            commands_run,
            commands_sandboxed,
            commands_failed,
            ci_gate_ran,
            ci_gate_passed,
            ci_gate_blocking_count,
            ci_gate_duration_ms,
        },
        provider_credit,
        diagnostics: extract_receipt_diagnostics(v, orch, outcome, duration_ms),
    })
}

fn extract_receipt_diagnostics(
    v: &Value,
    orch: Option<&Value>,
    outcome: TurnOutcome,
    duration_ms: u64,
) -> SessionDiagnosticsTelemetry {
    let diag = v.get("diagnostics").filter(|d| d.is_object());
    let session_active_ms = diag
        .and_then(|d| d.get("sessionActiveMs"))
        .and_then(Value::as_u64)
        .unwrap_or(duration_ms);
    let session_idle_ms = diag
        .and_then(|d| d.get("sessionIdleMs"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let session_started_at_ms = diag
        .and_then(|d| d.get("sessionStartedAtMs"))
        .and_then(Value::as_u64);
    let session_ended_at_ms = diag
        .and_then(|d| d.get("sessionEndedAtMs"))
        .and_then(Value::as_u64);

    let session_status = match diag
        .and_then(|d| d.get("sessionStatus"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "crashed" => SessionLifecycleStatus::Crashed,
        "aborted" | "cancelled" => SessionLifecycleStatus::Aborted,
        "timed_out" | "timeout" => SessionLifecycleStatus::TimedOut,
        "completed" => SessionLifecycleStatus::Completed,
        _ => match outcome {
            TurnOutcome::Failed => SessionLifecycleStatus::Crashed,
            TurnOutcome::Cancelled => SessionLifecycleStatus::Aborted,
            TurnOutcome::Completed => SessionLifecycleStatus::Completed,
            _ => SessionLifecycleStatus::Active,
        },
    };

    let crash = diag
        .and_then(|d| d.get("crash"))
        .filter(|c| c.is_object())
        .map(|c| SessionCrashReport {
            stage: c
                .get("stage")
                .and_then(Value::as_str)
                .map(CrashStage::from_token)
                .unwrap_or(CrashStage::Unknown),
            component: c
                .get("component")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 64
                        && s.bytes().all(|b| {
                            b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':')
                        })
                }),
            signal: c
                .get("signal")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 64
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
                }),
            error_code: c
                .get("errorCode")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_uppercase())
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 48
                        && s.bytes().all(|b| {
                            b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':')
                        })
                }),
            fatal: c.get("fatal").and_then(Value::as_bool).unwrap_or(true),
            recovered_via: c
                .get("recoveredVia")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 48
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                }),
        });

    let mut error_codes = Vec::new();
    if let Some(arr) = diag
        .and_then(|d| d.get("errorCodes"))
        .and_then(Value::as_array)
    {
        for item in arr.iter().take(16) {
            if let Some(code) = item
                .get("code")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_uppercase())
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 48
                        && s.bytes().all(|b| {
                            b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':')
                        })
                })
            {
                error_codes.push(TelemetryErrorCode {
                    code,
                    source: ErrorCodeSource::Unknown,
                    severity: ErrorSeverity::Medium,
                    stage: item
                        .get("stage")
                        .and_then(Value::as_str)
                        .map(CrashStage::from_token)
                        .unwrap_or(CrashStage::Unknown),
                    http_status: item
                        .get("httpStatus")
                        .and_then(Value::as_u64)
                        .and_then(|s| u16::try_from(s).ok())
                        .filter(|s| (100..=599).contains(s)),
                    exit_code: item
                        .get("exitCode")
                        .and_then(Value::as_i64)
                        .and_then(|e| i32::try_from(e).ok()),
                    retryable: item
                        .get("retryable")
                        .and_then(Value::as_bool)
                        .unwrap_or(true),
                    count: item
                        .get("count")
                        .and_then(Value::as_u64)
                        .unwrap_or(1)
                        .clamp(1, 10_000) as u32,
                });
            }
        }
    }
    if error_codes.is_empty() {
        if let Some(code_str) = orch
            .and_then(|o| o.get("lastErrorCode"))
            .and_then(Value::as_str)
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 48
                    && s.bytes().all(|b| {
                        b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':')
                    })
            })
        {
            error_codes.push(TelemetryErrorCode {
                code: code_str,
                source: ErrorCodeSource::Provider,
                severity: ErrorSeverity::Medium,
                stage: CrashStage::ProviderTransport,
                http_status: orch
                    .and_then(|o| o.get("lastHttpStatus"))
                    .and_then(Value::as_u64)
                    .and_then(|s| u16::try_from(s).ok())
                    .filter(|s| (100..=599).contains(s)),
                exit_code: None,
                retryable: true,
                count: 1,
            });
        }
    }

    SessionDiagnosticsTelemetry {
        session_started_at_ms,
        session_ended_at_ms,
        session_active_ms,
        session_idle_ms,
        session_status,
        crash,
        error_codes,
    }
}

fn parse_usd_display(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let idx = trimmed.find('$')?;
    let after = &trimmed[idx + 1..];
    let num_str: String = after
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if num_str.is_empty() {
        return None;
    }
    let val = num_str.parse::<f64>().ok()?;
    (val.is_finite() && val >= 0.0).then_some(val)
}
