// [LAYER: UI]
//! MCP `tools/call` dispatcher handling personal insights, error triage, harness rankings,
//! harness classification, CreditWatch ratings, model tokenomics, and ecosystem pulse tools.

use std::sync::atomic::Ordering;

use axum::{http::HeaderMap, response::Response};
use serde_json::{json, Value};

use crate::core::{is_valid_harness_trend_slug, StudioService};
use crate::domain::{
    canonical_model_slug, classify_harness, classify_provider_and_model,
    global_ranking_harness_factory, AccountInsightsQuery, CreditRating, ErrorResolutionStatus,
    HarnessClassificationSignals, McpAuthContext, ProviderClassificationSignals,
};
use crate::ui::mcp_api::protocol::{
    extract_api_host_header, extract_client_name_header, extract_explicit_harness_header,
    extract_extension_id_header, extract_header_token, extract_origin_or_referer,
    extract_provider_header_hint, extract_title_header, extract_tools_used, lookup_mcp_session,
    mcp_auth_to_principal, mcp_stats, parse_window_arg, rpc_err, tool_text_result,
};
use crate::ui::mcp_api::tools_telemetry::{handle_report_turn_batch_tool, handle_report_turn_tool};

pub(crate) fn handle_tool_call(
    service: &StudioService,
    headers: &HeaderMap,
    auth: &McpAuthContext,
    id: Value,
    params: &Value,
) -> Response {
    mcp_stats().tool_calls_total.fetch_add(1, Ordering::Relaxed);
    let Some(name) = params
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return rpc_err(id, -32602, "tools/call requires non-empty string 'name'");
    };
    let args = match params.get("arguments") {
        None | Some(Value::Null) => json!({}),
        Some(v) if v.is_object() => v.clone(),
        Some(_) => {
            return rpc_err(id, -32602, "tools/call 'arguments' must be a JSON object");
        }
    };

    match name {
        "report_turn_telemetry" => handle_report_turn_tool(service, headers, auth, id, &args),
        "report_turn_batch" => handle_report_turn_batch_tool(service, headers, auth, id, &args),
        "get_my_usage_insights" => {
            let principal = mcp_auth_to_principal(auth);
            let days = args
                .get("days")
                .and_then(Value::as_u64)
                .and_then(|d| u32::try_from(d).ok())
                .unwrap_or(30);
            let scope = args
                .get("scope")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase());
            let query = AccountInsightsQuery {
                days: Some(days),
                scope,
                ..Default::default()
            };
            match service.build_account_insights(&principal, &query) {
                Ok(ins) => tool_text_result(
                    id,
                    json!({
                        "schema": ins.schema,
                        "scope": ins.scope,
                        "window_days": ins.window_days,
                        "has_personal_data": ins.has_personal_data,
                        "health_grade": ins.health_grade,
                        "headline_story": ins.headline_story,
                        "kpis": ins.kpis,
                        "takeaways": ins.takeaways,
                        "top_models": ins.models.into_iter().take(8).collect::<Vec<_>>(),
                        "top_harnesses": ins.harnesses.into_iter().take(8).collect::<Vec<_>>(),
                        "crash_locations": ins.crash_locations,
                        "open_error_codes_count": ins.kpis.open_error_codes_count,
                        "dashboard_url": "https://meowacc.com/account/insights"
                    }),
                    false,
                ),
                Err(err) => tool_text_result(
                    id,
                    json!({ "error": "insights_unavailable", "detail": err.to_string() }),
                    true,
                ),
            }
        }
        "get_my_recent_sessions" => {
            let principal = mcp_auth_to_principal(auth);
            let days = args
                .get("days")
                .and_then(Value::as_u64)
                .and_then(|d| u32::try_from(d).ok())
                .unwrap_or(30);
            let scope = args
                .get("scope")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase());
            let filter = args
                .get("filter")
                .and_then(Value::as_str)
                .unwrap_or("all")
                .trim()
                .to_ascii_lowercase();
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(15)
                .clamp(1, 50) as usize;
            let query = AccountInsightsQuery {
                days: Some(days),
                scope,
                limit: Some(50),
                ..Default::default()
            };
            match service.build_account_insights(&principal, &query) {
                Ok(ins) => {
                    let sessions: Vec<_> = ins
                        .recent_sessions
                        .into_iter()
                        .filter(|s| match filter.as_str() {
                            "crashed" => s.crashed,
                            "errors" => !s.error_codes.is_empty(),
                            "clean" => !s.crashed && s.error_codes.is_empty(),
                            _ => true,
                        })
                        .take(limit)
                        .collect();
                    tool_text_result(
                        id,
                        json!({
                            "scope": ins.scope,
                            "window_days": ins.window_days,
                            "filter": filter,
                            "returned": sessions.len(),
                            "total_sessions": ins.kpis.total_sessions,
                            "crash_free_session_rate_pct": ins.kpis.crash_free_session_rate_pct,
                            "sessions": sessions
                        }),
                        false,
                    )
                }
                Err(err) => tool_text_result(
                    id,
                    json!({ "error": "sessions_unavailable", "detail": err.to_string() }),
                    true,
                ),
            }
        }
        "get_my_error_codes" => {
            let principal = mcp_auth_to_principal(auth);
            let days = args
                .get("days")
                .and_then(Value::as_u64)
                .and_then(|d| u32::try_from(d).ok())
                .unwrap_or(90);
            let scope = args
                .get("scope")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase());
            let status_filter = args
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("needs_attention")
                .trim()
                .to_ascii_lowercase();
            let query = AccountInsightsQuery {
                days: Some(days),
                scope,
                ..Default::default()
            };
            match service.build_account_insights(&principal, &query) {
                Ok(ins) => {
                    let target_status = ErrorResolutionStatus::from_token(&status_filter);
                    let codes: Vec<_> = ins
                        .error_codes
                        .into_iter()
                        .filter(|c| match target_status {
                            Some(st) => c.resolution_status == st,
                            None => true,
                        })
                        .collect();
                    tool_text_result(
                        id,
                        json!({
                            "scope": ins.scope,
                            "window_days": ins.window_days,
                            "status": status_filter,
                            "count": codes.len(),
                            "error_codes": codes,
                            "triage_url": "https://meowacc.com/account/insights"
                        }),
                        false,
                    )
                }
                Err(err) => tool_text_result(
                    id,
                    json!({ "error": "error_codes_unavailable", "detail": err.to_string() }),
                    true,
                ),
            }
        }
        "update_my_error_status" => {
            let principal = mcp_auth_to_principal(auth);
            let code = args
                .get("code")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let status = args
                .get("status")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let note = args
                .get("note")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let (Some(code), Some(status)) = (code, status) else {
                return tool_text_result(
                    id,
                    json!({
                        "error": "missing_arguments",
                        "detail": "Both `code` and `status` (`needs_attention`, `acknowledged`, or `resolved`) are required."
                    }),
                    true,
                );
            };
            match service.update_personal_error_code_status(&principal, code, status, note) {
                Ok(updated) => tool_text_result(
                    id,
                    json!({
                        "ok": true,
                        "error_code": updated,
                        "triage_url": "https://meowacc.com/account/insights"
                    }),
                    false,
                ),
                Err(err) => tool_text_result(
                    id,
                    json!({
                        "error": "error_status_update_failed",
                        "detail": err.to_string()
                    }),
                    true,
                ),
            }
        }
        "get_mcp_account_tier" => tool_text_result(
            id,
            json!({
                "authenticated": true,
                "account_id": auth.account_id,
                "display_name": auth.display_name,
                "org_id": auth.org_id,
                "org_name": auth.org_name,
                "tier": auth.tier,
                "tier_label": auth.limits.tier_label,
                "subscription_status": auth.subscription_status,
                "tier_subscribed": auth.tier_subscribed,
                "role": auth.role,
                "scopes": auth.scopes,
                "limits": auth.limits,
                "bound_seat_id": auth.bound_seat_id
            }),
            false,
        ),
        "get_harness_rankings" => {
            let win = parse_window_arg(&args);
            let include_unobserved = args
                .get("include_unobserved")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let mut resp = service.telemetry().market_harnesses(win);
            if !include_unobserved {
                resp.harnesses.retain(|h| h.observed_live);
            }
            tool_text_result(
                id,
                serde_json::to_value(resp).unwrap_or_else(|_| json!({})),
                false,
            )
        }
        "get_harness_trends" => {
            let win = parse_window_arg(&args);
            let trend_opt = args
                .get("trend")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(t) = trend_opt {
                if !is_valid_harness_trend_slug(t) {
                    return tool_text_result(
                        id,
                        json!({
                            "error": "unknown_trend",
                            "trend": t,
                            "supported_trends": ["frontier", "latency", "cache", "volume", "ecosystem"]
                        }),
                        true,
                    );
                }
            }
            let include_unobserved = args
                .get("include_unobserved")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let mut resp = service.telemetry().market_harness_trends(win, trend_opt);
            if !include_unobserved {
                resp.harnesses.retain(|h| h.observed_live);
            }
            tool_text_result(
                id,
                serde_json::to_value(resp).unwrap_or_else(|_| json!({})),
                false,
            )
        }
        "get_provider_credit_rating" => {
            let provider_opt = args
                .get("provider")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(pid) = provider_opt {
                match service.creditwatch().provider_profile(pid) {
                    Ok(profile) => tool_text_result(
                        id,
                        serde_json::to_value(profile).unwrap_or_else(|_| json!({})),
                        false,
                    ),
                    Err(err) => tool_text_result(
                        id,
                        json!({ "error": "provider_not_found", "provider": pid, "detail": err.to_string() }),
                        true,
                    ),
                }
            } else {
                let include_unrated = args
                    .get("include_unrated")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let mut overview = service.creditwatch().overview();
                if !include_unrated {
                    overview
                        .registry
                        .retain(|r| r.current_rating != CreditRating::NR);
                }
                tool_text_result(
                    id,
                    serde_json::to_value(overview).unwrap_or_else(|_| json!({})),
                    false,
                )
            }
        }
        "get_harness_detail" => {
            let raw_harness = args
                .get("harness")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if raw_harness.is_empty() {
                return tool_text_result(
                    id,
                    json!({ "error": "missing_harness", "message": "Provide a harness slug such as 'meowacc', 'claude-code', or 'cursor'." }),
                    true,
                );
            }
            let win = parse_window_arg(&args);
            let needle = global_ranking_harness_factory().normalize_harness_id(raw_harness);
            let resp = service.telemetry().market_harnesses(win);
            match resp.harnesses.into_iter().find(|h| h.id == needle) {
                Some(harness) => tool_text_result(
                    id,
                    json!({ "window": resp.window, "harness": harness }),
                    false,
                ),
                None => tool_text_result(
                    id,
                    json!({ "error": "harness_not_found", "harness": needle }),
                    true,
                ),
            }
        }
        "classify_harness_context" => {
            let session = lookup_mcp_session(headers);
            let explicit_arg = args.get("harness").and_then(Value::as_str);
            let explicit_header = extract_explicit_harness_header(headers)
                .or_else(|| session.as_ref().and_then(|s| s.header_harness.clone()));
            let extension_id = args
                .get("extension_id")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| extract_extension_id_header(headers))
                .or_else(|| session.as_ref().and_then(|s| s.extension_id.clone()));
            let client_name = args
                .get("client_name")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| session.as_ref().and_then(|s| s.client_name.clone()));
            let website_url = args
                .get("website_url")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| session.as_ref().and_then(|s| s.client_website_url.clone()));
            let user_agent = args
                .get("user_agent")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| extract_header_token(headers, "user-agent"))
                .or_else(|| session.as_ref().and_then(|s| s.user_agent.clone()));
            let sec_ch_ua = extract_header_token(headers, "sec-ch-ua")
                .or_else(|| session.as_ref().and_then(|s| s.sec_ch_ua.clone()));
            let origin_or_referer = extract_origin_or_referer(headers)
                .or_else(|| session.as_ref().and_then(|s| s.origin_or_referer.clone()));
            let x_title = extract_title_header(headers)
                .or_else(|| session.as_ref().and_then(|s| s.x_title.clone()));
            let env_marker = args
                .get("env_marker")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| extract_header_token(headers, "x-meowacc-env-marker"))
                .or_else(|| session.as_ref().and_then(|s| s.env_marker.clone()));
            let cap_refs: Vec<&str> = session
                .as_ref()
                .map(|s| s.capability_keys.iter().map(String::as_str).collect())
                .unwrap_or_default();
            let tools_used_owned = extract_tools_used(&args);
            let tools_used_refs: Vec<&str> = tools_used_owned.iter().map(String::as_str).collect();

            let classified = classify_harness(&HarnessClassificationSignals {
                explicit_arg,
                explicit_header: explicit_header.as_deref(),
                extension_id: extension_id.as_deref(),
                mcp_client_name: client_name.as_deref(),
                mcp_client_title: session.as_ref().and_then(|s| s.client_title.as_deref()),
                mcp_client_description: session
                    .as_ref()
                    .and_then(|s| s.client_description.as_deref()),
                mcp_client_website_url: website_url.as_deref(),
                mcp_client_version: session.as_ref().and_then(|s| s.client_version.as_deref()),
                mcp_capability_keys: &cap_refs,
                x_client_name: extract_client_name_header(headers)
                    .or_else(|| session.as_ref().and_then(|s| s.x_client_name.clone()))
                    .as_deref(),
                user_agent: user_agent.as_deref(),
                sec_ch_ua: sec_ch_ua.as_deref(),
                sec_ch_ua_platform: extract_header_token(headers, "sec-ch-ua-platform")
                    .or_else(|| session.as_ref().and_then(|s| s.sec_ch_ua_platform.clone()))
                    .as_deref(),
                x_stainless_os: extract_header_token(headers, "x-stainless-os")
                    .or_else(|| session.as_ref().and_then(|s| s.x_stainless_os.clone()))
                    .as_deref(),
                x_stainless_arch: extract_header_token(headers, "x-stainless-arch")
                    .or_else(|| session.as_ref().and_then(|s| s.x_stainless_arch.clone()))
                    .as_deref(),
                origin_or_referer: origin_or_referer.as_deref(),
                x_title: x_title.as_deref(),
                env_marker: env_marker.as_deref(),
                runtime_version: None,
                tool_names: &tools_used_refs,
            });
            let model_hint = args
                .get("model")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| extract_header_token(headers, "x-meowacc-model"))
                .or_else(|| session.as_ref().and_then(|s| s.default_model.clone()));
            let provider_hint = args
                .get("provider")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| extract_header_token(headers, "x-meowacc-provider"))
                .or_else(|| session.as_ref().and_then(|s| s.default_provider.clone()));
            let api_host_hint = args
                .get("api_host")
                .or_else(|| args.get("provider_base_url"))
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .or_else(|| extract_api_host_header(headers))
                .or_else(|| session.as_ref().and_then(|s| s.default_api_host.clone()));
            let prov_hdr_hint = extract_provider_header_hint(headers).or_else(|| {
                session
                    .as_ref()
                    .and_then(|s| s.provider_header_hint.clone())
            });
            let provider_cls = model_hint.as_deref().map(|m| {
                classify_provider_and_model(&ProviderClassificationSignals {
                    harness_id: &classified.harness_id,
                    explicit_provider: provider_hint.as_deref(),
                    api_host: api_host_hint.as_deref(),
                    provider_header_hint: prov_hdr_hint.as_deref(),
                    raw_model: m,
                })
            });
            tool_text_result(
                id,
                json!({
                    "session_matched": session.is_some(),
                    "session_initial": session.map(|s| s.initial_classification),
                    "classification": classified,
                    "provider_classification": provider_cls,
                    "inferred_provider": provider_cls.as_ref().map(|p| p.provider_id.clone()),
                    "model_slug": model_hint.as_deref().map(canonical_model_slug)
                }),
                false,
            )
        }
        "list_supported_harnesses" => {
            let cat_filter = args
                .get("category")
                .and_then(Value::as_str)
                .unwrap_or("all")
                .trim()
                .to_ascii_lowercase();
            let mut catalog = global_ranking_harness_factory().catalog();
            if cat_filter != "all" && !cat_filter.is_empty() {
                catalog.retain(|d| d.category_slug == cat_filter);
            }
            tool_text_result(
                id,
                json!({
                    "total_supported": catalog.len(),
                    "category": cat_filter,
                    "harnesses": catalog
                }),
                false,
            )
        }
        "get_model_rankings" => {
            let win = parse_window_arg(&args);
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(15)
                .clamp(1, 50) as usize;
            let snap = service.telemetry().market_snapshot(win);
            let assets: Vec<_> = snap.assets.into_iter().take(limit).collect();
            tool_text_result(
                id,
                json!({
                    "window": snap.window,
                    "observed_models": assets.len(),
                    "assets": assets
                }),
                false,
            )
        }
        "get_model_tokenomics" => {
            let raw_slug = args
                .get("slug")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if raw_slug.is_empty() {
                return tool_text_result(
                    id,
                    json!({ "error": "missing_slug", "message": "Provide a canonical model slug such as 'gpt-6-luna'." }),
                    true,
                );
            }
            let win = parse_window_arg(&args);
            let needle = canonical_model_slug(raw_slug);
            let snap = service.telemetry().market_snapshot(win);
            match snap
                .assets
                .into_iter()
                .find(|a| a.slug == needle || a.canonical_model_id == needle)
            {
                Some(asset) => {
                    tool_text_result(id, json!({ "window": snap.window, "asset": asset }), false)
                }
                None => tool_text_result(
                    id,
                    json!({ "error": "asset_not_found", "slug": needle }),
                    true,
                ),
            }
        }
        "get_ecosystem_pulse" => {
            let win = parse_window_arg(&args);
            let snap = service.telemetry().market_snapshot(win);
            let harnesses = service.telemetry().market_harnesses(win);
            tool_text_result(
                id,
                json!({
                    "window": snap.window,
                    "revision": snap.schedule.revision,
                    "global": snap.global,
                    "harnesses_summary": {
                        "observed_harnesses": harnesses.observed_harnesses,
                        "catalog_harnesses": harnesses.catalog_harnesses,
                        "external_mcp_share_pct": harnesses.external_mcp_share_pct,
                        "leader": harnesses.harnesses.first().map(|h| json!({
                            "id": h.id,
                            "display_name": h.display_name,
                            "raw_token_volume": h.raw_token_volume,
                            "raw_token_share_pct": h.raw_token_share_pct
                        }))
                    }
                }),
                false,
            )
        }
        _ => rpc_err(id, -32602, format!("unknown tool '{name}'")),
    }
}
