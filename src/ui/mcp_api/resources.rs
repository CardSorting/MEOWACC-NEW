// [LAYER: UI]
//! MCP `resources/read` handler serving account insights, session history, error codes,
//! MCP transport telemetry, harness/model rankings, and CreditWatch overviews.

use std::sync::atomic::Ordering;

use axum::response::Response;
use serde_json::{json, Value};

use crate::core::StudioService;
use crate::domain::{AccountInsightsQuery, McpAuthContext, RankingWindow};
use crate::ui::mcp_api::protocol::{
    mcp_auth_to_principal, mcp_stats, redact_outbound_json, rpc_err, rpc_ok, truncate_utf8_bytes,
    MAX_MCP_TOOL_OUTPUT_BYTES,
};

pub(crate) fn handle_resource_read(
    service: &StudioService,
    auth: &McpAuthContext,
    id: Value,
    params: &Value,
) -> Response {
    mcp_stats()
        .resource_reads_total
        .fetch_add(1, Ordering::Relaxed);
    let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
    let payload = match uri {
        "meowacc://mcp/telemetry" => mcp_stats().snapshot(),
        "meowacc://account/insights" => {
            let principal = mcp_auth_to_principal(auth);
            let query = AccountInsightsQuery {
                days: Some(30),
                ..Default::default()
            };
            match service.build_account_insights(&principal, &query) {
                Ok(ins) => serde_json::to_value(ins).unwrap_or_else(|_| json!({})),
                Err(err) => return rpc_err(id, -32000, format!("insights error: {err}")),
            }
        }
        "meowacc://account/sessions" => {
            let principal = mcp_auth_to_principal(auth);
            let query = AccountInsightsQuery {
                days: Some(30),
                ..Default::default()
            };
            match service.build_account_insights(&principal, &query) {
                Ok(ins) => json!({
                    "scope": ins.scope,
                    "window_days": ins.window_days,
                    "total_sessions": ins.kpis.total_sessions,
                    "crash_free_session_rate_pct": ins.kpis.crash_free_session_rate_pct,
                    "sessions": ins.recent_sessions
                }),
                Err(err) => return rpc_err(id, -32000, format!("sessions error: {err}")),
            }
        }
        "meowacc://account/errors" => {
            let principal = mcp_auth_to_principal(auth);
            let query = AccountInsightsQuery {
                days: Some(90),
                ..Default::default()
            };
            match service.build_account_insights(&principal, &query) {
                Ok(ins) => json!({
                    "scope": ins.scope,
                    "window_days": ins.window_days,
                    "open_error_codes_count": ins.kpis.open_error_codes_count,
                    "error_codes": ins.error_codes
                }),
                Err(err) => return rpc_err(id, -32000, format!("errors error: {err}")),
            }
        }
        "meowacc://rankings/harnesses" => {
            serde_json::to_value(service.telemetry().market_harnesses(RankingWindow::All))
                .unwrap_or_else(|_| json!({}))
        }
        "meowacc://rankings/harnesses/trends" => serde_json::to_value(
            service
                .telemetry()
                .market_harness_trends(RankingWindow::All, None),
        )
        .unwrap_or_else(|_| json!({})),
        "meowacc://rankings/models" => {
            let snap = service.telemetry().market_snapshot(RankingWindow::All);
            json!({
                "window": snap.window,
                "revision": snap.schedule.revision,
                "assets": snap.assets
            })
        }
        "meowacc://rankings/global" => {
            let snap = service.telemetry().market_snapshot(RankingWindow::All);
            json!({
                "window": snap.window,
                "revision": snap.schedule.revision,
                "global": snap.global
            })
        }
        "meowacc://creditwatch/overview" => {
            serde_json::to_value(service.creditwatch().overview()).unwrap_or_else(|_| json!({}))
        }
        _ => return rpc_err(id, -32602, format!("unknown resource uri '{uri}'")),
    };

    let safe = redact_outbound_json(&payload);
    let raw_text = serde_json::to_string_pretty(&safe).unwrap_or_else(|_| safe.to_string());
    let (text, was_truncated) = truncate_utf8_bytes(&raw_text, MAX_MCP_TOOL_OUTPUT_BYTES);
    if was_truncated {
        mcp_stats()
            .truncated_responses_total
            .fetch_add(1, Ordering::Relaxed);
    }
    rpc_ok(
        id,
        json!({
            "contents": [
                {
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": text
                }
            ]
        }),
    )
}
