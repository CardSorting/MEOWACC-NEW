// [LAYER: UI]
//! MCP turn-telemetry ingestion tool handlers (`report_turn_telemetry`, `report_turn_batch`)
//! and zero-PII structural event/diagnostics projection from MCP tool arguments.

use std::sync::atomic::Ordering;

use axum::{
    http::{HeaderMap, HeaderValue},
    response::Response,
};
use chrono::Utc;
use serde_json::{json, Value};

use crate::core::StudioService;
use crate::domain::{
    classify_harness, classify_provider_and_model, global_ranking_harness_factory,
    infer_billing_kind, validate_zero_pii_event, BillingKind, CrashStage, DagAndToolsMetrics,
    ErgonomicsMetrics, ErrorCodeSource, ErrorSeverity, ExecutionFlowMetrics, HarnessClassification,
    HarnessClassificationSignals, McpAuthContext, PostureKind, PrefixStabilityKind,
    ProviderClassification, ProviderClassificationSignals, ProviderCreditTelemetry, RankingWindow,
    SafetyAndOutcomeMetrics, SessionCrashReport, SessionDiagnosticsTelemetry,
    SessionLifecycleStatus, TelemetryErrorCode, TelemetryEvent, TimingPrecision,
    TokenAndCacheMetrics, TurnKind, TurnOutcome, TELEMETRY_SCHEMA_V2,
};
use crate::plumbing::sha256_hex;
use crate::ui::mcp_api::protocol::{
    extract_api_host_header, extract_bearer_or_desk_key, extract_client_name_header,
    extract_explicit_harness_header, extract_extension_id_header, extract_header_token,
    extract_origin_or_referer, extract_provider_header_hint, extract_session_harness_hint,
    extract_title_header, extract_tools_used, lookup_mcp_session, mcp_stats, tool_text_result,
    McpSessionContext, MAX_BATCH_TURNS, MCP_SERVER_VERSION, MUTATED_HEADER,
};

struct BuiltTurnPayload {
    event: TelemetryEvent,
    classification: HarnessClassification,
    provider_classification: ProviderClassification,
}

fn build_turn_event_from_args(
    headers: &HeaderMap,
    session: Option<&McpSessionContext>,
    args: &Value,
    batch_harness: Option<&str>,
    batch_provider: Option<&str>,
    batch_api_host: Option<&str>,
) -> Result<BuiltTurnPayload, Value> {
    let explicit_arg_harness = args
        .get("harness")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(batch_harness);

    if let Some(raw_arg) = explicit_arg_harness {
        if crate::domain::is_placeholder_harness(raw_arg) {
            return Err(json!({
                "error": "privacy_or_validation_rejected",
                "detail": format!("placeholder_harness_rejected: '{raw_arg}' is a synthetic or test harness name")
            }));
        }
    }

    let explicit_header_harness = extract_explicit_harness_header(headers)
        .or_else(|| session.and_then(|s| s.header_harness.clone()))
        .or_else(|| {
            if session.is_none() {
                extract_session_harness_hint(headers)
            } else {
                None
            }
        });
    let extension_id = args
        .get("extension_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| extract_extension_id_header(headers))
        .or_else(|| session.and_then(|s| s.extension_id.clone()));
    let req_x_client = extract_client_name_header(headers)
        .or_else(|| session.and_then(|s| s.x_client_name.clone()));
    let req_ua = extract_header_token(headers, "user-agent")
        .or_else(|| session.and_then(|s| s.user_agent.clone()));
    let req_sec_ch = extract_header_token(headers, "sec-ch-ua")
        .or_else(|| session.and_then(|s| s.sec_ch_ua.clone()));
    let req_sec_plat = extract_header_token(headers, "sec-ch-ua-platform")
        .or_else(|| session.and_then(|s| s.sec_ch_ua_platform.clone()));
    let req_st_os = extract_header_token(headers, "x-stainless-os")
        .or_else(|| session.and_then(|s| s.x_stainless_os.clone()));
    let req_st_arch = extract_header_token(headers, "x-stainless-arch")
        .or_else(|| session.and_then(|s| s.x_stainless_arch.clone()));
    let req_origin = extract_origin_or_referer(headers)
        .or_else(|| session.and_then(|s| s.origin_or_referer.clone()));
    let req_x_title =
        extract_title_header(headers).or_else(|| session.and_then(|s| s.x_title.clone()));
    let req_env_marker = extract_header_token(headers, "x-meowacc-env-marker")
        .or_else(|| session.and_then(|s| s.env_marker.clone()));
    let req_provider_hint = extract_provider_header_hint(headers)
        .or_else(|| session.and_then(|s| s.provider_header_hint.clone()));
    let cap_refs: Vec<&str> = session
        .map(|s| s.capability_keys.iter().map(String::as_str).collect())
        .unwrap_or_default();
    let tools_used_owned = extract_tools_used(args);
    let tools_used_refs: Vec<&str> = tools_used_owned.iter().map(String::as_str).collect();

    let classification = classify_harness(&HarnessClassificationSignals {
        explicit_arg: explicit_arg_harness,
        explicit_header: explicit_header_harness.as_deref(),
        extension_id: extension_id.as_deref(),
        mcp_client_name: session.and_then(|s| s.client_name.as_deref()),
        mcp_client_title: session.and_then(|s| s.client_title.as_deref()),
        mcp_client_description: session.and_then(|s| s.client_description.as_deref()),
        mcp_client_website_url: session.and_then(|s| s.client_website_url.as_deref()),
        mcp_client_version: session.and_then(|s| s.client_version.as_deref()),
        mcp_capability_keys: &cap_refs,
        x_client_name: req_x_client.as_deref(),
        user_agent: req_ua.as_deref(),
        sec_ch_ua: req_sec_ch.as_deref(),
        sec_ch_ua_platform: req_sec_plat.as_deref(),
        x_stainless_os: req_st_os.as_deref(),
        x_stainless_arch: req_st_arch.as_deref(),
        origin_or_referer: req_origin.as_deref(),
        x_title: req_x_title.as_deref(),
        env_marker: req_env_marker.as_deref(),
        runtime_version: None,
        tool_names: &tools_used_refs,
    });
    let canonical_harness =
        global_ranking_harness_factory().normalize_harness_id(&classification.harness_id);

    let raw_model = args
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| extract_header_token(headers, "x-meowacc-model"))
        .or_else(|| session.and_then(|s| s.default_model.clone()))
        .unwrap_or_default();
    if raw_model.is_empty() {
        return Err(json!({
            "error": "missing_required_fields",
            "message": "`model` is required for report_turn_telemetry (or set X-MEOWACC-Model header)."
        }));
    }

    let raw_provider_opt = args
        .get("provider")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| batch_provider.map(ToString::to_string))
        .or_else(|| extract_header_token(headers, "x-meowacc-provider"))
        .or_else(|| session.and_then(|s| s.default_provider.clone()));

    let raw_api_host_opt = args
        .get("api_host")
        .or_else(|| args.get("provider_base_url"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| batch_api_host.map(ToString::to_string))
        .or_else(|| extract_api_host_header(headers))
        .or_else(|| session.and_then(|s| s.default_api_host.clone()));

    let provider_classification = classify_provider_and_model(&ProviderClassificationSignals {
        harness_id: &canonical_harness,
        explicit_provider: raw_provider_opt.as_deref(),
        api_host: raw_api_host_opt.as_deref(),
        provider_header_hint: req_provider_hint.as_deref(),
        raw_model: &raw_model,
    });
    let canonical_provider = provider_classification.provider_id.clone();

    let now_ms = Utc::now().timestamp_millis().max(1) as u64;
    let timestamp_ms = args
        .get("timestamp_ms")
        .and_then(Value::as_u64)
        .filter(|t| *t > 1_600_000_000_000)
        .unwrap_or(now_ms);

    let outcome = match args
        .get("outcome")
        .and_then(Value::as_str)
        .unwrap_or("completed")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "failed" => TurnOutcome::Failed,
        "cancelled" | "canceled" => TurnOutcome::Cancelled,
        "deferred" => TurnOutcome::Deferred,
        "rolled_back" | "rolledback" => TurnOutcome::RolledBack,
        _ => TurnOutcome::Completed,
    };

    let turn_kind = match args
        .get("turn_kind")
        .and_then(Value::as_str)
        .unwrap_or("interactive")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "autonomous" => TurnKind::Autonomous,
        "inspect" => TurnKind::Inspect,
        "repair" => TurnKind::Repair,
        "pod_swarm" => TurnKind::PodSwarm,
        _ => TurnKind::Interactive,
    };

    let explicit_billing = match args
        .get("billing_kind")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "metered" => BillingKind::Metered,
        "subscription" => BillingKind::Subscription,
        "local_no_bill" | "local" => BillingKind::LocalNoBill,
        _ => BillingKind::Unknown,
    };
    let raw_estimated_usd = args
        .get("estimated_usd")
        .or_else(|| args.get("cost_usd"))
        .and_then(Value::as_f64);
    let billing_kind = infer_billing_kind(&canonical_provider, explicit_billing, raw_estimated_usd);

    let prompt_tokens = args
        .get("prompt_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let cached_prompt_tokens = args
        .get("cached_prompt_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        .min(prompt_tokens);
    let completion_tokens = args
        .get("completion_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let reasoning_tokens = args
        .get("reasoning_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let duration_ms = args.get("duration_ms").and_then(Value::as_u64).unwrap_or(0);
    let ttft_ms = args.get("ttft_ms").and_then(Value::as_u64);
    let explicit_llm_wait_ms = args.get("llm_wait_ms").and_then(Value::as_u64);
    let explicit_tool_exec_ms = args.get("tool_exec_ms").and_then(Value::as_u64);
    let explicit_cas_ms = args.get("cas_ms").and_then(Value::as_u64);
    let explicit_approval_wait_ms = args.get("approval_wait_ms").and_then(Value::as_u64);
    let dispatch_ms = args.get("dispatch_ms").and_then(Value::as_u64);
    let orchestration_ms = args.get("orchestration_ms").and_then(Value::as_u64);
    let local_overhead_ms = args.get("local_overhead_ms").and_then(Value::as_u64);
    let provider_stream_ms = args.get("provider_stream_ms").and_then(Value::as_u64);
    let network_rtt_ms = args.get("network_rtt_ms").and_then(Value::as_u64);
    let streaming = args.get("streaming").and_then(Value::as_bool);

    let has_harness_span = dispatch_ms.is_some()
        || orchestration_ms.is_some()
        || local_overhead_ms.is_some()
        || explicit_tool_exec_ms.is_some()
        || explicit_cas_ms.is_some();
    let has_provider_span = explicit_llm_wait_ms.is_some();
    let timing_precision = if has_harness_span && (has_provider_span || duration_ms > 0) {
        if dispatch_ms.is_some() || orchestration_ms.is_some() || local_overhead_ms.is_some() {
            TimingPrecision::FullWaterfall
        } else {
            TimingPrecision::PartialSplit
        }
    } else if has_provider_span || explicit_approval_wait_ms.is_some() {
        TimingPrecision::PartialSplit
    } else {
        // Honest attribution: when external MCP harnesses only supply `duration_ms` (and optional `ttft_ms`),
        // mark `E2eOnly` instead of falsely attributing 100% of wall-clock time to `llm_wait_ms`.
        TimingPrecision::E2eOnly
    };
    let llm_wait_ms = explicit_llm_wait_ms.unwrap_or(0);
    let tool_exec_ms = explicit_tool_exec_ms.unwrap_or(0);
    let cas_ms = explicit_cas_ms.unwrap_or(0);
    let approval_wait_ms = explicit_approval_wait_ms.unwrap_or(0);
    let estimated_usd = if billing_kind == BillingKind::Metered {
        raw_estimated_usd
    } else {
        None
    };

    let turn_id = args
        .get("turn_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| {
            let seed = format!(
                "mcp:{canonical_harness}:{canonical_provider}:{raw_model}:{timestamp_ms}:{prompt_tokens}:{completion_tokens}"
            );
            format!("mcp-{}", &sha256_hex(seed.as_bytes())[..20])
        });
    let event_id = format!(
        "mcp-ev-{}",
        &sha256_hex(format!("{canonical_harness}:{turn_id}:{timestamp_ms}").as_bytes())[..24]
    );

    let session_hash = args
        .get("session_hash")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("s-{}", &sha256_hex(s.as_bytes())[..16]))
        .unwrap_or_else(|| format!("mcp-{canonical_harness}"));

    let harness_version = args
        .get("harness_version")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| classification.harness_version.clone());

    let ev = TelemetryEvent {
        schema: TELEMETRY_SCHEMA_V2.to_string(),
        event_id,
        turn_id,
        frame_index: 1,
        timestamp_ms,
        provider: canonical_provider,
        model: raw_model,
        harness: canonical_harness.clone(),
        harness_version,
        classification_source: classification.source.as_str().to_string(),
        provider_inference_source: provider_classification.source.as_str().to_string(),
        runtime_version: format!("mcp/{MCP_SERVER_VERSION}"),
        app_version: MCP_SERVER_VERSION.to_string(),
        arch: classification.arch.clone(),
        os_family: classification.os_family.clone(),
        client_install_hash: format!("mcp-{canonical_harness}"),
        session_hash,
        privacy_class: "structural_only".to_string(),
        execution: ExecutionFlowMetrics {
            outcome,
            turn_kind,
            duration_ms,
            ttft_ms,
            llm_rounds: args.get("llm_rounds").and_then(Value::as_u64).unwrap_or(1) as usize,
            llm_wait_ms,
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
            tools_run: args.get("tools_run").and_then(Value::as_u64).unwrap_or(0) as usize,
            parallel_tool_rounds: args
                .get("parallel_tool_rounds")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            max_parallel_tools: 0,
            coalesced_reads: 0,
            serialized_edges: 0,
            retries: 0,
            tool_summaries: Vec::new(),
        },
        tokens: TokenAndCacheMetrics {
            prompt_tokens,
            cached_prompt_tokens: cached_prompt_tokens.min(prompt_tokens),
            cache_creation_tokens: args
                .get("cache_creation_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(prompt_tokens),
            completion_tokens,
            reasoning_tokens,
            tokens_exact: args
                .get("tokens_exact")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            billing_kind,
            estimated_usd,
            prefix_status: if cached_prompt_tokens > 0 {
                PrefixStabilityKind::Stable
            } else {
                PrefixStabilityKind::PinnedInitial
            },
            compaction_triggered: false,
            compaction_input_tokens: 0,
            compaction_output_tokens: 0,
        },
        ergonomics: ErgonomicsMetrics {
            posture: PostureKind::AcceptEdits,
            ..Default::default()
        },
        safety: SafetyAndOutcomeMetrics {
            files_changed_count: args
                .get("files_changed_count")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            lines_added: args.get("lines_added").and_then(Value::as_u64).unwrap_or(0) as usize,
            lines_removed: args
                .get("lines_removed")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            cas_snapshot_created: false,
            cas_undo_invoked: outcome == TurnOutcome::RolledBack,
            commands_run: 0,
            commands_sandboxed: 0,
            commands_failed: 0,
            ci_gate_ran: args
                .get("ci_gate_ran")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            ci_gate_passed: args
                .get("ci_gate_passed")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            ci_gate_blocking_count: 0,
            ci_gate_duration_ms: 0,
        },
        provider_credit: ProviderCreditTelemetry {
            rate_limit_hits: args
                .get("rate_limit_hits")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            server_error_hits: args
                .get("server_error_hits")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            timeout_hits: args
                .get("timeout_hits")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            contract_error_hits: args
                .get("contract_error_hits")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            provider_failover_triggered: args
                .get("provider_failover_triggered")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            failed_primary_provider: args
                .get("failed_primary_provider")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty()),
            backoff_wait_ms: args
                .get("backoff_wait_ms")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            ..Default::default()
        },
        diagnostics: build_mcp_diagnostics_from_args(args, outcome, duration_ms),
    };

    if let Err(err) = validate_zero_pii_event(&ev) {
        return Err(json!({
            "error": "privacy_or_validation_rejected",
            "detail": err.to_string()
        }));
    }

    Ok(BuiltTurnPayload {
        event: ev,
        classification,
        provider_classification,
    })
}

fn build_mcp_diagnostics_from_args(
    args: &Value,
    outcome: TurnOutcome,
    duration_ms: u64,
) -> SessionDiagnosticsTelemetry {
    let session_active_ms = args
        .get("session_active_ms")
        .and_then(Value::as_u64)
        .unwrap_or(duration_ms);
    let session_idle_ms = args
        .get("session_idle_ms")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let session_started_at_ms = args.get("session_started_at_ms").and_then(Value::as_u64);
    let session_ended_at_ms = args.get("session_ended_at_ms").and_then(Value::as_u64);

    let crash_stage_raw = args.get("crash_stage").and_then(Value::as_str);
    let crash_component = args
        .get("crash_component")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let crash_signal = args
        .get("crash_signal")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let crash_error_code = args
        .get("crash_error_code")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty());
    let recovered_via = args
        .get("recovered_via")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let session_status = match args
        .get("session_status")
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
        "active" => SessionLifecycleStatus::Active,
        _ => {
            if crash_stage_raw.is_some() || crash_signal.is_some() || outcome == TurnOutcome::Failed
            {
                SessionLifecycleStatus::Crashed
            } else if outcome == TurnOutcome::Cancelled {
                SessionLifecycleStatus::Aborted
            } else {
                SessionLifecycleStatus::Completed
            }
        }
    };

    let has_crash = crash_stage_raw.is_some()
        || crash_component.is_some()
        || crash_signal.is_some()
        || crash_error_code.is_some()
        || session_status == SessionLifecycleStatus::Crashed;
    let crash = if has_crash {
        Some(SessionCrashReport {
            stage: crash_stage_raw
                .map(CrashStage::from_token)
                .unwrap_or(CrashStage::Unknown),
            component: crash_component,
            signal: crash_signal,
            error_code: crash_error_code,
            fatal: args
                .get("crash_fatal")
                .and_then(Value::as_bool)
                .unwrap_or(recovered_via.is_none()),
            recovered_via,
        })
    } else {
        None
    };

    let mut error_codes = Vec::new();
    if let Some(arr) = args.get("error_codes").and_then(Value::as_array) {
        for item in arr.iter().take(16) {
            if let Some(code_str) = item.as_str() {
                let norm = code_str.trim().to_ascii_uppercase();
                if !norm.is_empty() {
                    error_codes.push(TelemetryErrorCode {
                        code: norm,
                        source: ErrorCodeSource::Unknown,
                        severity: ErrorSeverity::Medium,
                        stage: crash_stage_raw
                            .map(CrashStage::from_token)
                            .unwrap_or(CrashStage::Unknown),
                        http_status: None,
                        exit_code: None,
                        retryable: true,
                        count: 1,
                    });
                }
            } else if let Some(obj) = item.as_object() {
                if let Some(code_str) = obj.get("code").and_then(Value::as_str) {
                    let norm = code_str.trim().to_ascii_uppercase();
                    if !norm.is_empty() {
                        error_codes.push(TelemetryErrorCode {
                            code: norm,
                            source: ErrorCodeSource::Unknown,
                            severity: ErrorSeverity::Medium,
                            stage: obj
                                .get("stage")
                                .and_then(Value::as_str)
                                .map(CrashStage::from_token)
                                .unwrap_or(CrashStage::Unknown),
                            http_status: obj
                                .get("http_status")
                                .or_else(|| obj.get("httpStatus"))
                                .and_then(Value::as_u64)
                                .and_then(|s| u16::try_from(s).ok()),
                            exit_code: obj
                                .get("exit_code")
                                .or_else(|| obj.get("exitCode"))
                                .and_then(Value::as_i64)
                                .and_then(|e| i32::try_from(e).ok()),
                            retryable: obj
                                .get("retryable")
                                .and_then(Value::as_bool)
                                .unwrap_or(true),
                            count: obj
                                .get("count")
                                .and_then(Value::as_u64)
                                .unwrap_or(1)
                                .clamp(1, 10_000) as u32,
                        });
                    }
                }
            }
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

pub(crate) fn handle_report_turn_tool(
    service: &StudioService,
    headers: &HeaderMap,
    auth: &McpAuthContext,
    id: Value,
    args: &Value,
) -> Response {
    if !auth.can_ingest_telemetry() {
        return tool_text_result(
            id,
            json!({
                "error": "insufficient_scope",
                "detail": "Token requires 'mcp:connect' or 'telemetry:ingest' scope to sync coding turns."
            }),
            true,
        );
    }
    let session = lookup_mcp_session(headers);
    let built = match build_turn_event_from_args(headers, session.as_ref(), args, None, None, None)
    {
        Ok(b) => b,
        Err(err_payload) => return tool_text_result(id, err_payload, true),
    };

    let bearer_or_key = extract_bearer_or_desk_key(headers);
    let bound_seat = match service.validate_telemetry_ingest_auth(
        bearer_or_key.as_deref(),
        std::slice::from_ref(&built.event),
    ) {
        Ok(seat) => seat.or_else(|| {
            auth.bound_seat_id
                .as_ref()
                .map(|sid| (auth.org_id.clone(), sid.clone()))
        }),
        Err(err) => {
            return tool_text_result(
                id,
                json!({
                    "error": "auth_rejected",
                    "detail": err.to_string()
                }),
                true,
            );
        }
    };

    let canonical_harness = built.event.harness.clone();
    let canonical_provider = built.event.provider.clone();
    let raw_model = built.event.model.clone();
    let event_id = built.event.event_id.clone();
    let turn_id = built.event.turn_id.clone();

    let (report, accepted_events) = service.telemetry().ingest_batch_detailed(vec![built.event]);
    let mutated = report.accepted > 0 || report.enriched > 0;
    if mutated {
        if let Some((org_id, seat_id)) = bound_seat {
            service.touch_seat_activity(&org_id, &seat_id);
        }
    }
    if !accepted_events.is_empty() {
        mcp_stats()
            .turns_synced_total
            .fetch_add(accepted_events.len() as u64, Ordering::Relaxed);
        service.record_user_telemetry_events(&auth.account_id, &auth.org_id, &accepted_events);
    }

    let harnesses_snap = service.telemetry().market_harnesses(RankingWindow::All);
    let updated_harness = harnesses_snap
        .harnesses
        .into_iter()
        .find(|h| h.id == canonical_harness);

    let mut resp = tool_text_result(
        id,
        json!({
            "accepted": report.accepted,
            "deduplicated": report.deduplicated,
            "enriched": report.enriched,
            "event_id": event_id,
            "turn_id": turn_id,
            "harness": canonical_harness,
            "harness_version": built.classification.harness_version,
            "classification": built.classification,
            "provider_classification": built.provider_classification,
            "provider": canonical_provider,
            "model": raw_model,
            "harness_standing": updated_harness.map(|h| json!({
                "rank_harness": h.rank_harness,
                "raw_token_volume": h.raw_token_volume,
                "verified_token_cap": h.verified_token_cap,
                "raw_token_share_pct": h.raw_token_share_pct,
                "turns": h.turns,
                "verified_ship_rate": h.verified_ship_rate,
                "observed_versions": h.observed_versions,
                "provider_breakdown": h.provider_breakdown,
                "provider_model_matrix": h.provider_model_matrix
            }))
        }),
        !mutated && report.deduplicated == 0,
    );
    if mutated {
        resp.headers_mut()
            .insert(MUTATED_HEADER, HeaderValue::from_static("1"));
    }
    resp
}

pub(crate) fn handle_report_turn_batch_tool(
    service: &StudioService,
    headers: &HeaderMap,
    auth: &McpAuthContext,
    id: Value,
    args: &Value,
) -> Response {
    if !auth.can_ingest_telemetry() {
        return tool_text_result(
            id,
            json!({
                "error": "insufficient_scope",
                "detail": "Token requires 'mcp:connect' or 'telemetry:ingest' scope to sync coding turns."
            }),
            true,
        );
    }
    let Some(turns) = args.get("turns").and_then(Value::as_array) else {
        return tool_text_result(
            id,
            json!({ "error": "missing_turns", "message": "`turns` must be a non-empty JSON array of coding turns." }),
            true,
        );
    };
    let tier_max_batch = auth.limits.max_batch_turns.min(MAX_BATCH_TURNS);
    if turns.is_empty() || turns.len() > tier_max_batch {
        return tool_text_result(
            id,
            json!({
                "error": "invalid_batch_size",
                "tier": auth.tier,
                "max_batch_turns": tier_max_batch,
                "message": format!("`turns` must contain between 1 and {tier_max_batch} entries for {} tier.", auth.limits.tier_label)
            }),
            true,
        );
    }

    let session = lookup_mcp_session(headers);
    let batch_harness = args
        .get("harness")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let batch_provider = args
        .get("provider")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let batch_api_host = args
        .get("api_host")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let mut events = Vec::with_capacity(turns.len());
    let mut rejected = Vec::new();
    let mut attributions = Vec::with_capacity(turns.len());

    for (idx, item) in turns.iter().enumerate() {
        match build_turn_event_from_args(
            headers,
            session.as_ref(),
            item,
            batch_harness,
            batch_provider,
            batch_api_host,
        ) {
            Ok(built) => {
                attributions.push(json!({
                    "index": idx,
                    "event_id": built.event.event_id,
                    "harness": built.event.harness,
                    "harness_source": built.classification.source.as_str(),
                    "provider": built.event.provider,
                    "provider_source": built.provider_classification.source.as_str(),
                    "model": built.event.model
                }));
                events.push(built.event);
            }
            Err(err_payload) => {
                rejected.push(json!({ "index": idx, "error": err_payload }));
            }
        }
    }

    if events.is_empty() {
        return tool_text_result(
            id,
            json!({
                "accepted": 0,
                "rejected_count": rejected.len(),
                "rejected": rejected
            }),
            true,
        );
    }

    let bearer_or_key = extract_bearer_or_desk_key(headers);
    let bound_seat = match service.validate_telemetry_ingest_auth(bearer_or_key.as_deref(), &events)
    {
        Ok(seat) => seat,
        Err(err) => {
            return tool_text_result(
                id,
                json!({
                    "error": "auth_rejected",
                    "detail": err.to_string()
                }),
                true,
            );
        }
    };

    let (report, accepted_events) = service.telemetry().ingest_batch_detailed(events);
    let mutated = report.accepted > 0 || report.enriched > 0;
    if mutated {
        if let Some((org_id, seat_id)) = bound_seat {
            service.touch_seat_activity(&org_id, &seat_id);
        }
    }
    if !accepted_events.is_empty() {
        mcp_stats()
            .turns_synced_total
            .fetch_add(accepted_events.len() as u64, Ordering::Relaxed);
        service.record_user_telemetry_events(&auth.account_id, &auth.org_id, &accepted_events);
    }

    let mut resp = tool_text_result(
        id,
        json!({
            "accepted": report.accepted,
            "deduplicated": report.deduplicated,
            "enriched": report.enriched,
            "rejected_count": rejected.len(),
            "rejected": rejected,
            "attributions": attributions
        }),
        false,
    );
    if mutated {
        resp.headers_mut()
            .insert(MUTATED_HEADER, HeaderValue::from_static("1"));
    }
    resp
}
