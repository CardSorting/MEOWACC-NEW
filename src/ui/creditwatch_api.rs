// [LAYER: UI]
//! Institutional HTTP REST API for **MEOW/ACC CreditWatch** (`/api/creditwatch/v1/*`).
//!
//! Exposes the official Ratings Registry, Methodology (`CW-METH-2026.1`), Provider Credit
//! Opinions, CreditWatch Surveillance Cases, Historical Rating Actions, Auditable Publications,
//! Comparative Credit Analysis, External Evidence lifecycle, Embeddable SVG Credit Rating Shields,
//! and Rating Committee / Analyst Desk workflows with strong `ETag` / `304 Not Modified` support.

use axum::{
    async_trait,
    extract::{FromRequestParts, Path, Query, State},
    http::{header, request::Parts, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;

use crate::core::StudioService;
use crate::domain::{
    CommitteeActionRequest, CreditRating, CreditWatchDirection, PlaceCreditWatchRequest,
    ReleaseOverrideRequest, ResolveCreditWatchRequest, ResolveExternalEvidenceRequest,
    RunPeriodicReviewRequest, StudioError, SubmitExternalEvidenceRequest, CREDITWATCH_SCHEMA_V1,
};
use crate::plumbing::{constant_time_eq, sha256_hex};
use crate::ui::auth_api::extract_auth_principal;
use crate::ui::http_helpers::map_error;

/// Fail-closed institutional governance guard that runs BEFORE JSON body deserialization
/// on every CreditWatch mutation route (`FromRequestParts` executes prior to `FromRequest`).
struct CreditWatchAdmin;

#[async_trait]
impl FromRequestParts<StudioService> for CreditWatchAdmin {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        service: &StudioService,
    ) -> Result<Self, Self::Rejection> {
        let expected_secret = std::env::var("MEOWACC_INTERNAL_SECRET").unwrap_or_default();
        let expected_trimmed = expected_secret.trim();
        if !expected_trimmed.is_empty() {
            if let Some(provided) = parts
                .headers
                .get("x-meowacc-internal-secret")
                .and_then(|v| v.to_str().ok())
                .map(str::trim)
            {
                if constant_time_eq(expected_trimmed.as_bytes(), provided.as_bytes()) {
                    return Ok(Self);
                }
            }
        }

        let principal =
            extract_auth_principal(service, &parts.headers, &parts.method).map_err(map_error)?;
        let authorized = principal
            .permissions
            .iter()
            .any(|p| p == "ops:write" || p == "seats:manage");
        if !authorized {
            return Err(map_error(StudioError::Forbidden(
                "CreditWatch Rating Committee mutations require ops:write or seats:manage authority"
                    .to_string(),
            )));
        }
        Ok(Self)
    }
}

const SCHEMA_HEADER: HeaderName = HeaderName::from_static("x-meowacc-schema");

#[derive(Debug, Default, Deserialize)]
struct ProviderFilterQuery {
    provider: Option<String>,
    limit: Option<usize>,
}

#[derive(Debug, Default, Deserialize)]
struct PublishComparativeRequest {
    author: Option<String>,
}

pub fn creditwatch_router() -> Router<StudioService> {
    Router::new()
        .route("/api/creditwatch/v1/overview", get(overview_handler))
        .route("/api/creditwatch/v1/methodology", get(methodology_handler))
        .route("/api/creditwatch/v1/providers", get(providers_handler))
        .route(
            "/api/creditwatch/v1/providers/:id",
            get(provider_profile_handler),
        )
        .route(
            "/api/creditwatch/v1/creditwatch",
            get(creditwatch_cases_handler),
        )
        .route("/api/creditwatch/v1/actions", get(actions_handler))
        .route(
            "/api/creditwatch/v1/publications",
            get(publications_handler),
        )
        .route(
            "/api/creditwatch/v1/publications/:id",
            get(publication_detail_handler),
        )
        .route("/api/creditwatch/v1/comparative", get(comparative_handler))
        .route(
            "/api/creditwatch/v1/comparative/publish",
            post(publish_comparative_handler),
        )
        .route(
            "/api/creditwatch/v1/surveillance",
            get(surveillance_handler),
        )
        .route(
            "/api/creditwatch/v1/badge/:provider",
            get(provider_badge_svg_handler),
        )
        .route(
            "/api/creditwatch/v1/committee/action",
            post(committee_action_handler),
        )
        .route(
            "/api/creditwatch/v1/committee/release-override",
            post(release_override_handler),
        )
        .route(
            "/api/creditwatch/v1/creditwatch/place",
            post(place_creditwatch_handler),
        )
        .route(
            "/api/creditwatch/v1/creditwatch/:case_id/resolve",
            post(resolve_creditwatch_handler),
        )
        .route(
            "/api/creditwatch/v1/evidence",
            post(submit_external_evidence_handler),
        )
        .route(
            "/api/creditwatch/v1/evidence/:id/resolve",
            post(resolve_external_evidence_handler),
        )
        .route(
            "/api/creditwatch/v1/reviews/run",
            post(run_periodic_review_handler),
        )
}

fn json_with_schema<T: serde::Serialize>(
    status: StatusCode,
    payload: &T,
    cacheable: bool,
) -> Response {
    let mut resp = (status, Json(payload)).into_response();
    resp.headers_mut().insert(
        SCHEMA_HEADER,
        HeaderValue::from_static(CREDITWATCH_SCHEMA_V1),
    );
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(if cacheable {
            "public, max-age=15, stale-while-revalidate=60"
        } else {
            "no-store"
        }),
    );
    resp
}

fn etag_json_response<T: serde::Serialize>(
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
                HeaderValue::from_static("public, max-age=10, must-revalidate"),
            );
            resp.headers_mut().insert(
                SCHEMA_HEADER,
                HeaderValue::from_static(CREDITWATCH_SCHEMA_V1),
            );
            return resp;
        }
    }

    let mut resp = json_with_schema(StatusCode::OK, payload, false);
    if let Ok(v) = HeaderValue::from_str(&etag) {
        resp.headers_mut().insert(header::ETAG, v);
    }
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=10, must-revalidate"),
    );
    resp
}

async fn overview_handler(State(service): State<StudioService>, headers: HeaderMap) -> Response {
    let payload = service.creditwatch().overview();
    let seed = service.creditwatch().etag_seed("overview");
    etag_json_response(&headers, &payload, &seed)
}

async fn methodology_handler(State(service): State<StudioService>, headers: HeaderMap) -> Response {
    let payload = service.creditwatch().methodology();
    let seed = format!("{CREDITWATCH_SCHEMA_V1}:methodology:{}", payload.version);
    etag_json_response(&headers, &payload, &seed)
}

async fn providers_handler(State(service): State<StudioService>, headers: HeaderMap) -> Response {
    let overview = service.creditwatch().overview();
    let seed = service.creditwatch().etag_seed("providers");
    etag_json_response(
        &headers,
        &json!({
            "schema": overview.schema,
            "methodology_version": overview.methodology_version,
            "generated_at_ms": overview.generated_at_ms,
            "stats": overview.stats,
            "registry": overview.registry,
        }),
        &seed,
    )
}

async fn provider_profile_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    match service.creditwatch().provider_profile(&id) {
        Ok(profile) => {
            let seed = service
                .creditwatch()
                .etag_seed(&format!("provider:{}", profile.opinion.provider_id));
            etag_json_response(&headers, &profile, &seed)
        }
        Err(e) => map_error(e),
    }
}

async fn creditwatch_cases_handler(
    State(service): State<StudioService>,
    Query(q): Query<ProviderFilterQuery>,
) -> Response {
    let cases = service.creditwatch().list_cases(q.provider.as_deref());
    let triggers = service.creditwatch().surveillance_triggers();
    json_with_schema(
        StatusCode::OK,
        &json!({
            "schema": CREDITWATCH_SCHEMA_V1,
            "cases": cases,
            "triggers": triggers,
        }),
        false,
    )
}

async fn actions_handler(
    State(service): State<StudioService>,
    Query(q): Query<ProviderFilterQuery>,
) -> Response {
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    let actions = service
        .creditwatch()
        .list_actions(q.provider.as_deref(), limit);
    json_with_schema(
        StatusCode::OK,
        &json!({
            "schema": CREDITWATCH_SCHEMA_V1,
            "actions": actions,
        }),
        false,
    )
}

async fn publications_handler(
    State(service): State<StudioService>,
    Query(q): Query<ProviderFilterQuery>,
) -> Response {
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    let publications = service
        .creditwatch()
        .list_publications(q.provider.as_deref(), limit);
    json_with_schema(
        StatusCode::OK,
        &json!({
            "schema": CREDITWATCH_SCHEMA_V1,
            "publications": publications,
        }),
        false,
    )
}

async fn publication_detail_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    match service.creditwatch().get_publication(&id) {
        Ok(doc) => {
            let seed = format!(
                "{CREDITWATCH_SCHEMA_V1}:pub:{}:{}",
                doc.publication_id, doc.document_sha256
            );
            etag_json_response(&headers, &doc, &seed)
        }
        Err(e) => map_error(e),
    }
}

async fn comparative_handler(State(service): State<StudioService>, headers: HeaderMap) -> Response {
    let report = service.creditwatch().comparative_report();
    let seed = service.creditwatch().etag_seed("comparative");
    etag_json_response(&headers, &report, &seed)
}

async fn publish_comparative_handler(
    _admin: CreditWatchAdmin,
    State(service): State<StudioService>,
    Json(body): Json<PublishComparativeRequest>,
) -> Response {
    match service
        .creditwatch()
        .publish_comparative_analysis(body.author.as_deref())
    {
        Ok(publication) => json_with_schema(
            StatusCode::CREATED,
            &json!({
                "schema": CREDITWATCH_SCHEMA_V1,
                "publication": publication,
            }),
            false,
        ),
        Err(e) => map_error(e),
    }
}

async fn surveillance_handler(
    State(service): State<StudioService>,
    headers: HeaderMap,
) -> Response {
    let triggers = service.creditwatch().surveillance_triggers();
    let cases = service.creditwatch().list_cases(None);
    let seed = service.creditwatch().etag_seed("surveillance");
    etag_json_response(
        &headers,
        &json!({
            "schema": CREDITWATCH_SCHEMA_V1,
            "triggers": triggers,
            "cases": cases,
        }),
        &seed,
    )
}

/// Embeddable institutional SVG Credit Rating Shield (`GET /api/creditwatch/v1/badge/:provider.svg`).
async fn provider_badge_svg_handler(
    State(service): State<StudioService>,
    Path(raw_provider): Path<String>,
) -> Response {
    let clean_id = raw_provider
        .trim()
        .strip_suffix(".svg")
        .unwrap_or(raw_provider.trim());
    let profile = match service.creditwatch().provider_profile(clean_id) {
        Ok(p) => p,
        Err(e) => return map_error(e),
    };
    let op = profile.opinion;
    let rating_str = op.current_rating.as_str();
    let suffix = if op.creditwatch != CreditWatchDirection::None {
        match op.creditwatch {
            CreditWatchDirection::Negative => "CW NEG",
            CreditWatchDirection::Positive => "CW POS",
            CreditWatchDirection::Developing => "CW DEV",
            CreditWatchDirection::None => "",
        }
    } else {
        match op.outlook {
            crate::domain::RatingOutlook::Positive => "POS",
            crate::domain::RatingOutlook::Stable => "STABLE",
            crate::domain::RatingOutlook::Negative => "NEG",
            crate::domain::RatingOutlook::NotMeaningful => "NR",
        }
    };
    let accent = match op.current_rating {
        CreditRating::AAA => "#30d158",
        CreditRating::AA | CreditRating::A => "#3a5ee0",
        CreditRating::BBB => "#6f86d6",
        CreditRating::BB | CreditRating::B => "#ffb340",
        CreditRating::CCC | CreditRating::CC | CreditRating::C => "#ff5c7c",
        CreditRating::D => "#dc2626",
        CreditRating::NR => "#64748b",
    };

    let left_text = xml_escape(&format!("MEOW/ACC CreditWatch · {}", op.display_name));
    let right_text = xml_escape(&format!("{rating_str} · {suffix}"));
    let left_w = ((left_text.len() as u32) * 7 + 22).max(168);
    let right_w = ((right_text.len() as u32) * 8 + 20).max(86);
    let total_w = left_w + right_w;
    let left_cx = left_w / 2;
    let right_cx = left_w + right_w / 2;

    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{total_w}" height="24" role="img" aria-label="{left_text}: {right_text}">
  <title>{left_text}: {right_text}</title>
  <rect width="{total_w}" height="24" rx="5" fill="#070a12"/>
  <rect x="{left_w}" width="{right_w}" height="24" rx="5" fill="{accent}"/>
  <rect x="{left_w}" width="6" height="24" fill="{accent}"/>
  <g font-family="'Red Hat Mono', ui-monospace, Menlo, monospace" font-size="11" font-weight="700" text-anchor="middle">
    <text x="{left_cx}" y="16" fill="#eef3ff">{left_text}</text>
    <text x="{right_cx}" y="16" fill="#070a12">{right_text}</text>
  </g>
</svg>"##
    );

    let mut resp = (StatusCode::OK, svg).into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("image/svg+xml; charset=utf-8"),
    );
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=30, stale-while-revalidate=120"),
    );
    resp.headers_mut().insert(
        SCHEMA_HEADER,
        HeaderValue::from_static(CREDITWATCH_SCHEMA_V1),
    );
    resp
}

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

async fn committee_action_handler(
    _admin: CreditWatchAdmin,
    State(service): State<StudioService>,
    Json(body): Json<CommitteeActionRequest>,
) -> Response {
    match service.creditwatch().convene_committee_action(body) {
        Ok((action, publication, state)) => json_with_schema(
            StatusCode::CREATED,
            &json!({
                "schema": CREDITWATCH_SCHEMA_V1,
                "action": action,
                "publication": publication,
                "provider_state": state,
            }),
            false,
        ),
        Err(e) => map_error(e),
    }
}

async fn release_override_handler(
    _admin: CreditWatchAdmin,
    State(service): State<StudioService>,
    Json(body): Json<ReleaseOverrideRequest>,
) -> Response {
    match service.creditwatch().release_committee_override(body) {
        Ok((action, publication, state)) => json_with_schema(
            StatusCode::OK,
            &json!({
                "schema": CREDITWATCH_SCHEMA_V1,
                "action": action,
                "publication": publication,
                "provider_state": state,
            }),
            false,
        ),
        Err(e) => map_error(e),
    }
}

async fn place_creditwatch_handler(
    _admin: CreditWatchAdmin,
    State(service): State<StudioService>,
    Json(body): Json<PlaceCreditWatchRequest>,
) -> Response {
    match service.creditwatch().place_on_creditwatch(body) {
        Ok((case, bulletin, state)) => json_with_schema(
            StatusCode::CREATED,
            &json!({
                "schema": CREDITWATCH_SCHEMA_V1,
                "case": case,
                "bulletin": bulletin,
                "provider_state": state,
            }),
            false,
        ),
        Err(e) => map_error(e),
    }
}

async fn resolve_creditwatch_handler(
    _admin: CreditWatchAdmin,
    State(service): State<StudioService>,
    Path(case_id): Path<String>,
    Json(body): Json<ResolveCreditWatchRequest>,
) -> Response {
    match service.creditwatch().resolve_creditwatch(&case_id, body) {
        Ok((case, bulletin, linked_action)) => json_with_schema(
            StatusCode::OK,
            &json!({
                "schema": CREDITWATCH_SCHEMA_V1,
                "case": case,
                "bulletin": bulletin,
                "linked_action": linked_action,
            }),
            false,
        ),
        Err(e) => map_error(e),
    }
}

async fn submit_external_evidence_handler(
    _admin: CreditWatchAdmin,
    State(service): State<StudioService>,
    Json(body): Json<SubmitExternalEvidenceRequest>,
) -> Response {
    match service.creditwatch().submit_external_evidence(body) {
        Ok(evidence) => json_with_schema(
            StatusCode::CREATED,
            &json!({
                "schema": CREDITWATCH_SCHEMA_V1,
                "evidence": evidence,
            }),
            false,
        ),
        Err(e) => map_error(e),
    }
}

async fn resolve_external_evidence_handler(
    _admin: CreditWatchAdmin,
    State(service): State<StudioService>,
    Path(id): Path<String>,
    Json(body): Json<ResolveExternalEvidenceRequest>,
) -> Response {
    match service.creditwatch().resolve_external_evidence(&id, body) {
        Ok(evidence) => json_with_schema(
            StatusCode::OK,
            &json!({
                "schema": CREDITWATCH_SCHEMA_V1,
                "evidence": evidence,
            }),
            false,
        ),
        Err(e) => map_error(e),
    }
}

async fn run_periodic_review_handler(
    _admin: CreditWatchAdmin,
    State(service): State<StudioService>,
    Json(body): Json<RunPeriodicReviewRequest>,
) -> Response {
    match service.creditwatch().run_periodic_review(body) {
        Ok((publication, actions_recorded)) => json_with_schema(
            StatusCode::CREATED,
            &json!({
                "schema": CREDITWATCH_SCHEMA_V1,
                "publication": publication,
                "actions_recorded": actions_recorded,
            }),
            false,
        ),
        Err(e) => map_error(e),
    }
}
