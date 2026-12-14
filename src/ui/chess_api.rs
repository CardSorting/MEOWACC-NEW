// [LAYER: UI]
//! HTTP REST & SSE API for the **MEOW/ACC Pooled Chess ELO & Online Matchmaking Arena**
//! (`/api/chess/v1/*`).
//!
//! Public read surfaces (`/overview`, `/leaderboard`, `/matches/:id`) expose pooled rankings
//! and live game state with ETag support; matchmaking and gameplay mutations enforce strict
//! session/Bearer authentication (`extract_auth_principal`) with `Cache-Control: no-store`.

use std::convert::Infallible;
use std::time::Duration;

use async_stream::stream;
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode},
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
    ChessPool, CreateChessChallengeRequest, JoinChessQueueRequest, RespondDrawRequest, StudioError,
    SubmitChessMoveRequest, CHESS_ARENA_SCHEMA_V1,
};
use crate::plumbing::sha256_hex;
use crate::ui::auth_api::extract_auth_principal;
use crate::ui::http_helpers::{map_error, validate_resource_id};

const SCHEMA_HEADER: HeaderName = HeaderName::from_static("x-meowacc-schema");

#[derive(Debug, Default, Deserialize)]
struct LeaderboardQuery {
    pool: Option<String>,
    include_provisional: Option<bool>,
    limit: Option<usize>,
}

pub fn chess_router() -> Router<StudioService> {
    Router::new()
        .route("/api/chess/v1/overview", get(overview_handler))
        .route("/api/chess/v1/leaderboard", get(leaderboard_handler))
        .route("/api/chess/v1/profile/me", get(my_profile_handler))
        .route("/api/chess/v1/queue/join", post(queue_join_handler))
        .route("/api/chess/v1/queue/status", get(queue_status_handler))
        .route("/api/chess/v1/queue/cancel", post(queue_cancel_handler))
        .route("/api/chess/v1/challenges", post(create_challenge_handler))
        .route(
            "/api/chess/v1/challenges/:code/accept",
            post(accept_challenge_handler),
        )
        .route(
            "/api/chess/v1/challenges/:code/cancel",
            post(cancel_challenge_handler),
        )
        .route("/api/chess/v1/matches/:id", get(get_match_handler))
        .route("/api/chess/v1/matches/:id/pgn", get(get_match_pgn_handler))
        .route(
            "/api/chess/v1/matches/:id/stream",
            get(match_stream_sse_handler),
        )
        .route("/api/chess/v1/matches/:id/move", post(submit_move_handler))
        .route(
            "/api/chess/v1/matches/:id/resign",
            post(resign_match_handler),
        )
        .route("/api/chess/v1/matches/:id/abort", post(abort_match_handler))
        .route(
            "/api/chess/v1/matches/:id/draw/offer",
            post(offer_draw_handler),
        )
        .route(
            "/api/chess/v1/matches/:id/draw/respond",
            post(respond_draw_handler),
        )
        .route(
            "/api/chess/v1/matches/:id/claim-timeout",
            post(claim_timeout_handler),
        )
        .route(
            "/api/chess/v1/matches/:id/rematch",
            post(request_rematch_handler),
        )
}

fn no_store_json<T: serde::Serialize>(status: StatusCode, payload: &T) -> Response {
    let mut resp = (status, Json(payload)).into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp.headers_mut().insert(
        SCHEMA_HEADER,
        HeaderValue::from_static(CHESS_ARENA_SCHEMA_V1),
    );
    resp
}

fn cached_public_json<T: serde::Serialize>(
    headers: &HeaderMap,
    payload: &T,
    seed: &str,
) -> Response {
    let digest = sha256_hex(seed.as_bytes());
    let etag = format!("\"{}\"", &digest[..24]);
    if let Some(inm) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
    {
        let cleaned = inm.trim().trim_start_matches("W/");
        if cleaned == etag {
            let mut resp = StatusCode::NOT_MODIFIED.into_response();
            if let Ok(v) = HeaderValue::from_str(&etag) {
                resp.headers_mut().insert(header::ETAG, v);
            }
            resp.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=5, must-revalidate"),
            );
            resp.headers_mut().insert(
                SCHEMA_HEADER,
                HeaderValue::from_static(CHESS_ARENA_SCHEMA_V1),
            );
            return resp;
        }
    }
    let mut resp = (StatusCode::OK, Json(payload)).into_response();
    if let Ok(v) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, v);
    }
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=5, must-revalidate"),
    );
    resp.headers_mut().insert(
        SCHEMA_HEADER,
        HeaderValue::from_static(CHESS_ARENA_SCHEMA_V1),
    );
    resp
}

fn resolve_player_identity(
    service: &StudioService,
    headers: &HeaderMap,
    method: &Method,
) -> Result<(String, String), StudioError> {
    let principal = extract_auth_principal(service, headers, method)?;
    let (account, _) = service.auth_get_me(&principal)?;
    let display = if account.display_name.trim().is_empty() {
        account
            .email
            .split('@')
            .next()
            .unwrap_or("Player")
            .to_string()
    } else {
        account.display_name
    };
    Ok((principal.account_id, display))
}

async fn overview_handler(State(service): State<StudioService>, headers: HeaderMap) -> Response {
    let overview = service.chess().get_arena_overview();
    let seed =
        serde_json::to_string(&(&overview.pools, &overview.recent_matches)).unwrap_or_default();
    cached_public_json(&headers, &overview, &format!("chess-overview:{seed}"))
}

async fn leaderboard_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Query(query): Query<LeaderboardQuery>,
) -> Response {
    let pool = query
        .pool
        .as_deref()
        .and_then(ChessPool::parse)
        .unwrap_or(ChessPool::Blitz);
    let include_provisional = query.include_provisional.unwrap_or(true);
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let entries = service
        .chess()
        .get_leaderboard(pool, include_provisional, limit);
    let payload = json!({
        "schema": CHESS_ARENA_SCHEMA_V1,
        "pool": pool,
        "pool_label": pool.label(),
        "include_provisional": include_provisional,
        "total": entries.len(),
        "entries": entries,
    });
    let seed = serde_json::to_string(&payload).unwrap_or_default();
    cached_public_json(&headers, &payload, &seed)
}

async fn my_profile_handler(State(service): State<StudioService>, headers: HeaderMap) -> Response {
    let (account_id, display_name) = match resolve_player_identity(&service, &headers, &Method::GET)
    {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    match service
        .chess()
        .get_player_profile(&account_id, &display_name)
    {
        Ok(profile) => no_store_json(StatusCode::OK, &profile),
        Err(e) => map_error(e),
    }
}

async fn queue_join_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Json(req): Json<JoinChessQueueRequest>,
) -> Response {
    let (account_id, display_name) =
        match resolve_player_identity(&service, &headers, &Method::POST) {
            Ok(id) => id,
            Err(e) => return map_error(e),
        };
    match service.chess().join_queue(&account_id, &display_name, req) {
        Ok(status) => no_store_json(StatusCode::OK, &status),
        Err(e) => map_error(e),
    }
}

async fn queue_status_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    let (account_id, _) = match resolve_player_identity(&service, &headers, &Method::GET) {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    match service.chess().poll_queue_status(&account_id) {
        Ok(status) => no_store_json(StatusCode::OK, &status),
        Err(e) => map_error(e),
    }
}

async fn queue_cancel_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    let (account_id, _) = match resolve_player_identity(&service, &headers, &Method::POST) {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    let cancelled = service.chess().cancel_queue(&account_id);
    no_store_json(
        StatusCode::OK,
        &json!({ "cancelled": cancelled, "state": "idle" }),
    )
}

async fn create_challenge_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Json(req): Json<CreateChessChallengeRequest>,
) -> Response {
    let (account_id, display_name) =
        match resolve_player_identity(&service, &headers, &Method::POST) {
            Ok(id) => id,
            Err(e) => return map_error(e),
        };
    match service
        .chess()
        .create_challenge(&account_id, &display_name, req)
    {
        Ok(challenge) => no_store_json(StatusCode::CREATED, &challenge),
        Err(e) => map_error(e),
    }
}

async fn accept_challenge_handler(
    State(service): State<StudioService>,
    Path(code): Path<String>,
    headers: HeaderMap,
) -> Response {
    let code = match validate_resource_id(&code, "challenge") {
        Ok(c) => c,
        Err(e) => return map_error(e),
    };
    let (account_id, display_name) =
        match resolve_player_identity(&service, &headers, &Method::POST) {
            Ok(id) => id,
            Err(e) => return map_error(e),
        };
    match service
        .chess()
        .accept_challenge(&code, &account_id, &display_name)
    {
        Ok(view) => no_store_json(StatusCode::OK, &view),
        Err(e) => map_error(e),
    }
}

async fn cancel_challenge_handler(
    State(service): State<StudioService>,
    Path(code): Path<String>,
    headers: HeaderMap,
) -> Response {
    let code = match validate_resource_id(&code, "challenge") {
        Ok(c) => c,
        Err(e) => return map_error(e),
    };
    let (account_id, _) = match resolve_player_identity(&service, &headers, &Method::POST) {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    let cancelled = service.chess().cancel_challenge(&code, &account_id);
    no_store_json(StatusCode::OK, &json!({ "cancelled": cancelled }))
}

async fn get_match_handler(
    State(service): State<StudioService>,
    Path(match_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let match_id = match validate_resource_id(&match_id, "match") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    let viewer_id = extract_auth_principal(&service, &headers, &Method::GET)
        .ok()
        .map(|p| p.account_id);
    match service.chess().get_match(&match_id, viewer_id.as_deref()) {
        Ok(view) => no_store_json(StatusCode::OK, &view),
        Err(e) => map_error(e),
    }
}

async fn get_match_pgn_handler(
    State(service): State<StudioService>,
    Path(match_id): Path<String>,
) -> Response {
    let match_id = match validate_resource_id(&match_id, "match") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    match service.chess().export_match_pgn(&match_id) {
        Ok(pgn) => {
            let mut resp = (StatusCode::OK, pgn).into_response();
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/x-chess-pgn; charset=utf-8"),
            );
            resp.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            resp.headers_mut().insert(
                SCHEMA_HEADER,
                HeaderValue::from_static(CHESS_ARENA_SCHEMA_V1),
            );
            resp
        }
        Err(e) => map_error(e),
    }
}

async fn submit_move_handler(
    State(service): State<StudioService>,
    Path(match_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<SubmitChessMoveRequest>,
) -> Response {
    let match_id = match validate_resource_id(&match_id, "match") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    let (account_id, _) = match resolve_player_identity(&service, &headers, &Method::POST) {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    match service.chess().submit_move(
        &match_id,
        &account_id,
        &req.uci,
        req.claim_draw,
        req.expected_ply,
    ) {
        Ok(view) => no_store_json(StatusCode::OK, &view),
        Err(e) => map_error(e),
    }
}

async fn resign_match_handler(
    State(service): State<StudioService>,
    Path(match_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let match_id = match validate_resource_id(&match_id, "match") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    let (account_id, _) = match resolve_player_identity(&service, &headers, &Method::POST) {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    match service.chess().resign_match(&match_id, &account_id) {
        Ok(view) => no_store_json(StatusCode::OK, &view),
        Err(e) => map_error(e),
    }
}

async fn abort_match_handler(
    State(service): State<StudioService>,
    Path(match_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let match_id = match validate_resource_id(&match_id, "match") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    let (account_id, _) = match resolve_player_identity(&service, &headers, &Method::POST) {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    match service.chess().abort_match(&match_id, &account_id) {
        Ok(view) => no_store_json(StatusCode::OK, &view),
        Err(e) => map_error(e),
    }
}

async fn offer_draw_handler(
    State(service): State<StudioService>,
    Path(match_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let match_id = match validate_resource_id(&match_id, "match") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    let (account_id, _) = match resolve_player_identity(&service, &headers, &Method::POST) {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    match service.chess().offer_draw(&match_id, &account_id) {
        Ok(view) => no_store_json(StatusCode::OK, &view),
        Err(e) => map_error(e),
    }
}

async fn respond_draw_handler(
    State(service): State<StudioService>,
    Path(match_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<RespondDrawRequest>,
) -> Response {
    let match_id = match validate_resource_id(&match_id, "match") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    let (account_id, _) = match resolve_player_identity(&service, &headers, &Method::POST) {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    match service
        .chess()
        .respond_draw(&match_id, &account_id, req.accept)
    {
        Ok(view) => no_store_json(StatusCode::OK, &view),
        Err(e) => map_error(e),
    }
}

async fn claim_timeout_handler(
    State(service): State<StudioService>,
    Path(match_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let match_id = match validate_resource_id(&match_id, "match") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    let (account_id, _) = match resolve_player_identity(&service, &headers, &Method::POST) {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    match service.chess().claim_timeout(&match_id, &account_id) {
        Ok(view) => no_store_json(StatusCode::OK, &view),
        Err(e) => map_error(e),
    }
}

async fn request_rematch_handler(
    State(service): State<StudioService>,
    Path(match_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let match_id = match validate_resource_id(&match_id, "match") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    let (account_id, _) = match resolve_player_identity(&service, &headers, &Method::POST) {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    match service.chess().request_rematch(&match_id, &account_id) {
        Ok(view) => no_store_json(StatusCode::OK, &view),
        Err(e) => map_error(e),
    }
}

async fn match_stream_sse_handler(
    State(service): State<StudioService>,
    Path(match_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let match_id = match validate_resource_id(&match_id, "match") {
        Ok(id) => id,
        Err(e) => return map_error(e),
    };
    let viewer_id = extract_auth_principal(&service, &headers, &Method::GET)
        .ok()
        .map(|p| p.account_id);
    // Subscribe BEFORE snapshotting initial match state so zero events are missed in the gap.
    let mut rx = service.chess().subscribe();
    let initial = match service.chess().get_match(&match_id, viewer_id.as_deref()) {
        Ok(view) => view,
        Err(e) => return map_error(e),
    };
    let chess = service.chess().clone();

    let sse_stream = stream! {
        if let Ok(data) = serde_json::to_string(&initial) {
            yield Ok::<Event, Infallible>(Event::default().event("match_snapshot").data(data));
        }
        loop {
            match rx.recv().await {
                Ok(evt) if evt.match_id.as_deref() == Some(match_id.as_str()) => {
                    if let Ok(fresh) = chess.get_match(&match_id, viewer_id.as_deref()) {
                        if let Ok(data) = serde_json::to_string(&fresh) {
                            yield Ok(Event::default().event(evt.event_type).data(data));
                        }
                    }
                }
                Ok(_) => {}
                Err(RecvError::Lagged(_)) => {
                    if let Ok(fresh) = chess.get_match(&match_id, viewer_id.as_deref()) {
                        if let Ok(data) = serde_json::to_string(&fresh) {
                            yield Ok(Event::default().event("match_snapshot").data(data));
                        }
                    }
                }
                Err(RecvError::Closed) => break,
            }
        }
    };

    Sse::new(sse_stream)
        .keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(10))
                .text("ping"),
        )
        .into_response()
}
