// [LAYER: UI]
//! Streaming Telemetry Kernel HTTP & SSE router (`/api/telemetry/*`) with server-side
//! brokered-data tier enforcement (`PublicTape` vs. `ProDesk`).

use std::convert::Infallible;
use std::time::Duration;

use async_stream::stream;
use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::broadcast::error::RecvError;

use crate::core::StudioService;
use crate::domain::{
    clamp_window_for_tier, classify_harness, classify_provider_and_model,
    redact_economics_for_public_tape, redact_ranking_for_public_tape,
    redact_trends_for_public_tape, CuratedModelsQuery, DataTier, EntitlementInfo,
    HarnessClassificationSignals, HarnessClassificationSource, ProviderClassificationSignals,
    RankingWindow, RankingsQuery, TelemetryEvent, TelemetryQuery, RANKINGS_COMPARE_SCHEMA_V1,
    RANKINGS_DRIFT_SCHEMA_V1, RANKINGS_ECONOMICS_SCHEMA_V1, RANKINGS_MODELS_SCHEMA_V1,
    RANKINGS_OVERVIEW_SCHEMA_V1, RANKINGS_PROVIDERS_SCHEMA_V1, RANKINGS_SCHEDULE_SCHEMA_V1,
    RANKINGS_TELEMETRY_SCHEMA_V1, TELEMETRY_SCHEMA_V2,
};
use crate::infrastructure::{resolve_heav3ns_workspaces_dir, sync_heav3ns_receipts_from_dir};
use crate::plumbing::constant_time_eq;
use crate::ui::auth_cookies::extract_session_cookie;
use crate::ui::http_helpers::map_error;

const MAX_INGEST_BODY_BYTES: usize = 4 * 1024 * 1024;
const TIER_HEADER: HeaderName = HeaderName::from_static("x-meowacc-tier");
const SCHEMA_HEADER: HeaderName = HeaderName::from_static("x-meowacc-schema");
const REVISION_HEADER: HeaderName = HeaderName::from_static("x-meowacc-revision");
const PROVENANCE_HEADER: HeaderName = HeaderName::from_static("x-meowacc-provenance");

pub fn telemetry_router() -> Router<StudioService> {
    Router::new()
        // Dedicated curated rankings schemas & scheduled publication endpoints
        .route("/api/rankings/schedule", get(rankings_schedule_handler))
        .route("/api/rankings/publish", post(rankings_publish_handler))
        .route(
            "/api/rankings/sync-heav3ns",
            post(rankings_sync_heav3ns_handler),
        )
        .route("/api/rankings/overview", get(rankings_overview_handler))
        .route("/api/rankings/models", get(rankings_models_handler))
        .route("/api/rankings/economics", get(rankings_economics_handler))
        .route(
            "/api/rankings/telemetry",
            get(rankings_telemetry_view_handler),
        )
        .route("/api/rankings/drift", get(rankings_drift_handler))
        .route("/api/rankings/compare", get(rankings_compare_handler))
        .route("/api/rankings/providers", get(rankings_providers_handler))
        .route("/api/rankings/shards", get(rankings_shards_handler))
        .route("/api/rankings/d1-health", get(rankings_d1_health_handler))
        .route("/api/rankings/d1-replay", post(rankings_d1_replay_handler))
        .route(
            "/api/rankings/d1-backfill",
            post(rankings_d1_backfill_handler),
        )
        .route(
            "/api/rankings/d1-hydrate",
            post(rankings_d1_hydrate_handler),
        )
        .route("/api/rankings/d1-parity", get(rankings_d1_parity_handler))
        .route(
            "/api/rankings/sync-status",
            get(rankings_sync_status_handler),
        )
        .route("/api/rankings/events", get(rankings_events_sse_handler))
        // Streaming telemetry kernel endpoints (preserved for backward compatibility)
        .route("/api/telemetry/ingest", post(ingest_telemetry_handler))
        .route("/api/telemetry/stream", get(stream_telemetry_handler))
        .route("/api/telemetry/summary", get(summary_telemetry_handler))
        .route("/api/telemetry/rankings", get(rankings_telemetry_handler))
        .route("/api/telemetry/stories", get(stories_telemetry_handler))
        .route("/api/telemetry/trends", get(trends_telemetry_handler))
        .route("/api/telemetry/economics", get(economics_telemetry_handler))
        .route(
            "/api/telemetry/entitlement",
            get(entitlement_telemetry_handler),
        )
        .route("/api/telemetry/query", get(query_telemetry_handler))
        .route("/api/telemetry/shards", get(list_shards_handler))
        .route("/api/telemetry/flush", post(flush_telemetry_handler))
        .route("/api/telemetry/compact", post(compact_telemetry_handler))
        .route("/api/telemetry/restore", post(restore_telemetry_handler))
}

fn extract_desk_key(headers: &HeaderMap) -> Option<String> {
    if let Some(val) = headers
        .get("x-meowacc-desk-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(val.to_string());
    }
    if let Some(auth) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
    {
        if let Some(token) = auth
            .strip_prefix("Bearer ")
            .or_else(|| auth.strip_prefix("bearer "))
        {
            let t = token.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    extract_session_cookie(headers)
}

fn with_tier_header(mut resp: Response, tier: DataTier) -> Response {
    if let Ok(val) = HeaderValue::from_str(tier.as_str()) {
        resp.headers_mut().insert(TIER_HEADER, val);
    }
    resp
}

fn with_curated_headers(
    mut resp: Response,
    tier: DataTier,
    schema: &'static str,
    revision: u64,
    provenance: &'static str,
) -> Response {
    resp = with_tier_header(resp, tier);
    resp.headers_mut()
        .insert(SCHEMA_HEADER, HeaderValue::from_static(schema));
    if let Ok(rev) = HeaderValue::from_str(&revision.to_string()) {
        resp.headers_mut().insert(REVISION_HEADER, rev);
    }
    resp.headers_mut()
        .insert(PROVENANCE_HEADER, HeaderValue::from_static(provenance));
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=15, stale-while-revalidate=60"),
    );
    resp
}

fn pro_desk_required_response(feature: &str) -> Response {
    with_tier_header(
        (
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": "pro_desk_required",
                "tier": DataTier::PublicTape,
                "feature": feature,
                "message": format!("{feature} requires MEOW/ACC Pro Desk access. Pass X-MEOWACC-Desk-Key or Authorization: Bearer <key>."),
                "upgrade_path": "/rankings/desk"
            })),
        )
            .into_response(),
        DataTier::PublicTape,
    )
}

fn require_operator_if_configured(headers: &HeaderMap) -> Result<(), Response> {
    let expected = std::env::var("MEOWACC_INTERNAL_SECRET").unwrap_or_default();
    let expected_trimmed = expected.trim();
    if expected_trimmed.is_empty() {
        return Ok(());
    }
    let provided = headers
        .get("x-meowacc-internal-secret")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    if constant_time_eq(expected_trimmed.as_bytes(), provided.as_bytes()) {
        Ok(())
    } else {
        Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "unauthorized", "message": "valid x-meowacc-internal-secret required" })),
        )
            .into_response())
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum IngestPayload {
    Envelope { events: Vec<TelemetryEvent> },
    Batch(Vec<TelemetryEvent>),
    Single(Box<TelemetryEvent>),
}

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Applies the Factory-driven 8-tier harness auto-classifier and 6-tier provider/endpoint
/// classifier to JSON `/api/telemetry/ingest` events when harness or provider is omitted/generic,
/// preserving `"heav3ns-code"` default for native `HEAV3NS-MICRO` receipts with no external headers.
fn enrich_ingested_events_with_classifiers(headers: &HeaderMap, events: &mut [TelemetryEvent]) {
    let hdr_harness = header_str(headers, "x-meowacc-harness")
        .or_else(|| header_str(headers, "x-agent-harness"))
        .or_else(|| header_str(headers, "x-client-harness"));
    let hdr_ext =
        header_str(headers, "x-extension-id").or_else(|| header_str(headers, "x-vscode-extension"));
    let hdr_ua = header_str(headers, "user-agent");
    let hdr_sec_ch = header_str(headers, "sec-ch-ua");
    let hdr_origin = header_str(headers, "http-referer")
        .or_else(|| header_str(headers, "referer"))
        .or_else(|| header_str(headers, "origin"));
    let hdr_title =
        header_str(headers, "x-title").or_else(|| header_str(headers, "x-openrouter-title"));
    let hdr_env = header_str(headers, "x-meowacc-env-marker");
    let hdr_api_host = header_str(headers, "x-meowacc-api-host")
        .or_else(|| header_str(headers, "x-provider-host"));

    for ev in events.iter_mut() {
        let raw_harness = ev.harness.trim();
        let harness_missing_or_generic = raw_harness.is_empty()
            || matches!(
                raw_harness.to_ascii_lowercase().as_str(),
                "auto" | "default" | "unknown" | "custom-mcp"
            );
        if harness_missing_or_generic {
            let tool_refs: Vec<&str> = ev
                .dag
                .tool_summaries
                .iter()
                .map(|t| t.name.as_str())
                .collect();
            let classified = classify_harness(&HarnessClassificationSignals {
                explicit_arg: None,
                explicit_header: hdr_harness,
                extension_id: hdr_ext,
                mcp_client_name: None,
                mcp_client_title: None,
                mcp_client_description: None,
                mcp_client_website_url: None,
                mcp_client_version: None,
                mcp_capability_keys: &[],
                x_client_name: header_str(headers, "x-client-name")
                    .or_else(|| header_str(headers, "x-app-name")),
                user_agent: hdr_ua,
                sec_ch_ua: hdr_sec_ch,
                sec_ch_ua_platform: header_str(headers, "sec-ch-ua-platform"),
                x_stainless_os: header_str(headers, "x-stainless-os"),
                x_stainless_arch: header_str(headers, "x-stainless-arch"),
                origin_or_referer: hdr_origin,
                x_title: hdr_title,
                env_marker: hdr_env,
                runtime_version: if ev.runtime_version.trim().is_empty() {
                    None
                } else {
                    Some(ev.runtime_version.trim())
                },
                tool_names: &tool_refs,
            });
            if classified.source != HarnessClassificationSource::Fallback {
                ev.harness = classified.harness_id;
                if ev.harness_version.trim().is_empty() && !classified.harness_version.is_empty() {
                    ev.harness_version = classified.harness_version;
                }
                if ev.os_family.trim().is_empty() && !classified.os_family.is_empty() {
                    ev.os_family = classified.os_family;
                }
                if ev.arch.trim().is_empty() && !classified.arch.is_empty() {
                    ev.arch = classified.arch;
                }
                if ev.classification_source.trim().is_empty() {
                    ev.classification_source = classified.source.as_str().to_string();
                }
            }
        }

        let raw_provider = ev.provider.trim();
        let provider_missing_or_generic = raw_provider.is_empty()
            || matches!(
                raw_provider.to_ascii_lowercase().as_str(),
                "auto" | "default" | "unknown"
            );
        if (provider_missing_or_generic || hdr_api_host.is_some()) && !ev.model.trim().is_empty() {
            let p_cls = classify_provider_and_model(&ProviderClassificationSignals {
                harness_id: &ev.harness,
                explicit_provider: if provider_missing_or_generic {
                    None
                } else {
                    Some(raw_provider)
                },
                api_host: hdr_api_host,
                provider_header_hint: None,
                raw_model: &ev.model,
            });
            ev.provider = p_cls.provider_id;
            if ev.provider_inference_source.trim().is_empty() {
                ev.provider_inference_source = p_cls.source.as_str().to_string();
            }
        }
    }
}

async fn ingest_telemetry_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if body.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "bad_request", "message": "empty telemetry payload" })),
        )
            .into_response();
    }
    if body.len() > MAX_INGEST_BODY_BYTES {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({ "error": "payload_too_large", "max_bytes": MAX_INGEST_BODY_BYTES })),
        )
            .into_response();
    }

    // End-to-end wire integrity verification when `HEAV3NS-MICRO` sends `X-HEAV3NS-Payload-SHA256`.
    if let Some(expected_sha) = headers
        .get("x-heav3ns-payload-sha256")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
    {
        let actual_sha = crate::plumbing::sha256_hex(&body);
        if !constant_time_eq(actual_sha.as_bytes(), expected_sha.as_bytes()) {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "error": "payload_sha256_mismatch",
                    "message": "X-HEAV3NS-Payload-SHA256 did not match received request bytes"
                })),
            )
                .into_response();
        }
    }

    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_glxb = body.starts_with(b"GLXB")
        || content_type.contains("octet-stream")
        || content_type.contains("glxb");

    let bearer_or_key = extract_desk_key(&headers);
    let authenticated_owner = bearer_or_key
        .as_deref()
        .and_then(|raw| service.authenticate_token(raw, false).ok())
        .map(|p| (p.account_id, p.active_org_id));

    if is_glxb {
        let bound_seat = match service.validate_telemetry_ingest_auth(bearer_or_key.as_deref(), &[])
        {
            Ok(seat) => seat,
            Err(e) => return map_error(e),
        };
        return match service.telemetry().ingest_glxb_bytes_detailed(&body) {
            Ok((report, accepted_events)) => {
                if report.accepted > 0 || report.enriched > 0 {
                    if let Some((org_id, seat_id)) = bound_seat {
                        service.touch_seat_activity(&org_id, &seat_id);
                    }
                }
                if !accepted_events.is_empty() {
                    if let Some((acct_id, org_id)) = authenticated_owner {
                        service.record_user_telemetry_events(&acct_id, &org_id, &accepted_events);
                    }
                }
                let status = if report.accepted == 0
                    && report.deduplicated == 0
                    && report.enriched == 0
                    && (report.rejected_privacy > 0 || report.rejected_invalid > 0)
                {
                    StatusCode::UNPROCESSABLE_ENTITY
                } else {
                    StatusCode::OK
                };
                (status, Json(report)).into_response()
            }
            Err(e) => map_error(e),
        };
    }

    let parsed: IngestPayload = match serde_json::from_slice(&body) {
        Ok(p) => p,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "bad_request", "message": format!("invalid telemetry JSON: {e}") })),
            )
                .into_response();
        }
    };

    let mut events = match parsed {
        IngestPayload::Envelope { events } => events,
        IngestPayload::Batch(batch) => batch,
        IngestPayload::Single(one) => vec![*one],
    };

    // Enrich any JSON events missing harness or provider via the same Factory-driven auto-classifiers used on `/mcp`.
    enrich_ingested_events_with_classifiers(&headers, &mut events);

    let bound_seat = match service.validate_telemetry_ingest_auth(bearer_or_key.as_deref(), &events)
    {
        Ok(seat) => seat,
        Err(e) => return map_error(e),
    };

    let (report, accepted_events) = service.telemetry().ingest_batch_detailed(events);
    if report.accepted > 0 || report.enriched > 0 {
        if let Some((org_id, seat_id)) = bound_seat {
            service.touch_seat_activity(&org_id, &seat_id);
        }
    }
    if !accepted_events.is_empty() {
        if let Some((acct_id, org_id)) = authenticated_owner {
            service.record_user_telemetry_events(&acct_id, &org_id, &accepted_events);
        }
    }
    let status = if report.accepted == 0
        && report.deduplicated == 0
        && report.enriched == 0
        && (report.rejected_privacy > 0 || report.rejected_invalid > 0)
    {
        StatusCode::UNPROCESSABLE_ENTITY
    } else {
        StatusCode::OK
    };
    (status, Json(report)).into_response()
}

#[derive(Debug, Default, Deserialize)]
struct StreamFilter {
    provider: Option<String>,
    model: Option<String>,
    harness: Option<String>,
    category: Option<String>,
    method: Option<String>,
    provider_method: Option<String>,
    tier: Option<String>,
}

async fn stream_telemetry_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(filter): Query<StreamFilter>,
) -> Response {
    let key = extract_desk_key(&headers);
    let (tier, _) = service.resolve_data_tier(key.as_deref(), filter.tier.as_deref());
    if tier == DataTier::PublicTape {
        return pro_desk_required_response("Real-time telemetry SSE stream");
    }

    let mut rx = service.telemetry().subscribe();
    let provider_filter = filter.provider.map(|s| s.trim().to_ascii_lowercase());
    let model_filter = filter.model.map(|s| s.trim().to_ascii_lowercase());
    let harness_filter = filter.harness.map(|s| s.trim().to_ascii_lowercase());
    let category_filter = filter.category.map(|s| s.trim().to_ascii_lowercase());
    let method_filter = filter.method.map(|s| s.trim().to_ascii_lowercase());
    let provider_method_filter = filter
        .provider_method
        .map(|s| s.trim().to_ascii_lowercase());
    let harness_factory = crate::domain::global_ranking_harness_factory();

    let s = stream! {
        // Emit initial ready frame so clients immediately verify stream health & active filters.
        let init_payload = json!({
            "schema": TELEMETRY_SCHEMA_V2,
            "tier": DataTier::ProDesk,
            "connected": true,
            "filters": {
                "provider": provider_filter,
                "model": model_filter,
                "harness": harness_filter,
                "category": category_filter,
                "method": method_filter,
                "provider_method": provider_method_filter,
            }
        })
        .to_string();
        yield Ok::<Event, Infallible>(Event::default().event("ready").data(init_payload));

        loop {
            match rx.recv().await {
                Ok(ev) => {
                    if let Some(ref pf) = provider_filter {
                        if !ev.provider.eq_ignore_ascii_case(pf) {
                            continue;
                        }
                    }
                    if let Some(ref mf) = model_filter {
                        if !ev.model.eq_ignore_ascii_case(mf) {
                            continue;
                        }
                    }
                    if let Some(ref hf) = harness_filter {
                        let norm_h = harness_factory.normalize_harness_id(&ev.harness);
                        if !norm_h.eq_ignore_ascii_case(hf) {
                            continue;
                        }
                    }
                    if let Some(ref cf) = category_filter {
                        let resolved_h = harness_factory.resolve(&ev.harness);
                        let tk = ev.execution.turn_kind.as_str();
                        if !resolved_h.category_slug.eq_ignore_ascii_case(cf)
                            && !tk.eq_ignore_ascii_case(cf)
                        {
                            continue;
                        }
                    }
                    if let Some(ref meth) = method_filter {
                        let actual = if ev.classification_source.trim().is_empty() {
                            "native_glxb"
                        } else {
                            ev.classification_source.trim()
                        };
                        if !actual.eq_ignore_ascii_case(meth) {
                            continue;
                        }
                    }
                    if let Some(ref pm) = provider_method_filter {
                        let actual = if ev.provider_inference_source.trim().is_empty() {
                            "explicit_provider"
                        } else {
                            ev.provider_inference_source.trim()
                        };
                        if !actual.eq_ignore_ascii_case(pm) {
                            continue;
                        }
                    }
                    if let Ok(payload) = serde_json::to_string(&ev) {
                        yield Ok(Event::default().event("telemetry").id(ev.event_id).data(payload));
                    }
                }
                Err(RecvError::Lagged(skipped)) => {
                    yield Ok(Event::default()
                        .event("lagged")
                        .data(json!({ "skipped": skipped }).to_string()));
                }
                Err(RecvError::Closed) => break,
            }
        }
    };

    let sse = Sse::new(s).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keepalive"),
    );
    with_tier_header(sse.into_response(), DataTier::ProDesk)
}

async fn summary_telemetry_handler(State(service): State<StudioService>) -> impl IntoResponse {
    (StatusCode::OK, Json(service.telemetry().summary()))
}

#[derive(Debug, Default, Deserialize)]
struct TierQuery {
    tier: Option<String>,
}

async fn entitlement_telemetry_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(tq): Query<TierQuery>,
) -> Response {
    let key = extract_desk_key(&headers);
    let (tier, enforced) = service.resolve_data_tier(key.as_deref(), tq.tier.as_deref());
    let info = EntitlementInfo::for_tier(tier, enforced, RankingWindow::All, RankingWindow::All);
    with_tier_header((StatusCode::OK, Json(info)).into_response(), tier)
}

#[derive(Debug, Default, Deserialize)]
struct RankingsHttpQuery {
    #[serde(flatten)]
    rankings: RankingsQuery,
    tier: Option<String>,
}

async fn rankings_telemetry_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<RankingsHttpQuery>,
) -> Response {
    let key = extract_desk_key(&headers);
    let (tier, enforced) = service.resolve_data_tier(key.as_deref(), q.tier.as_deref());
    let requested_window = q.rankings.window;
    let effective_window = clamp_window_for_tier(requested_window, tier);
    let mut effective_query = q.rankings;
    effective_query.window = effective_window;

    let rankings = service.telemetry().rankings_with_query(&effective_query);
    let entitlement = EntitlementInfo::for_tier(tier, enforced, requested_window, effective_window);

    let pillars = [
        "execution_flow_waterfall",
        "parallel_tool_execution",
        "prompt_cache_economics",
        "development_ergonomics",
        "verified_shipping",
        "measurement_integrity",
    ];

    let resp = match tier {
        DataTier::ProDesk => (
            StatusCode::OK,
            Json(json!({
                "schema": TELEMETRY_SCHEMA_V2,
                "entitlement": entitlement,
                "pillars": pillars,
                "rankings": rankings
            })),
        )
            .into_response(),
        DataTier::PublicTape => {
            let public_rows: Vec<_> = rankings
                .iter()
                .map(redact_ranking_for_public_tape)
                .collect();
            (
                StatusCode::OK,
                Json(json!({
                    "schema": TELEMETRY_SCHEMA_V2,
                    "entitlement": entitlement,
                    "pillars": pillars,
                    "rankings": public_rows
                })),
            )
                .into_response()
        }
    };

    with_tier_header(resp, tier)
}

async fn stories_telemetry_handler(State(service): State<StudioService>) -> impl IntoResponse {
    (StatusCode::OK, Json(service.telemetry().hero_stories()))
}

async fn trends_telemetry_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(tq): Query<TierQuery>,
) -> Response {
    let key = extract_desk_key(&headers);
    let (tier, _) = service.resolve_data_tier(key.as_deref(), tq.tier.as_deref());
    let full = service.telemetry().telemetry_trends();

    let resp = match tier {
        DataTier::ProDesk => (
            StatusCode::OK,
            Json(json!({
                "schema": full.schema,
                "source": full.source,
                "tier": DataTier::ProDesk,
                "points": full.points,
                "movers": full.movers,
                "alerts": full.alerts,
                "locked_alerts_count": 0,
                "locked_movers_count": 0
            })),
        )
            .into_response(),
        DataTier::PublicTape => {
            let redacted = redact_trends_for_public_tape(&full);
            (StatusCode::OK, Json(redacted)).into_response()
        }
    };

    with_tier_header(resp, tier)
}

async fn economics_telemetry_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(tq): Query<TierQuery>,
) -> Response {
    let key = extract_desk_key(&headers);
    let (tier, _) = service.resolve_data_tier(key.as_deref(), tq.tier.as_deref());
    let full = service.telemetry().org_economics();

    let resp = match tier {
        DataTier::ProDesk => (
            StatusCode::OK,
            Json(json!({
                "schema": full.schema,
                "source": full.source,
                "tier": DataTier::ProDesk,
                "bulk_export_allowed": false,
                "models": full.models
            })),
        )
            .into_response(),
        DataTier::PublicTape => {
            let redacted = redact_economics_for_public_tape(&full);
            (StatusCode::OK, Json(redacted)).into_response()
        }
    };

    with_tier_header(resp, tier)
}

#[derive(Debug, Default, Deserialize)]
struct QueryHttpParams {
    #[serde(flatten)]
    query: TelemetryQuery,
    tier: Option<String>,
}

async fn query_telemetry_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<QueryHttpParams>,
) -> Response {
    let key = extract_desk_key(&headers);
    let (tier, _) = service.resolve_data_tier(key.as_deref(), q.tier.as_deref());
    if tier == DataTier::PublicTape {
        return pro_desk_required_response("Raw structural turn query API");
    }
    match service.telemetry().query(&q.query) {
        Ok(res) => with_tier_header((StatusCode::OK, Json(res)).into_response(), tier),
        Err(e) => map_error(e),
    }
}

async fn list_shards_handler(State(service): State<StudioService>) -> impl IntoResponse {
    (StatusCode::OK, Json(service.telemetry().build_manifest()))
}

async fn flush_telemetry_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_operator_if_configured(&headers) {
        return resp;
    }
    match service.telemetry().flush_all() {
        Ok(sealed) => (
            StatusCode::OK,
            Json(json!({ "sealed_count": sealed.len(), "shards": sealed })),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn compact_telemetry_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_operator_if_configured(&headers) {
        return resp;
    }
    match service.telemetry().compact_shards() {
        Ok(summary) => (StatusCode::OK, Json(summary)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn restore_telemetry_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_operator_if_configured(&headers) {
        return resp;
    }
    match service.telemetry().restore_from_r2_manifest() {
        Ok(restored) => (StatusCode::OK, Json(json!({ "restored": restored }))).into_response(),
        Err(e) => map_error(e),
    }
}

#[derive(Debug, Default, Deserialize)]
struct PublishTriggerBody {
    trigger: Option<String>,
}

async fn rankings_schedule_handler(State(service): State<StudioService>) -> Response {
    let meta = service.telemetry().schedule_metadata();
    let history = service.telemetry().publication_history(12);
    let rev = meta.revision;
    let prov = meta.provenance.as_str();
    let mut resp = (
        StatusCode::OK,
        Json(json!({
            "schema": RANKINGS_SCHEDULE_SCHEMA_V1,
            "schedule": meta,
            "history": history
        })),
    )
        .into_response();
    resp.headers_mut().insert(
        SCHEMA_HEADER,
        HeaderValue::from_static(RANKINGS_SCHEDULE_SCHEMA_V1),
    );
    if let Ok(r) = HeaderValue::from_str(&rev.to_string()) {
        resp.headers_mut().insert(REVISION_HEADER, r);
    }
    resp.headers_mut()
        .insert(PROVENANCE_HEADER, HeaderValue::from_static(prov));
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=15, stale-while-revalidate=60"),
    );
    resp
}

async fn rankings_publish_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    body: Option<Json<PublishTriggerBody>>,
) -> Response {
    if let Err(resp) = require_operator_if_configured(&headers) {
        return resp;
    }
    let trigger = body
        .and_then(|Json(b)| b.trigger)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "manual_publish".to_string());
    match service.telemetry().publish_curated_snapshot(&trigger) {
        Ok(record) => {
            let schedule = service.telemetry().schedule_metadata();
            let mut resp = (
                StatusCode::OK,
                Json(json!({
                    "schema": RANKINGS_SCHEDULE_SCHEMA_V1,
                    "published": record,
                    "schedule": schedule
                })),
            )
                .into_response();
            resp.headers_mut().insert(
                SCHEMA_HEADER,
                HeaderValue::from_static(RANKINGS_SCHEDULE_SCHEMA_V1),
            );
            resp
        }
        Err(e) => map_error(e),
    }
}

async fn rankings_sync_heav3ns_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_operator_if_configured(&headers) {
        return resp;
    }
    let Some(ws_dir) = resolve_heav3ns_workspaces_dir() else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "heav3ns_workspaces_not_found",
                "message": "Set MEOWACC_HEAV3NS_WORKSPACES_DIR or run on a host with ~/.heav3ns/workspaces"
            })),
        )
            .into_response();
    };
    let report = match sync_heav3ns_receipts_from_dir(&ws_dir, service.telemetry()) {
        Ok(r) => r,
        Err(e) => return map_error(e),
    };
    let published = match service
        .telemetry()
        .publish_curated_snapshot("heav3ns_micro_sync")
    {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    let schedule = service.telemetry().schedule_metadata();
    (
        StatusCode::OK,
        Json(json!({
            "schema": RANKINGS_SCHEDULE_SCHEMA_V1,
            "sync": report,
            "published": published,
            "schedule": schedule
        })),
    )
        .into_response()
}

async fn rankings_overview_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(tq): Query<TierQuery>,
) -> Response {
    let key = extract_desk_key(&headers);
    let (tier, enforced) = service.resolve_data_tier(key.as_deref(), tq.tier.as_deref());
    let payload = service.telemetry().curated_overview(tier, enforced);
    let rev = payload.schedule.revision;
    let prov = payload.schedule.provenance.as_str();
    with_curated_headers(
        (StatusCode::OK, Json(payload)).into_response(),
        tier,
        RANKINGS_OVERVIEW_SCHEMA_V1,
        rev,
        prov,
    )
}

async fn rankings_models_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<CuratedModelsQuery>,
) -> Response {
    let key = extract_desk_key(&headers);
    let (tier, enforced) = service.resolve_data_tier(key.as_deref(), q.tier.as_deref());
    let payload = service.telemetry().curated_models(&q, tier, enforced);
    let rev = payload.schedule.revision;
    let prov = payload.schedule.provenance.as_str();
    with_curated_headers(
        (StatusCode::OK, Json(payload)).into_response(),
        tier,
        RANKINGS_MODELS_SCHEMA_V1,
        rev,
        prov,
    )
}

async fn rankings_economics_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(tq): Query<TierQuery>,
) -> Response {
    let key = extract_desk_key(&headers);
    let (tier, _) = service.resolve_data_tier(key.as_deref(), tq.tier.as_deref());
    let payload = service.telemetry().curated_economics(tier);
    let rev = payload.schedule.revision;
    let prov = payload.schedule.provenance.as_str();
    with_curated_headers(
        (StatusCode::OK, Json(payload)).into_response(),
        tier,
        RANKINGS_ECONOMICS_SCHEMA_V1,
        rev,
        prov,
    )
}

async fn rankings_telemetry_view_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(tq): Query<TierQuery>,
) -> Response {
    let key = extract_desk_key(&headers);
    let (tier, _) = service.resolve_data_tier(key.as_deref(), tq.tier.as_deref());
    let payload = service.telemetry().curated_telemetry(tier);
    let rev = payload.schedule.revision;
    let prov = payload.schedule.provenance.as_str();
    with_curated_headers(
        (StatusCode::OK, Json(payload)).into_response(),
        tier,
        RANKINGS_TELEMETRY_SCHEMA_V1,
        rev,
        prov,
    )
}

async fn rankings_drift_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(tq): Query<TierQuery>,
) -> Response {
    let key = extract_desk_key(&headers);
    let (tier, _) = service.resolve_data_tier(key.as_deref(), tq.tier.as_deref());
    let payload = service.telemetry().curated_drift(tier);
    let rev = payload.schedule.revision;
    let prov = payload.schedule.provenance.as_str();
    with_curated_headers(
        (StatusCode::OK, Json(payload)).into_response(),
        tier,
        RANKINGS_DRIFT_SCHEMA_V1,
        rev,
        prov,
    )
}

async fn rankings_compare_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(tq): Query<TierQuery>,
) -> Response {
    let key = extract_desk_key(&headers);
    let (tier, enforced) = service.resolve_data_tier(key.as_deref(), tq.tier.as_deref());
    let payload = service.telemetry().curated_compare(tier, enforced);
    let rev = payload.schedule.revision;
    let prov = payload.schedule.provenance.as_str();
    with_curated_headers(
        (StatusCode::OK, Json(payload)).into_response(),
        tier,
        RANKINGS_COMPARE_SCHEMA_V1,
        rev,
        prov,
    )
}

async fn rankings_providers_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(tq): Query<TierQuery>,
) -> Response {
    let key = extract_desk_key(&headers);
    let (tier, _) = service.resolve_data_tier(key.as_deref(), tq.tier.as_deref());
    let payload = service.telemetry().curated_providers();
    let rev = payload.schedule.revision;
    let prov = payload.schedule.provenance.as_str();
    with_curated_headers(
        (StatusCode::OK, Json(payload)).into_response(),
        tier,
        RANKINGS_PROVIDERS_SCHEMA_V1,
        rev,
        prov,
    )
}

async fn rankings_shards_handler(State(service): State<StudioService>) -> Response {
    let shards = service.telemetry().glxb_shard_catalog();
    let stats = service.telemetry().d1_persistence_stats();
    let schedule = service.telemetry().schedule_metadata();
    let total_compressed: usize = shards.iter().map(|s| s.byte_size).sum();
    let total_raw: usize = shards.iter().map(|s| s.raw_byte_size).sum();
    let ratio = if total_compressed > 0 {
        total_raw as f64 / total_compressed as f64
    } else {
        1.0
    };
    let mut resp = (
        StatusCode::OK,
        Json(json!({
            "schema": crate::core::CURATED_SHARDED_JSONB_SCHEMA_V1,
            "source": "container_d1_ledger",
            "revision": schedule.revision,
            "state_version": stats.state_version,
            "bundle_sha256": schedule.snapshot_sha256,
            "total_compressed_bytes": total_compressed,
            "total_raw_bytes": total_raw,
            "compression_ratio": (ratio * 1000.0).round() / 1000.0,
            "shards": shards,
        })),
    )
        .into_response();
    resp.headers_mut().insert(
        SCHEMA_HEADER,
        HeaderValue::from_static(crate::core::CURATED_SHARDED_JSONB_SCHEMA_V1),
    );
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=30, must-revalidate"),
    );
    resp
}

async fn rankings_d1_health_handler(State(service): State<StudioService>) -> Response {
    let stats = service.telemetry().d1_persistence_stats();
    let catalog_count = service.telemetry().glxb_shard_catalog().len();
    let status = if stats.unresolved_mirror_count > 0 {
        "degraded_unresolved"
    } else if !stats.last_hydration_errors.is_empty() || !stats.last_backfill_errors.is_empty() {
        "degraded_hydration"
    } else if stats.d1_mirror_lag > 0 {
        "lagging"
    } else {
        "healthy"
    };
    (
        StatusCode::OK,
        Json(json!({
            "schema": "meowacc.d1.health/v1",
            "status": status,
            "glxb_catalog_entries": catalog_count,
            "persistence": stats,
        })),
    )
        .into_response()
}

async fn rankings_d1_replay_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_operator_if_configured(&headers) {
        return resp;
    }
    match service.telemetry().replay_unresolved_d1_mirrors().await {
        Ok(replayed) => {
            let stats = service.telemetry().d1_persistence_stats();
            (
                StatusCode::OK,
                Json(json!({
                    "replayed_batches": replayed,
                    "persistence": stats,
                })),
            )
                .into_response()
        }
        Err(e) => map_error(e),
    }
}

async fn rankings_d1_backfill_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_operator_if_configured(&headers) {
        return resp;
    }
    match service.telemetry().backfill_local_state_to_d1().await {
        Ok(synced_rows) => {
            let stats = service.telemetry().d1_persistence_stats();
            (
                StatusCode::OK,
                Json(json!({
                    "synced_rows": synced_rows,
                    "persistence": stats,
                })),
            )
                .into_response()
        }
        Err(e) => map_error(e),
    }
}

async fn rankings_d1_hydrate_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_operator_if_configured(&headers) {
        return resp;
    }
    match service.telemetry().hydrate_from_remote_d1().await {
        Ok(hydrated_rows) => {
            let stats = service.telemetry().d1_persistence_stats();
            (
                StatusCode::OK,
                Json(json!({
                    "hydrated_rows": hydrated_rows,
                    "persistence": stats,
                })),
            )
                .into_response()
        }
        Err(e) => map_error(e),
    }
}

async fn rankings_d1_parity_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_operator_if_configured(&headers) {
        return resp;
    }
    match service.telemetry().verify_d1_parity().await {
        Ok(report) => {
            let stats = service.telemetry().d1_persistence_stats();
            (
                StatusCode::OK,
                Json(json!({
                    "schema": "meowacc.d1.parity/v1",
                    "parity": report,
                    "persistence": stats,
                })),
            )
                .into_response()
        }
        Err(e) => map_error(e),
    }
}

async fn rankings_sync_status_handler(State(service): State<StudioService>) -> Response {
    let schedule = service.telemetry().schedule_metadata();
    let d1_persistence = service.telemetry().d1_persistence_stats();
    let sync_diagnostics = service.telemetry().sync_diagnostics();
    (
        StatusCode::OK,
        Json(json!({
            "schema": "meowacc.rankings.sync_status/v1",
            "schedule": schedule,
            "sync_diagnostics": sync_diagnostics,
            "d1_persistence": d1_persistence,
        })),
    )
        .into_response()
}

/// Public, zero-PII micro-batch coalesced revision pulse SSE stream (`GET /api/rankings/events`).
/// Coalesces bursts within 150ms into a single crisp pulse carrying ONLY public aggregate counters
/// (`revision`, `observed_turns`, `observed_models`, `categories_touched`, `methods_touched`, `pool`).
async fn rankings_events_sse_handler(State(service): State<StudioService>) -> Response {
    let mut rx = service.telemetry().subscribe();
    let telemetry = service.telemetry().clone();
    let harness_factory = crate::domain::global_ranking_harness_factory();

    let s = stream! {
        let meta = telemetry.schedule_metadata();
        let ready_payload = json!({
            "schema": "meowacc.rankings.pulse/v1",
            "revision": meta.revision,
            "observed_turns": meta.observed_turns,
            "observed_models": meta.observed_models,
            "pool": telemetry.pool_stats(),
            "connected": true,
        })
        .to_string();
        yield Ok::<Event, Infallible>(Event::default().event("ready").data(ready_payload));

        loop {
            let first = rx.recv().await;
            let mut batch_turns = 0u64;
            let mut cats = std::collections::BTreeSet::new();
            let mut methods = std::collections::BTreeSet::new();
            match first {
                Ok(ev) => {
                    batch_turns += 1;
                    cats.insert(harness_factory.resolve(&ev.harness).category_slug);
                    methods.insert(if ev.classification_source.trim().is_empty() {
                        "native_glxb".to_string()
                    } else {
                        ev.classification_source.clone()
                    });
                }
                Err(RecvError::Lagged(skipped)) => {
                    batch_turns = batch_turns.saturating_add(skipped);
                }
                Err(RecvError::Closed) => break,
            }

            // Coalesce burst arrivals over 150ms into one batched pulse frame.
            tokio::time::sleep(Duration::from_millis(150)).await;
            while let Ok(ev) = rx.try_recv() {
                batch_turns += 1;
                cats.insert(harness_factory.resolve(&ev.harness).category_slug);
                methods.insert(if ev.classification_source.trim().is_empty() {
                    "native_glxb".to_string()
                } else {
                    ev.classification_source.clone()
                });
            }

            let cur = telemetry.schedule_metadata();
            let pulse = json!({
                "schema": "meowacc.rankings.pulse/v1",
                "revision": cur.revision,
                "observed_turns": cur.observed_turns,
                "observed_models": cur.observed_models,
                "batch_turns": batch_turns,
                "categories_touched": cats.into_iter().collect::<Vec<_>>(),
                "methods_touched": methods.into_iter().collect::<Vec<_>>(),
                "pool": telemetry.pool_stats(),
                "updated_at_ms": cur.last_ingest_at_ms,
            })
            .to_string();
            yield Ok(Event::default().event("revision_pulse").data(pulse));
        }
    };

    Sse::new(s)
        .keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(20))
                .text("ping"),
        )
        .into_response()
}
