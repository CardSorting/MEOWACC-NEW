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
    clamp_window_for_tier, redact_economics_for_public_tape, redact_ranking_for_public_tape,
    redact_trends_for_public_tape, DataTier, EntitlementInfo, RankingWindow, RankingsQuery,
    TelemetryEvent, TelemetryQuery, TELEMETRY_SCHEMA_V2,
};
use crate::plumbing::constant_time_eq;
use crate::ui::auth_cookies::extract_session_cookie;
use crate::ui::http_helpers::map_error;

const MAX_INGEST_BODY_BYTES: usize = 4 * 1024 * 1024;
const TIER_HEADER: HeaderName = HeaderName::from_static("x-meowacc-tier");

pub fn telemetry_router() -> Router<StudioService> {
    Router::new()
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

fn pro_desk_required_response(feature: &str) -> Response {
    with_tier_header(
        (
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": "pro_desk_required",
                "tier": DataTier::PublicTape,
                "feature": feature,
                "message": format!("{feature} requires MEOW/ACC Pro Desk access. Pass X-MEOWACC-Desk-Key or Authorization: Bearer <key>."),
                "upgrade_path": "/rankings#desk-access"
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

    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_glxb = body.starts_with(b"GLXB")
        || content_type.contains("octet-stream")
        || content_type.contains("glxb");

    let bearer_or_key = extract_desk_key(&headers);

    if is_glxb {
        let bound_seat = match service.validate_telemetry_ingest_auth(bearer_or_key.as_deref(), &[])
        {
            Ok(seat) => seat,
            Err(e) => return map_error(e),
        };
        return match service.telemetry().ingest_glxb_bytes(&body) {
            Ok(report) => {
                if report.accepted > 0 {
                    if let Some((org_id, seat_id)) = bound_seat {
                        service.touch_seat_activity(&org_id, &seat_id);
                    }
                }
                let status = if report.accepted == 0
                    && report.deduplicated == 0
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

    let events = match parsed {
        IngestPayload::Envelope { events } => events,
        IngestPayload::Batch(batch) => batch,
        IngestPayload::Single(one) => vec![*one],
    };

    let bound_seat = match service.validate_telemetry_ingest_auth(bearer_or_key.as_deref(), &events)
    {
        Ok(seat) => seat,
        Err(e) => return map_error(e),
    };

    let report = service.telemetry().ingest_batch(events);
    if report.accepted > 0 {
        if let Some((org_id, seat_id)) = bound_seat {
            service.touch_seat_activity(&org_id, &seat_id);
        }
    }
    let status = if report.accepted == 0
        && report.deduplicated == 0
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

    let s = stream! {
        // Emit initial ready frame so clients immediately verify stream health.
        let init_payload = json!({
            "schema": TELEMETRY_SCHEMA_V2,
            "tier": DataTier::ProDesk,
            "connected": true,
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
