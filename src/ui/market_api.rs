// [LAYER: UI]
//! Public CoinMarketCap-grade AI Model Tokenomics & Provider Exchange API (`/api/market/v1/*`).
//!
//! Exposes cacheable JSON feeds with strong `ETag` / `304 Not Modified` support and live
//! embeddable SVG shields for GitHub READMEs, dashboards, and CLI integrations.

use std::collections::BTreeSet;
use std::convert::Infallible;
use std::time::Duration;

use async_stream::stream;
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::broadcast::error::RecvError;

use crate::core::{is_valid_harness_trend_slug, StudioService};
use crate::domain::{
    classify_harness, classify_provider_and_model, global_ranking_harness_factory,
    global_ranking_provider_factory, infer_billing_kind, BillingKind, HarnessClassificationSignals,
    ProviderClassificationSignals, RankingWindow, MARKET_SNAPSHOT_SCHEMA_V1,
};
use crate::plumbing::sha256_hex;

const SCHEMA_HEADER: HeaderName = HeaderName::from_static("x-meowacc-schema");

#[derive(Debug, Default, Deserialize)]
struct MarketWindowQuery {
    window: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct MarketBadgeQuery {
    metric: Option<String>,
}

fn parse_window(raw: Option<&str>) -> RankingWindow {
    match raw
        .map(str::trim)
        .unwrap_or("all")
        .to_ascii_lowercase()
        .as_str()
    {
        "24h" => RankingWindow::Last24h,
        "7d" => RankingWindow::Last7d,
        "30d" => RankingWindow::Last30d,
        _ => RankingWindow::All,
    }
}

pub fn market_router() -> Router<StudioService> {
    Router::new()
        .route("/api/market/v1/snapshot", get(market_snapshot_handler))
        .route("/api/market/v1/global", get(market_global_handler))
        .route("/api/market/v1/assets", get(market_assets_handler))
        .route(
            "/api/market/v1/assets/:slug",
            get(market_asset_detail_handler),
        )
        .route("/api/market/v1/providers", get(market_providers_handler))
        .route(
            "/api/market/v1/providers/:id",
            get(market_provider_detail_handler),
        )
        .route("/api/market/v1/categories", get(market_categories_handler))
        .route("/api/market/v1/harnesses", get(market_harnesses_handler))
        .route(
            "/api/market/v1/harnesses/trends",
            get(market_harness_trends_handler),
        )
        .route(
            "/api/market/v1/harnesses/trends/:trend",
            get(market_harness_trend_detail_handler),
        )
        .route(
            "/api/market/v1/harnesses/:id",
            get(market_harness_detail_handler),
        )
        .route("/api/market/v1/methods", get(market_methods_handler))
        .route("/api/market/v1/stream", get(market_stream_sse_handler))
        .route(
            "/api/market/v1/classify-preview",
            post(market_classify_preview_handler),
        )
        .route("/api/market/v1/movers", get(market_movers_handler))
        .route("/api/market/v1/signals", get(market_signals_handler))
        .route("/api/market/v1/protocols", get(market_protocols_handler))
        .route("/api/market/v1/index", get(market_index_handler))
        .route("/api/market/v1/snapshots", get(market_snapshots_handler))
        .route("/api/market/v1/ticker.svg", get(market_ticker_svg_handler))
        .route(
            "/api/market/v1/badge/:provider/:model",
            get(market_badge_svg_handler),
        )
}

fn cached_json_response<T: Serialize>(
    headers: &HeaderMap,
    payload: &T,
    etag_seed: &str,
) -> Response {
    let digest = sha256_hex(etag_seed.as_bytes());
    let etag = format!("\"{}\"", &digest[..24]);

    if let Some(inm) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
    {
        if inm.trim() == etag || inm.trim().trim_start_matches("W/") == etag {
            let mut resp = StatusCode::NOT_MODIFIED.into_response();
            if let Ok(v) = HeaderValue::from_str(&etag) {
                resp.headers_mut().insert(header::ETAG, v);
            }
            resp.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=15, stale-while-revalidate=60"),
            );
            resp.headers_mut().insert(
                SCHEMA_HEADER,
                HeaderValue::from_static(MARKET_SNAPSHOT_SCHEMA_V1),
            );
            return resp;
        }
    }

    let body = match serde_json::to_vec(payload) {
        Ok(b) => b,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "serialization_failed", "detail": e.to_string() })),
            )
                .into_response();
        }
    };

    let mut resp = (StatusCode::OK, body).into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    if let Ok(v) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, v);
    }
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=15, stale-while-revalidate=60"),
    );
    resp.headers_mut().insert(
        SCHEMA_HEADER,
        HeaderValue::from_static(MARKET_SNAPSHOT_SCHEMA_V1),
    );
    resp
}

fn schedule_etag_seed(
    route: &str,
    window: &str,
    schedule: &crate::domain::CuratedScheduleMetadata,
    mutation_seq: u64,
) -> String {
    format!(
        "{MARKET_SNAPSHOT_SCHEMA_V1}:{route}:{window}:{}:{}:{}:{}:{}:{}",
        schedule.revision,
        schedule.observed_turns,
        schedule.observed_models,
        schedule.last_ingest_at_ms.unwrap_or(0),
        schedule.snapshot_sha256.as_deref().unwrap_or("none"),
        mutation_seq,
    )
}

async fn market_snapshot_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let snap = service
        .telemetry()
        .market_snapshot(parse_window(q.window.as_deref()));
    let seed = schedule_etag_seed(
        "snapshot",
        &snap.window,
        &snap.schedule,
        service.telemetry().mutation_seq(),
    );
    cached_json_response(&headers, &snap, &seed)
}

async fn market_global_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let snap = service
        .telemetry()
        .market_snapshot(parse_window(q.window.as_deref()));
    let seed = schedule_etag_seed(
        "global",
        &snap.window,
        &snap.schedule,
        service.telemetry().mutation_seq(),
    );
    cached_json_response(
        &headers,
        &json!({
            "schema": snap.schema,
            "window": snap.window,
            "schedule": snap.schedule,
            "global": snap.global,
        }),
        &seed,
    )
}

async fn market_assets_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let snap = service
        .telemetry()
        .market_snapshot(parse_window(q.window.as_deref()));
    let seed = schedule_etag_seed(
        "assets",
        &snap.window,
        &snap.schedule,
        service.telemetry().mutation_seq(),
    );
    cached_json_response(
        &headers,
        &json!({
            "schema": snap.schema,
            "window": snap.window,
            "schedule": snap.schedule,
            "global": snap.global,
            "assets": snap.assets,
            "venues": snap.venues,
        }),
        &seed,
    )
}

async fn market_asset_detail_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let win = parse_window(q.window.as_deref());
    let snap = service.telemetry().market_snapshot(win);
    let needle = crate::domain::canonical_model_slug(&slug);
    let seed = schedule_etag_seed(
        &format!("asset:{needle}"),
        &snap.window,
        &snap.schedule,
        service.telemetry().mutation_seq(),
    );
    match snap
        .assets
        .into_iter()
        .find(|a| a.slug == needle || a.canonical_model_id == needle)
    {
        Some(asset) => cached_json_response(
            &headers,
            &json!({
                "schema": snap.schema,
                "window": snap.window,
                "schedule": snap.schedule,
                "asset": asset,
            }),
            &seed,
        ),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "asset_not_found",
                "slug": slug,
                "message": "No observed HEAV3NS-MICRO telemetry exists for this canonical model yet."
            })),
        )
            .into_response(),
    }
}

async fn market_providers_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let snap = service
        .telemetry()
        .market_snapshot(parse_window(q.window.as_deref()));
    let seed = schedule_etag_seed(
        "providers",
        &snap.window,
        &snap.schedule,
        service.telemetry().mutation_seq(),
    );
    cached_json_response(
        &headers,
        &json!({
            "schema": snap.schema,
            "window": snap.window,
            "schedule": snap.schedule,
            "global": snap.global,
            "exchanges": snap.exchanges,
        }),
        &seed,
    )
}

async fn market_provider_detail_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let win = parse_window(q.window.as_deref());
    let snap = service.telemetry().market_snapshot(win);
    let norm = crate::domain::global_ranking_provider_factory().normalize_provider_id(&id);
    let seed = schedule_etag_seed(
        &format!("provider:{norm}"),
        &snap.window,
        &snap.schedule,
        service.telemetry().mutation_seq(),
    );
    match snap
        .exchanges
        .into_iter()
        .find(|e| e.id.eq_ignore_ascii_case(&norm) || e.id.eq_ignore_ascii_case(id.trim()))
    {
        Some(exchange) => cached_json_response(
            &headers,
            &json!({
                "schema": snap.schema,
                "window": snap.window,
                "schedule": snap.schedule,
                "exchange": exchange,
            }),
            &seed,
        ),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "provider_not_found",
                "provider": id,
                "message": "Unknown provider identifier."
            })),
        )
            .into_response(),
    }
}

async fn market_harnesses_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let payload = service
        .telemetry()
        .market_harnesses(parse_window(q.window.as_deref()));
    let seed = schedule_etag_seed(
        "harnesses",
        &payload.window,
        &payload.schedule,
        service.telemetry().mutation_seq(),
    );
    cached_json_response(&headers, &payload, &seed)
}

async fn market_harness_trends_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let payload = service
        .telemetry()
        .market_harness_trends(parse_window(q.window.as_deref()), None);
    let seed = schedule_etag_seed(
        "harnesses:trends",
        &payload.window,
        &payload.schedule,
        service.telemetry().mutation_seq(),
    );
    cached_json_response(&headers, &payload, &seed)
}

async fn market_harness_trend_detail_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Path(trend): Path<String>,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let slug = trend.trim().to_ascii_lowercase();
    if !is_valid_harness_trend_slug(&slug) {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "harness_trend_not_found",
                "trend": trend,
                "supported_trends": ["frontier", "latency", "cache", "volume", "ecosystem"],
                "message": "Unknown harness trend slug."
            })),
        )
            .into_response();
    }
    let payload = service
        .telemetry()
        .market_harness_trends(parse_window(q.window.as_deref()), Some(&slug));
    let seed = schedule_etag_seed(
        &format!("harnesses:trends:{slug}"),
        &payload.window,
        &payload.schedule,
        service.telemetry().mutation_seq(),
    );
    cached_json_response(&headers, &payload, &seed)
}

async fn market_harness_detail_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let win = parse_window(q.window.as_deref());
    let payload = service.telemetry().market_harnesses(win);
    let needle = crate::domain::global_ranking_harness_factory().normalize_harness_id(&id);
    let seed = schedule_etag_seed(
        &format!("harness:{needle}"),
        &payload.window,
        &payload.schedule,
        service.telemetry().mutation_seq(),
    );
    match payload.harnesses.into_iter().find(|h| h.id == needle) {
        Some(harness) => cached_json_response(
            &headers,
            &json!({
                "schema": payload.schema,
                "window": payload.window,
                "schedule": payload.schedule,
                "harness": harness,
            }),
            &seed,
        ),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "harness_not_found",
                "id": id,
                "message": "No registered or observed harness matches this identifier."
            })),
        )
            .into_response(),
    }
}

async fn market_methods_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let payload = service
        .telemetry()
        .market_methods(parse_window(q.window.as_deref()));
    let seed = schedule_etag_seed(
        "methods",
        &payload.window,
        &payload.schedule,
        service.telemetry().mutation_seq(),
    );
    cached_json_response(&headers, &payload, &seed)
}

#[derive(Debug, Default, Deserialize)]
struct MarketStreamFilter {
    harness: Option<String>,
    category: Option<String>,
    provider: Option<String>,
    method: Option<String>,
    provider_method: Option<String>,
}

/// Public, strictly zero-PII 150ms micro-batch coalesced SSE stream (`GET /api/market/v1/stream`).
/// Filters optionally by `harness`, `category`, `provider`, `method`, or `provider_method` and
/// emits ONLY aggregated delta counts + live pool/shard telemetry (never raw turn records).
async fn market_stream_sse_handler(
    State(service): State<StudioService>,
    Query(filter): Query<MarketStreamFilter>,
) -> Response {
    let mut rx = service.telemetry().subscribe();
    let telemetry = service.telemetry().clone();
    let harness_factory = global_ranking_harness_factory();
    let provider_factory = global_ranking_provider_factory();

    let f_harness = filter
        .harness
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|h| harness_factory.normalize_harness_id(h));
    let f_category = filter
        .category
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let f_provider = filter
        .provider
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|p| provider_factory.normalize_provider_id(p));
    let f_method = filter
        .method
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let f_prov_method = filter
        .provider_method
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    let s = stream! {
        let meta = telemetry.schedule_metadata();
        let ready = json!({
            "schema": "meowacc.market.stream/v1",
            "connected": true,
            "coalesce_ms": 150,
            "revision": meta.revision,
            "observed_turns": meta.observed_turns,
            "observed_models": meta.observed_models,
            "filters": {
                "harness": f_harness,
                "category": f_category,
                "provider": f_provider,
                "method": f_method,
                "provider_method": f_prov_method,
            },
            "pool": telemetry.pool_stats(),
        })
        .to_string();
        yield Ok::<Event, Infallible>(Event::default().event("ready").data(ready));

        loop {
            let mut batch_turns = 0u64;
            let mut lagged_turns = 0u64;
            let mut batch_raw_tokens = 0u64;
            let mut harnesses = BTreeSet::new();
            let mut categories = BTreeSet::new();
            let mut providers = BTreeSet::new();
            let mut methods = BTreeSet::new();
            let mut provider_methods = BTreeSet::new();

            let mut received: Vec<crate::domain::TelemetryEvent> = Vec::new();
            match rx.recv().await {
                Ok(ev) => received.push(ev),
                Err(RecvError::Lagged(skipped)) => {
                    lagged_turns = lagged_turns.saturating_add(skipped);
                }
                Err(RecvError::Closed) => break,
            }

            // 150ms micro-batch coalescing window: collapses bursty MCP batches into 1 crisp frame.
            tokio::time::sleep(Duration::from_millis(150)).await;
            while let Ok(ev) = rx.try_recv() {
                received.push(ev);
            }

            for ev in received {
                let resolved_h = harness_factory.resolve(&ev.harness);
                let norm_p = provider_factory.normalize_provider_id(&ev.provider);
                let cls_src = if ev.classification_source.trim().is_empty() {
                    if resolved_h.id == "meowacc" {
                        "native_glxb".to_string()
                    } else {
                        "explicit_arg".to_string()
                    }
                } else {
                    ev.classification_source.trim().to_ascii_lowercase()
                };
                let prov_src = if ev.provider_inference_source.trim().is_empty() {
                    "explicit_provider".to_string()
                } else {
                    ev.provider_inference_source.trim().to_ascii_lowercase()
                };

                if let Some(ref fh) = f_harness {
                    if resolved_h.id != *fh {
                        continue;
                    }
                }
                if let Some(ref fc) = f_category {
                    if resolved_h.category_slug != *fc && ev.execution.turn_kind.as_str() != fc.as_str() {
                        continue;
                    }
                }
                if let Some(ref fp) = f_provider {
                    if norm_p != *fp {
                        continue;
                    }
                }
                if let Some(ref fm) = f_method {
                    if cls_src != *fm {
                        continue;
                    }
                }
                if let Some(ref fpm) = f_prov_method {
                    if prov_src != *fpm {
                        continue;
                    }
                }

                batch_turns += 1;
                batch_raw_tokens = batch_raw_tokens.saturating_add(
                    ev.tokens
                        .prompt_tokens
                        .saturating_add(ev.tokens.completion_tokens),
                );
                harnesses.insert(resolved_h.id);
                categories.insert(resolved_h.category_slug);
                providers.insert(norm_p);
                methods.insert(cls_src);
                provider_methods.insert(prov_src);
            }
            batch_turns = batch_turns.saturating_add(lagged_turns);

            if batch_turns == 0 {
                continue;
            }

            let cur = telemetry.schedule_metadata();
            let delta = json!({
                "schema": "meowacc.market.stream/v1",
                "revision": cur.revision,
                "observed_turns": cur.observed_turns,
                "observed_models": cur.observed_models,
                "batch_turns": batch_turns,
                "batch_raw_tokens": batch_raw_tokens,
                "harnesses_touched": harnesses.into_iter().collect::<Vec<_>>(),
                "categories_touched": categories.into_iter().collect::<Vec<_>>(),
                "providers_touched": providers.into_iter().collect::<Vec<_>>(),
                "methods_touched": methods.into_iter().collect::<Vec<_>>(),
                "provider_methods_touched": provider_methods.into_iter().collect::<Vec<_>>(),
                "pool": telemetry.pool_stats(),
                "updated_at_ms": cur.last_ingest_at_ms,
            })
            .to_string();
            yield Ok(Event::default().event("market_delta").data(delta));
        }
    };

    let mut resp = Sse::new(s)
        .keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(20))
                .text("ping"),
        )
        .into_response();
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-transform"),
    );
    resp.headers_mut().insert(
        HeaderName::from_static("x-accel-buffering"),
        HeaderValue::from_static("no"),
    );
    resp
}

async fn market_categories_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let snap = service
        .telemetry()
        .market_snapshot(parse_window(q.window.as_deref()));
    let seed = schedule_etag_seed(
        "categories",
        &snap.window,
        &snap.schedule,
        service.telemetry().mutation_seq(),
    );
    cached_json_response(
        &headers,
        &json!({
            "schema": snap.schema,
            "window": snap.window,
            "schedule": snap.schedule,
            "global": snap.global,
            "categories": snap.categories,
        }),
        &seed,
    )
}

async fn market_movers_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let win = parse_window(q.window.as_deref());
    let snap = service.telemetry().market_snapshot(win);
    let movers = service.telemetry().market_movers(win);
    let seed = schedule_etag_seed(
        "movers",
        &snap.window,
        &snap.schedule,
        service.telemetry().mutation_seq(),
    );
    cached_json_response(
        &headers,
        &json!({
            "schema": snap.schema,
            "window": snap.window,
            "schedule": snap.schedule,
            "global": snap.global,
            "movers": movers,
        }),
        &seed,
    )
}

async fn market_signals_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let win = parse_window(q.window.as_deref());
    let snap = service.telemetry().market_snapshot(win);
    let signals = service.telemetry().market_signals(win);
    let seed = schedule_etag_seed(
        "signals",
        &snap.window,
        &snap.schedule,
        service.telemetry().mutation_seq(),
    );
    cached_json_response(
        &headers,
        &json!({
            "schema": snap.schema,
            "window": snap.window,
            "schedule": snap.schedule,
            "global": snap.global,
            "signals": signals,
        }),
        &seed,
    )
}

async fn market_protocols_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let win = parse_window(q.window.as_deref());
    let snap = service.telemetry().market_snapshot(win);
    let protocols = service.telemetry().market_protocols(win);
    let seed = schedule_etag_seed(
        "protocols",
        &snap.window,
        &snap.schedule,
        service.telemetry().mutation_seq(),
    );
    cached_json_response(
        &headers,
        &json!({
            "schema": snap.schema,
            "window": snap.window,
            "schedule": snap.schedule,
            "global": snap.global,
            "protocols": protocols,
        }),
        &seed,
    )
}

async fn market_index_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(q): Query<MarketWindowQuery>,
) -> Response {
    let win = parse_window(q.window.as_deref());
    let snap = service.telemetry().market_snapshot(win);
    let index = service.telemetry().meow_benchmark_index(win);
    let seed = schedule_etag_seed(
        "index",
        &snap.window,
        &snap.schedule,
        service.telemetry().mutation_seq(),
    );
    cached_json_response(
        &headers,
        &json!({
            "schema": snap.schema,
            "window": snap.window,
            "schedule": snap.schedule,
            "global": snap.global,
            "index": index,
        }),
        &seed,
    )
}

async fn market_snapshots_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    let snap = service.telemetry().market_snapshot(RankingWindow::All);
    let publications = service.telemetry().publication_history(64);
    let glxb_shards = service.telemetry().glxb_shard_catalog();
    let persistence = service.telemetry().d1_persistence_stats();
    let seed = format!(
        "{}:pubs={}:shards={}",
        schedule_etag_seed(
            "snapshots",
            &snap.window,
            &snap.schedule,
            service.telemetry().mutation_seq(),
        ),
        publications.len(),
        glxb_shards.len()
    );
    cached_json_response(
        &headers,
        &json!({
            "schema": snap.schema,
            "schedule": snap.schedule,
            "global": snap.global,
            "publications": publications,
            "glxb_shards": glxb_shards,
            "persistence": persistence,
        }),
        &seed,
    )
}

fn cached_svg_response(headers: &HeaderMap, svg: String, etag_seed: &str) -> Response {
    let digest = sha256_hex(etag_seed.as_bytes());
    let etag = format!("\"{}\"", &digest[..24]);
    if let Some(inm) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
    {
        if inm.trim() == etag || inm.trim().trim_start_matches("W/") == etag {
            let mut resp = StatusCode::NOT_MODIFIED.into_response();
            if let Ok(v) = HeaderValue::from_str(&etag) {
                resp.headers_mut().insert(header::ETAG, v);
            }
            resp.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=60, stale-while-revalidate=300"),
            );
            resp.headers_mut().insert(
                SCHEMA_HEADER,
                HeaderValue::from_static(MARKET_SNAPSHOT_SCHEMA_V1),
            );
            return resp;
        }
    }
    let mut resp = (StatusCode::OK, svg).into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("image/svg+xml; charset=utf-8"),
    );
    if let Ok(v) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, v);
    }
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=60, stale-while-revalidate=300"),
    );
    resp.headers_mut().insert(
        SCHEMA_HEADER,
        HeaderValue::from_static(MARKET_SNAPSHOT_SCHEMA_V1),
    );
    resp
}

/// Live embeddable CoinMarketCap-style horizontal SVG Ticker Strip for GitHub READMEs & dashboards:
/// `GET /api/market/v1/ticker.svg`
async fn market_ticker_svg_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    let snap = service.telemetry().market_snapshot(RankingWindow::All);
    let seed = schedule_etag_seed(
        "ticker.svg",
        &snap.window,
        &snap.schedule,
        service.telemetry().mutation_seq(),
    );
    let top_assets: Vec<_> = snap.assets.iter().take(4).collect();
    let cap_str = format_compact_tokens_badge(snap.global.total_verified_token_cap);
    let ship_pct = snap.global.blended_ship_rate_pct.round() as u64;
    let header_label = xml_escape(&format!(
        "MEOW/ACC · {} vTOK · {}% SHIP · REV #{}",
        cap_str, ship_pct, snap.schedule.revision
    ));

    let cell_w: u32 = 236;
    let pad: u32 = 12;
    let count = top_assets.len().max(1) as u32;
    let total_w = (pad * 2 + count * cell_w + (count.saturating_sub(1)) * 10).max(520);
    let total_h: u32 = 76;

    let mut cells = String::new();
    for (idx, asset) in top_assets.iter().enumerate() {
        let x = pad + (idx as u32) * (cell_w + 10);
        let accent = if asset.verified_ship_rate >= 0.80 {
            "#30d158"
        } else if asset.verified_ship_rate >= 0.55 {
            "#ffb340"
        } else {
            "#ff5c7c"
        };
        let ticker = xml_escape(&asset.ticker);
        let stat = xml_escape(&format!(
            "{:.1} vel · {}% ship",
            asset.zenith_velocity_score,
            (asset.verified_ship_rate * 100.0).round() as u64
        ));
        let sub = xml_escape(&format!(
            "{} vTOK · {}% cache",
            format_compact_tokens_badge(asset.verified_token_cap),
            (asset.kv_cache_hit_rate * 100.0).round() as u64
        ));
        cells.push_str(&format!(
            r##"<rect x="{x}" y="30" width="{cell_w}" height="38" rx="8" fill="#0d1221" stroke="rgba(169,185,255,0.22)"/>
  <circle cx="{dot_x}" cy="44" r="3.5" fill="{accent}"/>
  <text x="{tx}" y="47" fill="#ffffff" font-size="11" font-weight="700">{ticker}</text>
  <text x="{rx}" y="47" text-anchor="end" fill="{accent}" font-size="10.5" font-weight="700">{stat}</text>
  <text x="{sx}" y="61" fill="#a9b9ff" font-size="9.5">{sub}</text>"##,
            dot_x = x + 11,
            tx = x + 20,
            rx = x + cell_w - 10,
            sx = x + 11,
        ));
    }

    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{total_w}" height="{total_h}" role="img" aria-label="{header_label}">
  <rect width="{total_w}" height="{total_h}" rx="12" fill="#070a12" stroke="rgba(255,45,141,0.45)"/>
  <g font-family="ui-monospace,SFMono-Regular,Menlo,monospace">
    <text x="{pad}" y="20" fill="#ff8bc3" font-size="10.5" font-weight="700">{header_label}</text>
    <text x="{right_edge}" y="20" text-anchor="end" fill="#9fb2ef" font-size="10">meowacc.com</text>
    {cells}
  </g>
</svg>"##,
        right_edge = total_w - pad,
    );

    cached_svg_response(&headers, svg, &seed)
}

fn format_compact_tokens_badge(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.2}B", n as f64 / 1_000_000_000.0)
    } else if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn format_badge_metric_text(
    metric: &str,
    ship_rate: f64,
    velocity: f64,
    cache_rate: f64,
    verified_cap: u64,
    p50_ms: u64,
    venues: Option<usize>,
) -> String {
    let ship_pct = (ship_rate * 100.0).round() as u64;
    let cache_pct = (cache_rate * 100.0).round() as u64;
    match metric {
        "cap" | "vtok" => format!(
            "{} vTOK · {ship_pct}% ship",
            format_compact_tokens_badge(verified_cap)
        ),
        "cache" => format!("{cache_pct}% KV-cache · {ship_pct}% ship"),
        "latency" | "p50" => {
            if p50_ms >= 1_000 {
                format!("{:.1}s p50 · {ship_pct}% ship", p50_ms as f64 / 1000.0)
            } else {
                format!("{p50_ms}ms p50 · {ship_pct}% ship")
            }
        }
        "ship" => match venues {
            Some(v) if v > 1 => format!("{ship_pct}% verified ship · {v} venues"),
            _ => format!("{ship_pct}% verified ship · {velocity:.1} vel"),
        },
        _ => match venues {
            Some(v) if v > 1 => format!("{ship_pct}% ship · {velocity:.1} vel · {v} venues"),
            _ => format!("{ship_pct}% ship · {velocity:.1} vel · {cache_pct}% cache"),
        },
    }
}

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Live embeddable SVG shield badge for GitHub READMEs & status pages:
/// `GET /api/market/v1/badge/:provider/:model` (supports `canonical` provider alias, optional `.svg`
/// suffix, and `?metric=velocity|ship|cap|cache|latency`).
async fn market_badge_svg_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Path((provider, raw_model)): Path<(String, String)>,
    Query(q): Query<MarketBadgeQuery>,
) -> Response {
    let clean_model = raw_model.strip_suffix(".svg").unwrap_or(&raw_model);
    let metric = q
        .metric
        .as_deref()
        .map(str::trim)
        .unwrap_or("summary")
        .to_ascii_lowercase();
    let factory = crate::domain::global_ranking_provider_factory();
    let snap = service.telemetry().market_snapshot(RankingWindow::All);
    let seed = schedule_etag_seed(
        &format!("badge:{provider}:{clean_model}:{metric}"),
        &snap.window,
        &snap.schedule,
        service.telemetry().mutation_seq(),
    );

    let (left_text, right_text, accent_hex) = if provider.eq_ignore_ascii_case("index") {
        let idx = service.telemetry().meow_benchmark_index(RankingWindow::All);
        let accent = if idx.value >= 75.0 {
            "#30d158"
        } else if idx.value >= 55.0 {
            "#ffb340"
        } else {
            "#ff5c7c"
        };
        (
            format!("MEOW/ACC · {}", idx.symbol),
            format!(
                "{:.1} idx · {} vTOK · {} assets",
                idx.value,
                format_compact_tokens_badge(idx.total_verified_token_cap),
                idx.constituent_count
            ),
            accent,
        )
    } else if provider.eq_ignore_ascii_case("harness") {
        let h_factory = crate::domain::global_ranking_harness_factory();
        let needle = h_factory.normalize_harness_id(clean_model);
        let harnesses_resp = service.telemetry().market_harnesses(RankingWindow::All);
        if let Some(h) = harnesses_resp
            .harnesses
            .into_iter()
            .find(|h| h.id == needle)
        {
            if h.observed_live {
                let accent = if h.verified_ship_rate >= 0.80 {
                    "#30d158"
                } else if h.verified_ship_rate >= 0.55 {
                    "#ffb340"
                } else {
                    "#ff5c7c"
                };
                let top_prov = h
                    .provider_breakdown
                    .first()
                    .map(|p| format!(" · {}", p.provider_display_name))
                    .unwrap_or_default();
                (
                    format!("MEOW/ACC · {}", h.display_name),
                    format!(
                        "{} tok · {}% ship{top_prov}",
                        format_compact_tokens_badge(h.raw_token_volume),
                        (h.verified_ship_rate * 100.0).round() as u64
                    ),
                    accent,
                )
            } else {
                (
                    format!("MEOW/ACC · {}", h.display_name),
                    "ready to sync via /mcp".to_string(),
                    "#2849bc",
                )
            }
        } else {
            (
                format!("MEOW/ACC · {clean_model}"),
                "sync via /mcp".to_string(),
                "#2849bc",
            )
        }
    } else if provider.eq_ignore_ascii_case("canonical") {
        let needle = crate::domain::canonical_model_slug(clean_model);
        if let Some(a) = snap
            .assets
            .iter()
            .find(|a| a.slug == needle || a.canonical_model_id == needle)
        {
            let accent = if a.verified_ship_rate >= 0.80 {
                "#30d158"
            } else if a.verified_ship_rate >= 0.55 {
                "#ffb340"
            } else {
                "#ff5c7c"
            };
            (
                format!("MEOW/ACC · {}", a.ticker),
                format_badge_metric_text(
                    &metric,
                    a.verified_ship_rate,
                    a.zenith_velocity_score,
                    a.kv_cache_hit_rate,
                    a.verified_token_cap,
                    a.p50_ms,
                    Some(a.venue_count),
                ),
                accent,
            )
        } else {
            (
                format!("MEOW/ACC · {}", clean_model.to_ascii_uppercase()),
                "awaiting HEAV3NS-MICRO turns".to_string(),
                "#2849bc",
            )
        }
    } else {
        let norm_provider = factory.normalize_provider_id(&provider);
        let norm_model = factory.resolve_model(&norm_provider, clean_model).model_id;
        let venue = snap.venues.iter().find(|v| {
            v.provider.eq_ignore_ascii_case(&norm_provider)
                && (v.model.eq_ignore_ascii_case(&norm_model)
                    || v.canonical_slug == crate::domain::canonical_model_slug(clean_model))
        });

        if let Some(v) = venue {
            let accent = if v.verified_ship_rate >= 0.80 {
                "#30d158"
            } else if v.verified_ship_rate >= 0.55 {
                "#ffb340"
            } else {
                "#ff5c7c"
            };
            (
                format!("MEOW/ACC · {}", v.ticker),
                format_badge_metric_text(
                    &metric,
                    v.verified_ship_rate,
                    v.zenith_velocity_score,
                    v.kv_cache_hit_rate,
                    v.verified_token_cap,
                    v.p50_ms,
                    None,
                ),
                accent,
            )
        } else {
            (
                format!(
                    "MEOW/ACC · {}",
                    factory
                        .resolve_model(&norm_provider, clean_model)
                        .provider_monogram
                ),
                "awaiting HEAV3NS-MICRO turns".to_string(),
                "#2849bc",
            )
        }
    };

    let left_escaped = xml_escape(&left_text);
    let right_escaped = xml_escape(&right_text);
    let left_w = (left_text.len() as u32 * 7 + 22).max(110);
    let right_w = (right_text.len() as u32 * 6 + 24).max(140);
    let total_w = left_w + right_w;
    let left_cx = left_w / 2;
    let right_cx = left_w + right_w / 2;

    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{total_w}" height="24" role="img" aria-label="{left_escaped}: {right_escaped}">
  <rect width="{total_w}" height="24" rx="6" fill="#070a12"/>
  <rect x="{left_w}" width="{right_w}" height="24" rx="6" fill="{accent_hex}" fill-opacity="0.18"/>
  <rect width="{total_w}" height="24" rx="6" fill="none" stroke="{accent_hex}" stroke-opacity="0.55"/>
  <g font-family="ui-monospace,SFMono-Regular,Menlo,monospace" font-size="11" font-weight="700" text-anchor="middle">
    <text x="{left_cx}" y="16" fill="#f4f6ff">{left_escaped}</text>
    <text x="{right_cx}" y="16" fill="{accent_hex}">{right_escaped}</text>
  </g>
</svg>"##
    );

    cached_svg_response(&headers, svg, &seed)
}

#[derive(Debug, Default, Deserialize)]
struct ClassifyPreviewRequest {
    harness: Option<String>,
    client_name: Option<String>,
    website_url: Option<String>,
    extension_id: Option<String>,
    user_agent: Option<String>,
    env_marker: Option<String>,
    tools_used: Option<Vec<String>>,
    provider: Option<String>,
    api_host: Option<String>,
    model: Option<String>,
}

/// Public, stateless dry-run preview of the 10-tier harness & 7-tier provider auto-classifiers
/// used by the `/harnesses` workbench without exposing authenticated `/mcp` mutations.
async fn market_classify_preview_handler(Json(req): Json<ClassifyPreviewRequest>) -> Response {
    let tools = req.tools_used.unwrap_or_default();
    let tool_refs: Vec<&str> = tools.iter().map(String::as_str).take(32).collect();
    let classification = classify_harness(&HarnessClassificationSignals {
        explicit_arg: req.harness.as_deref(),
        explicit_header: None,
        extension_id: req.extension_id.as_deref(),
        mcp_client_name: req.client_name.as_deref(),
        mcp_client_title: None,
        mcp_client_description: None,
        mcp_client_website_url: req.website_url.as_deref(),
        mcp_client_version: None,
        mcp_capability_keys: &[],
        x_client_name: None,
        user_agent: req.user_agent.as_deref(),
        sec_ch_ua: None,
        sec_ch_ua_platform: None,
        x_stainless_os: None,
        x_stainless_arch: None,
        origin_or_referer: None,
        x_title: None,
        env_marker: req.env_marker.as_deref(),
        runtime_version: None,
        tool_names: &tool_refs,
    });
    let raw_model = req.model.as_deref().unwrap_or("claude-sonnet-4.5");
    let provider_classification = classify_provider_and_model(&ProviderClassificationSignals {
        harness_id: &classification.harness_id,
        explicit_provider: req.provider.as_deref(),
        api_host: req.api_host.as_deref(),
        provider_header_hint: None,
        raw_model,
    });
    let inferred_billing_kind = infer_billing_kind(
        &provider_classification.provider_id,
        BillingKind::Unknown,
        None,
    );
    let mut resp = (
        StatusCode::OK,
        Json(json!({
            "schema": "meowacc.market.classify_preview/v1",
            "classification": classification,
            "provider_classification": provider_classification,
            "inferred_billing_kind": inferred_billing_kind
        })),
    )
        .into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}
