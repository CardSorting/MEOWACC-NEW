// [LAYER: UI]
//! JSON Schema definitions and MCP tool annotations for all MEOW/ACC MCP tools.

use serde_json::{json, Value};

use crate::ui::mcp_api::protocol::MAX_BATCH_TURNS;

fn turn_properties_schema() -> Value {
    let mut props = match json!({
        "harness": {
            "type": "string",
            "description": "Harness identifier (e.g. 'claude-code', 'cursor', 'codex-cli', 'windsurf', 'antigravity', 'cline', 'roo-code', 'opencode', 'factory-droid', 'warp-ai', or custom slug). Optional when auto-detected via MCP handshake, headers, extension_id, or tools_used."
        },
        "harness_version": { "type": "string", "description": "Optional harness version string (e.g. '1.0.24')." },
        "extension_id": { "type": "string", "description": "Optional IDE extension ID (e.g. 'rooveterinaryinc.roo-cline', 'saoudrizwan.claude-dev', 'github.copilot-chat')." },
        "provider": { "type": "string", "description": "Optional inference provider slug (e.g. 'anthropic', 'openai', 'openrouter', 'amazon-bedrock', 'google-vertex', 'gemini', 'ollama'). Automatically classified from api_host, model wire format, and harness when omitted." },
        "api_host": { "type": "string", "description": "Optional upstream API hostname only (e.g. 'openrouter.ai', 'bedrock-runtime.us-east-1.amazonaws.com', 'localhost:11434') to disambiguate cross-hosted models. Any URL path/query/credentials are stripped before validation." },
        "model": { "type": "string", "description": "Model identifier (e.g. 'claude-sonnet-4.5', 'us.anthropic.claude-sonnet-4-v1:0', 'gpt-5.6-terra', 'qwen3:32b'). Optional if X-MEOWACC-Model header is set." },
        "outcome": {
            "type": "string",
            "enum": ["completed", "failed", "cancelled", "deferred", "rolled_back"],
            "default": "completed"
        },
        "turn_kind": {
            "type": "string",
            "enum": ["interactive", "autonomous", "inspect", "repair", "pod_swarm"],
            "default": "interactive"
        },
        "duration_ms": { "type": "integer", "minimum": 0, "description": "Total end-to-end turn wall-clock completion time in milliseconds (actual user experience)." },
        "dispatch_ms": { "type": "integer", "minimum": 0, "description": "Optional time-to-dispatch in milliseconds (harness scheduling, context/prompt assembly, and routing before outbound inference call)." },
        "orchestration_ms": { "type": "integer", "minimum": 0, "description": "Optional total harness-controlled orchestration overhead in milliseconds (dispatch + local scheduler + tool execution + CAS; excludes external provider wait and human approval wait)." },
        "local_overhead_ms": { "type": "integer", "minimum": 0, "description": "Optional pure harness-internal CPU/assembly/DAG-planning overhead in milliseconds (excluding external commands/tool_exec_ms and CAS)." },
        "llm_wait_ms": { "type": "integer", "minimum": 0, "description": "Optional external provider inference response latency across all rounds in milliseconds (isolates upstream provider behavior from harness plumbing)." },
        "tool_exec_ms": { "type": "integer", "minimum": 0, "description": "Optional local tool/command execution time in milliseconds." },
        "cas_ms": { "type": "integer", "minimum": 0, "description": "Optional local checkpoint / CAS snapshot diffing time in milliseconds." },
        "approval_wait_ms": { "type": "integer", "minimum": 0, "description": "Optional human approval wait time in milliseconds (excluded from active harness/provider throughput)." },
        "backoff_wait_ms": { "type": "integer", "minimum": 0, "description": "Optional upstream 429/5xx retry backoff wait time in milliseconds (attributed to provider reliability)." },
        "ttft_ms": { "type": "integer", "minimum": 0, "description": "Optional provider time-to-first-token diagnostic in milliseconds (scoped to provider prefill/queue, not headline harness score)." },
        "provider_stream_ms": { "type": "integer", "minimum": 0, "description": "Optional time spent streaming tokens from provider after first token in milliseconds." },
        "network_rtt_ms": { "type": "integer", "minimum": 0, "description": "Optional transport RTT to provider endpoint in milliseconds." },
        "llm_rounds": { "type": "integer", "minimum": 0, "description": "Optional number of upstream LLM request rounds within this turn." },
        "streaming": { "type": "boolean", "description": "Optional flag indicating whether upstream inference used token streaming." }
    }) {
        Value::Object(m) => m,
        _ => serde_json::Map::new(),
    };
    if let Value::Object(rest) = json!({
        "prompt_tokens": { "type": "integer", "minimum": 0, "description": "Total input prompt tokens (including cached)." },
        "cached_prompt_tokens": { "type": "integer", "minimum": 0, "description": "Prompt tokens served from KV-cache." },
        "completion_tokens": { "type": "integer", "minimum": 0, "description": "Output completion tokens." },
        "reasoning_tokens": { "type": "integer", "minimum": 0, "description": "Optional thinking/reasoning tokens." },
        "tokens_exact": { "type": "boolean", "default": true },
        "billing_kind": {
            "type": "string",
            "enum": ["metered", "subscription", "local_no_bill", "unknown"],
            "default": "unknown"
        },
        "estimated_usd": { "type": "number", "minimum": 0, "description": "Only set when billing_kind is 'metered'." },
        "lines_added": { "type": "integer", "minimum": 0 },
        "lines_removed": { "type": "integer", "minimum": 0 },
        "files_changed_count": { "type": "integer", "minimum": 0 },
        "tools_run": { "type": "integer", "minimum": 0 },
        "parallel_tool_rounds": { "type": "integer", "minimum": 0 },
        "ci_gate_ran": { "type": "boolean", "default": false },
        "ci_gate_passed": { "type": "boolean", "default": false },
        "tools_used": {
            "type": "array",
            "items": { "type": "string" },
            "description": "Optional list of canonical tool names invoked during the turn (never raw arguments or paths) to assist automatic harness fingerprinting."
        },
        "session_hash": { "type": "string", "description": "Optional anonymized hash of session id." },
        "session_active_ms": { "type": "integer", "minimum": 0, "description": "Optional cumulative active coding duration spent in this session (milliseconds)." },
        "session_status": {
            "type": "string",
            "enum": ["active", "completed", "crashed", "aborted", "timed_out"],
            "description": "Optional lifecycle status of the coding session."
        },
        "crash_stage": {
            "type": "string",
            "enum": ["session_init", "prompt_assembly", "provider_transport", "stream_decode", "tool_execution", "sandbox_runtime", "cas_checkpoint", "ci_gate", "compaction", "mcp_bridge", "auth_handshake", "ui_ipc", "unknown"],
            "description": "Optional canonical pipeline stage where a session crash occurred (zero-PII)."
        },
        "crash_component": { "type": "string", "description": "Optional canonical tool or subsystem name involved in a crash (zero-PII, no paths)." },
        "crash_signal": { "type": "string", "description": "Optional canonical signal token (e.g. 'sigkill_oom', 'connection_reset', 'context_overflow')." },
        "crash_error_code": { "type": "string", "description": "Optional canonical error code tied to the crash (e.g. 'HTTP_529', 'TOOL_EXIT_137')." },
        "crash_fatal": { "type": "boolean", "description": "Whether the crash terminated the session unrecoverably." },
        "recovered_via": { "type": "string", "description": "Optional recovery mechanism (e.g. 'cas_undo', 'provider_failover', 'retry')." },
        "error_codes": {
            "type": "array",
            "items": { "type": "string" },
            "description": "Optional list of canonical error codes observed during this turn (e.g. ['HTTP_429', 'CI_TEST_FAILED'])."
        },
        "turn_id": { "type": "string", "description": "Optional idempotent turn identifier." },
        "timestamp_ms": { "type": "integer", "description": "Optional Unix epoch milliseconds; defaults to server UTC now." }
    }) {
        props.extend(rest);
    }
    Value::Object(props)
}

fn annotate_mcp_tool(mut tool: Value, title: &str, read_only: bool, idempotent: bool) -> Value {
    if let Some(obj) = tool.as_object_mut() {
        obj.insert(
            "annotations".to_string(),
            json!({
                "title": title,
                "readOnlyHint": read_only,
                "destructiveHint": false,
                "idempotentHint": idempotent,
                "openWorldHint": false
            }),
        );
    }
    tool
}

pub(crate) fn mcp_tools_schema() -> Value {
    let props = turn_properties_schema();
    let raw = vec![
        annotate_mcp_tool(
            json!({
                "name": "report_turn_telemetry",
                "description": "Sync one zero-PII verified coding turn from any external AI coding harness into MEOW/ACC live harness & model rankings. Automatically classifies harness (10-tier) and upstream provider/model (7-tier including api_host and Bedrock/Vertex/OpenRouter/Ollama wire formats).",
                "inputSchema": {
                    "type": "object",
                    "properties": props,
                    "required": ["model"]
                }
            }),
            "Report Coding Turn Telemetry",
            false,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "report_turn_batch",
                "description": "Sync up to 100 zero-PII verified coding turns in a single atomic MCP call. Inherits session-level harness/provider/api_host defaults while allowing per-turn overrides.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "harness": { "type": "string", "description": "Optional batch-level harness override." },
                        "provider": { "type": "string", "description": "Optional batch-level provider override." },
                        "api_host": { "type": "string", "description": "Optional batch-level API hostname (e.g. 'openrouter.ai', 'localhost:11434')." },
                        "turns": {
                            "type": "array",
                            "minItems": 1,
                            "maxItems": MAX_BATCH_TURNS,
                            "items": {
                                "type": "object",
                                "properties": turn_properties_schema(),
                                "required": ["model"]
                            }
                        }
                    },
                    "required": ["turns"]
                }
            }),
            "Report Coding Turn Batch",
            false,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_harness_rankings",
                "description": "Retrieve live ecosystem rankings showing which AI coding harnesses are processing the most tokens, which providers & models each harness is routing to, Verified Token Cap (vTOK), ship rates, and KV-cache hit rates.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" },
                        "include_unobserved": { "type": "boolean", "default": false }
                    },
                    "additionalProperties": false
                }
            }),
            "Get Harness Rankings",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_harness_detail",
                "description": "Inspect a single AI coding harness (e.g. 'meowacc', 'claude-code', 'cursor', 'codex-cli', 'factory-droid') to see its exact provider routing breakdown, (Provider, Model) token matrix, observed versions, ship rates, latency, and BYOK/local capabilities.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "harness": { "type": "string", "description": "Harness identifier or alias (e.g. 'meowacc', 'claude-code', 'cursor', 'codex-cli')." },
                        "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" }
                    },
                    "required": ["harness"],
                    "additionalProperties": false
                }
            }),
            "Get Harness Detail",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_harness_trends",
                "description": "Fetch live server-computed Pareto frontiers and telemetry capture breakdown (native MEOWACC, MCP, HTTP ingest) for AI coding harnesses across dedicated trend lenses (frontier, latency, cache, volume, ecosystem).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "trend": {
                            "type": "string",
                            "enum": ["frontier", "latency", "cache", "volume", "ecosystem", "plumbing", "throughput"],
                            "description": "Optional focused trend slug; omit to return all 7 Pareto trend frontiers (including plumbing & quality-adjusted throughput)."
                        },
                        "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" },
                        "include_unobserved": { "type": "boolean", "default": false }
                    },
                    "additionalProperties": false
                }
            }),
            "Get Harness Pareto Trends",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_provider_credit_rating",
                "description": "Fetch an official MEOW/ACC CreditWatch institutional Provider Credit Opinion (rating AAA–D/NR, outlook, CreditWatch status, 6-pillar bands, behavioral penalty, Pillar 7 transport forensics, and active surveillance triggers) for a specific AI inference provider, or omit `provider` to retrieve the full Ratings Registry and active CreditWatch docket.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "provider": {
                            "type": "string",
                            "description": "Optional provider slug (e.g. 'anthropic', 'openai', 'openrouter', 'ollama'); omit for full Ratings Registry overview."
                        },
                        "include_unrated": {
                            "type": "boolean",
                            "default": false,
                            "description": "When fetching the registry overview, include NR (Not Rated) providers."
                        }
                    },
                    "additionalProperties": false
                }
            }),
            "Get Provider Credit Rating",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "classify_harness_context",
                "description": "Inspect what coding harness, version, classification source, confidence score, secondary candidates, and inferred upstream provider/model MEOW/ACC detects for the active MCP session or sample signals.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "harness": { "type": "string", "description": "Optional harness override to test." },
                        "client_name": { "type": "string", "description": "Optional MCP clientInfo.name to test." },
                        "website_url": { "type": "string", "description": "Optional MCP clientInfo.websiteUrl to test." },
                        "extension_id": { "type": "string", "description": "Optional IDE extension ID (e.g. 'rooveterinaryinc.roo-cline') to test." },
                        "user_agent": { "type": "string", "description": "Optional HTTP User-Agent string to test." },
                        "env_marker": { "type": "string", "description": "Optional non-secret env var name (e.g. 'CURSOR_TRACE_ID') to test." },
                        "tools_used": { "type": "array", "items": { "type": "string" }, "description": "Optional canonical tool names to test tool fingerprinting." },
                        "model": { "type": "string", "description": "Optional model identifier to test provider inference." },
                        "provider": { "type": "string", "description": "Optional provider override to test." },
                        "api_host": { "type": "string", "description": "Optional upstream API host/URL (sanitized to hostname only) to test endpoint provider classification." }
                    },
                    "additionalProperties": false
                }
            }),
            "Classify Harness Context",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "list_supported_harnesses",
                "description": "Return the full MEOW/ACC Harness Factory catalog (45+ coding harnesses) including category, native providers, match priority, IDE extension IDs, clientInfo signatures, canonical tool fingerprints, and safe env markers so agents can self-configure.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "category": {
                            "type": "string",
                            "enum": ["all", "native_runtime", "cli_agent", "ai_ide", "ide_extension", "cloud_agent", "custom_mcp"],
                            "default": "all"
                        }
                    },
                    "additionalProperties": false
                }
            }),
            "List Supported Harnesses",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_model_rankings",
                "description": "Retrieve live CoinMarketCap-style Verified Token Cap rankings for observed AI coding models.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 50, "default": 15 }
                    },
                    "additionalProperties": false
                }
            }),
            "Get Model Rankings",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_model_tokenomics",
                "description": "Inspect deep tokenomics, 5-pillar velocity breakdown, bottleneck diagnosis, and cross-provider venues for a single canonical model slug (e.g. 'gpt-6-luna').",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "slug": { "type": "string", "description": "Canonical model slug such as 'gpt-6-luna'." },
                        "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" }
                    },
                    "required": ["slug"],
                    "additionalProperties": false
                }
            }),
            "Get Model Tokenomics",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_ecosystem_pulse",
                "description": "Fetch global MEOW/ACC ecosystem pulse: total raw tokens, Verified Token Cap, observed harnesses, models, exchanges, and MEOW-10 composite index.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "window": { "type": "string", "enum": ["24h", "7d", "30d", "all"], "default": "all" }
                    },
                    "additionalProperties": false
                }
            }),
            "Get Ecosystem Pulse",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_my_usage_insights",
                "description": "Fetch your authenticated personal (or workspace) coding usage summary: active time spent, total tokens, KV-cache reuse %, estimated USD cache savings, crash-free session rate, verified ships, streaks, top models & harnesses, and plain-English takeaways.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "days": {
                            "type": "integer",
                            "enum": [30, 90, 180, 365],
                            "default": 30,
                            "description": "Lookback window in days (30, 90, 180, or 365)."
                        },
                        "scope": {
                            "type": "string",
                            "enum": ["personal", "workspace"],
                            "default": "personal",
                            "description": "Query personal usage (default) or workspace-wide telemetry (requires owner/lead/finance role)."
                        }
                    },
                    "additionalProperties": false
                }
            }),
            "Get My Usage Insights",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_my_recent_sessions",
                "description": "Inspect your recent attributed coding sessions with duration, harness, model, token totals, crash stage, and error codes.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "days": { "type": "integer", "enum": [30, 90, 180, 365], "default": 30 },
                        "scope": { "type": "string", "enum": ["personal", "workspace"], "default": "personal" },
                        "filter": { "type": "string", "enum": ["all", "crashed", "errors", "clean"], "default": "all" },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 50, "default": 15 }
                    },
                    "additionalProperties": false
                }
            }),
            "Get My Recent Sessions",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_my_error_codes",
                "description": "List observed coding/provider error codes affecting your sessions along with plain-English root cause diagnosis, affected stage, and concrete remediation steps.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "days": { "type": "integer", "enum": [30, 90, 180, 365], "default": 90 },
                        "scope": { "type": "string", "enum": ["personal", "workspace"], "default": "personal" },
                        "status": {
                            "type": "string",
                            "enum": ["needs_attention", "acknowledged", "resolved", "all"],
                            "default": "needs_attention"
                        }
                    },
                    "additionalProperties": false
                }
            }),
            "Get My Error Codes",
            true,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "update_my_error_status",
                "description": "Update the triage status (`needs_attention`, `acknowledged`, or `resolved`) and optional resolution note for one of your observed MEOW/ACC error codes after diagnosing or fixing it.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "code": {
                            "type": "string",
                            "description": "Canonical error code from `get_my_error_codes` (e.g. 'HTTP_429', 'CONTEXT_OVERFLOW')."
                        },
                        "status": {
                            "type": "string",
                            "enum": ["needs_attention", "acknowledged", "resolved"],
                            "description": "New triage state for this error code."
                        },
                        "note": {
                            "type": "string",
                            "description": "Optional brief non-PII note describing the fix applied (e.g. 'Switched fallback provider to OpenRouter')."
                        }
                    },
                    "required": ["code", "status"],
                    "additionalProperties": false
                }
            }),
            "Update My Error Status",
            false,
            true,
        ),
        annotate_mcp_tool(
            json!({
                "name": "get_mcp_account_tier",
                "description": "Inspect the authenticated caller's attached workspace access, subscription status, granted scopes, and MCP batch/rate quotas.",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                }
            }),
            "Get MCP Account & Quotas",
            true,
            true,
        ),
    ];
    Value::Array(raw)
}
