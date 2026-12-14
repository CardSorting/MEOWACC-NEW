// [LAYER: DOMAIN]
//! Zero-PII / Zero-Source-Code runtime privacy firewall for telemetry envelopes.
//!
//! Guarantees that prompts, assistant prose, source code, file paths, secrets, emails,
//! and untruthful billing numbers are rejected before entering buffers, streams, or shards.

use crate::domain::errors::StudioError;
use crate::domain::telemetry::harnesses::is_placeholder_harness;
use crate::domain::telemetry::session_insights::{
    SessionDiagnosticsTelemetry, MAX_ERROR_CODES_PER_EVENT, MAX_SESSION_REPORTED_DURATION_MS,
    MAX_SINGLE_EVENT_DURATION_MS,
};
use crate::domain::telemetry::types::{BillingKind, TelemetryEvent, TELEMETRY_SCHEMA_V2};

const MAX_SHORT_FIELD_LEN: usize = 96;
const MAX_TOOL_SUMMARIES_PER_EVENT: usize = 64;
/// Earliest plausible telemetry timestamp: 2020-01-01T00:00:00Z.
const MIN_PLAUSIBLE_TIMESTAMP_MS: u64 = 1_577_836_800_000;
/// Maximum allowed forward clock skew relative to server UTC now (15 minutes).
const MAX_FUTURE_CLOCK_SKEW_MS: u64 = 15 * 60 * 1000;

const FORBIDDEN_SECRET_PATTERNS: &[&str] = &[
    "sk-",
    "pk_live_",
    "rk_live_",
    "ghp_",
    "gho_",
    "github_pat_",
    "akia",
    "bearer ",
    "-----begin",
    "xoxb-",
    "aiza",
];

const FORBIDDEN_PATH_PATTERNS: &[&str] = &[
    "/users/",
    "/home/",
    "/var/",
    "/etc/",
    "/private/",
    "c:\\",
    "d:\\",
    "\\\\",
];

const FORBIDDEN_PLACEHOLDER_PROVIDERS: &[&str] = &[
    "synthetic-lab",
    "scripted",
    "test",
    "mock",
    "demo",
    "placeholder",
];

const FORBIDDEN_PLACEHOLDER_MODEL_PREFIXES: &[&str] = &[
    "token-mill",
    "prefix-drifter",
    "flight-test-",
    "dummy-",
    "fake-",
];

pub fn is_placeholder_provider_or_model(provider: &str, model: &str) -> bool {
    let p = provider.trim().to_ascii_lowercase();
    let m = model.trim().to_ascii_lowercase();
    if FORBIDDEN_PLACEHOLDER_PROVIDERS.contains(&p.as_str()) {
        return true;
    }
    if m.is_empty() || m == "test" || m == "m" || m == "mock" {
        return true;
    }
    FORBIDDEN_PLACEHOLDER_MODEL_PREFIXES
        .iter()
        .any(|prefix| m.starts_with(prefix))
}

fn validate_structural_token(field: &str, value: &str, required: bool) -> Result<(), StudioError> {
    let trimmed = value.trim();
    if required && trimmed.is_empty() {
        return Err(StudioError::BadRequest(format!(
            "telemetry field '{field}' is required"
        )));
    }
    if trimmed.is_empty() {
        return Ok(());
    }
    if trimmed.len() > MAX_SHORT_FIELD_LEN {
        return Err(StudioError::Forbidden(format!(
            "privacy_violation: field '{field}' exceeds {MAX_SHORT_FIELD_LEN} chars (no prose/code allowed)"
        )));
    }
    if trimmed.contains('\n') || trimmed.contains('\r') || trimmed.contains('\0') {
        return Err(StudioError::Forbidden(format!(
            "privacy_violation: field '{field}' contains multiline or control characters"
        )));
    }
    let lower = trimmed.to_ascii_lowercase();
    for pat in FORBIDDEN_SECRET_PATTERNS {
        if lower.contains(pat) {
            return Err(StudioError::Forbidden(format!(
                "privacy_violation: field '{field}' matches credential/secret pattern"
            )));
        }
    }
    for pat in FORBIDDEN_PATH_PATTERNS {
        if lower.contains(pat) {
            return Err(StudioError::Forbidden(format!(
                "privacy_violation: field '{field}' contains local filesystem path"
            )));
        }
    }
    // Reject email addresses (`local@domain.tld`)
    if let Some((local, domain)) = trimmed.split_once('@') {
        if !local.is_empty() && domain.contains('.') && !domain.contains(' ') {
            return Err(StudioError::Forbidden(format!(
                "privacy_violation: field '{field}' appears to contain an email address"
            )));
        }
    }
    Ok(())
}

/// Validates structural integrity, honest billing invariants, and strict zero-PII bounds.
pub fn validate_zero_pii_event(event: &TelemetryEvent) -> Result<(), StudioError> {
    if event.schema != TELEMETRY_SCHEMA_V2 {
        return Err(StudioError::BadRequest(format!(
            "unsupported telemetry schema '{}': expected '{TELEMETRY_SCHEMA_V2}'",
            event.schema
        )));
    }
    if event.privacy_class != "structural_only" {
        return Err(StudioError::Forbidden(
            "privacy_violation: privacyClass must be 'structural_only'".to_string(),
        ));
    }
    if event.timestamp_ms < MIN_PLAUSIBLE_TIMESTAMP_MS {
        return Err(StudioError::BadRequest(format!(
            "timestampMs {} is before minimum plausible Unix epoch ({MIN_PLAUSIBLE_TIMESTAMP_MS})",
            event.timestamp_ms
        )));
    }
    let now_ms = chrono::Utc::now().timestamp_millis().max(0) as u64;
    if event.timestamp_ms > now_ms.saturating_add(MAX_FUTURE_CLOCK_SKEW_MS) {
        return Err(StudioError::BadRequest(
            "timestampMs exceeds maximum allowed future clock skew (15 minutes)".to_string(),
        ));
    }
    if event.execution.duration_ms > MAX_SINGLE_EVENT_DURATION_MS {
        return Err(StudioError::BadRequest(format!(
            "execution.durationMs exceeds maximum plausible turn bound ({MAX_SINGLE_EVENT_DURATION_MS}ms)"
        )));
    }
    for (field, val) in [
        ("execution.llmWaitMs", Some(event.execution.llm_wait_ms)),
        ("execution.toolExecMs", Some(event.execution.tool_exec_ms)),
        ("execution.casMs", Some(event.execution.cas_ms)),
        (
            "execution.approvalWaitMs",
            Some(event.execution.approval_wait_ms),
        ),
        ("execution.ttftMs", event.execution.ttft_ms),
        ("execution.dispatchMs", event.execution.dispatch_ms),
        (
            "execution.orchestrationMs",
            event.execution.orchestration_ms,
        ),
        (
            "execution.localOverheadMs",
            event.execution.local_overhead_ms,
        ),
        (
            "execution.providerStreamMs",
            event.execution.provider_stream_ms,
        ),
        ("execution.networkRttMs", event.execution.network_rtt_ms),
        (
            "providerCredit.backoffWaitMs",
            Some(event.provider_credit.backoff_wait_ms),
        ),
    ] {
        if let Some(ms) = val {
            if ms > MAX_SINGLE_EVENT_DURATION_MS {
                return Err(StudioError::BadRequest(format!(
                    "{field} exceeds maximum plausible turn bound ({MAX_SINGLE_EVENT_DURATION_MS}ms)"
                )));
            }
        }
    }
    if event.execution.duration_ms > 0 {
        let dur = event.execution.duration_ms;
        if let Some(dispatch) = event.execution.dispatch_ms {
            if dispatch > dur {
                return Err(StudioError::BadRequest(
                    "execution.dispatchMs cannot exceed execution.durationMs".to_string(),
                ));
            }
            if let Some(orch) = event.execution.orchestration_ms {
                if dispatch > orch {
                    return Err(StudioError::BadRequest(
                        "execution.dispatchMs cannot exceed execution.orchestrationMs".to_string(),
                    ));
                }
            }
        }
        if let Some(orch) = event.execution.orchestration_ms {
            if orch > dur {
                return Err(StudioError::BadRequest(
                    "execution.orchestrationMs cannot exceed execution.durationMs".to_string(),
                ));
            }
        }
        if event.execution.approval_wait_ms > dur {
            return Err(StudioError::BadRequest(
                "execution.approvalWaitMs cannot exceed execution.durationMs".to_string(),
            ));
        }
        if let Some(ttft) = event.execution.ttft_ms {
            if ttft > dur {
                return Err(StudioError::BadRequest(
                    "execution.ttftMs cannot exceed execution.durationMs".to_string(),
                ));
            }
        }
    }

    validate_structural_token("eventId", &event.event_id, true)?;
    validate_structural_token("turnId", &event.turn_id, true)?;
    validate_structural_token("provider", &event.provider, true)?;
    validate_structural_token("model", &event.model, true)?;
    if is_placeholder_provider_or_model(&event.provider, &event.model) {
        return Err(StudioError::BadRequest(format!(
            "placeholder_provider_rejected: '{}/{}' is a synthetic or test fixture and cannot enter live rankings",
            event.provider, event.model
        )));
    }
    validate_structural_token("harness", &event.harness, false)?;
    if is_placeholder_harness(&event.harness) {
        return Err(StudioError::BadRequest(format!(
            "placeholder_harness_rejected: '{}' is a synthetic or test harness name",
            event.harness
        )));
    }
    validate_structural_token("harnessVersion", &event.harness_version, false)?;
    validate_structural_token("classificationSource", &event.classification_source, false)?;
    validate_structural_token(
        "providerInferenceSource",
        &event.provider_inference_source,
        false,
    )?;
    validate_structural_token("runtimeVersion", &event.runtime_version, false)?;
    validate_structural_token("appVersion", &event.app_version, false)?;
    validate_structural_token("arch", &event.arch, false)?;
    validate_structural_token("osFamily", &event.os_family, false)?;
    validate_structural_token("clientInstallHash", &event.client_install_hash, false)?;
    validate_structural_token("sessionHash", &event.session_hash, false)?;

    if event.dag.tool_summaries.len() > MAX_TOOL_SUMMARIES_PER_EVENT {
        return Err(StudioError::BadRequest(format!(
            "toolSummaries count exceeds cap {MAX_TOOL_SUMMARIES_PER_EVENT}"
        )));
    }
    for tool in &event.dag.tool_summaries {
        validate_structural_token("toolSummary.name", &tool.name, true)?;
        if !tool
            .name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'))
        {
            return Err(StudioError::Forbidden(format!(
                "privacy_violation: tool name '{}' must be canonical identifier only",
                tool.name
            )));
        }
    }

    // Codewhale Honest Billing invariant: only `metered` turns may carry USD cost, and it must be finite >= 0.
    if let Some(usd) = event.tokens.estimated_usd {
        if !usd.is_finite() || !(0.0..=10_000.0).contains(&usd) {
            return Err(StudioError::BadRequest(
                "estimatedUsd must be finite and within [0, 10000]".to_string(),
            ));
        }
        if event.tokens.billing_kind != BillingKind::Metered {
            return Err(StudioError::BadRequest(
                "honest_billing_violation: estimatedUsd must be omitted when billingKind is not 'metered'".to_string(),
            ));
        }
    }

    if event.tokens.cached_prompt_tokens > event.tokens.prompt_tokens
        && event.tokens.prompt_tokens > 0
    {
        return Err(StudioError::BadRequest(
            "cachedPromptTokens cannot exceed promptTokens".to_string(),
        ));
    }

    if let Some(status) = event.provider_credit.last_http_status {
        if !(100..=599).contains(&status) {
            return Err(StudioError::BadRequest(
                "providerCredit.lastHttpStatus must be a valid HTTP status code (100..=599)"
                    .to_string(),
            ));
        }
    }
    if let Some(ref cat) = event.provider_credit.last_error_category {
        validate_structural_token("providerCredit.lastErrorCategory", cat, false)?;
        if !cat
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        {
            return Err(StudioError::Forbidden(
                "privacy_violation: providerCredit.lastErrorCategory must be a canonical snake_case enum token"
                    .to_string(),
            ));
        }
    }
    if let Some(ref failed_primary) = event.provider_credit.failed_primary_provider {
        validate_structural_token(
            "providerCredit.failedPrimaryProvider",
            failed_primary,
            false,
        )?;
        if !failed_primary
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        {
            return Err(StudioError::Forbidden(
                "privacy_violation: providerCredit.failedPrimaryProvider must be a canonical provider slug"
                    .to_string(),
            ));
        }
    }

    validate_session_diagnostics(&event.diagnostics)?;

    Ok(())
}

/// Validates a canonical uppercase/alphanumeric error code token (zero prose, zero paths, zero secrets).
pub fn validate_canonical_error_code(field: &str, raw: &str) -> Result<String, StudioError> {
    let trimmed = raw.trim();
    validate_structural_token(field, trimmed, true)?;
    if trimmed.len() > 48 {
        return Err(StudioError::Forbidden(format!(
            "privacy_violation: {field} exceeds 48 chars"
        )));
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'))
    {
        return Err(StudioError::Forbidden(format!(
            "privacy_violation: {field} '{trimmed}' must be a canonical error code token"
        )));
    }
    Ok(trimmed.to_ascii_uppercase())
}

/// Validates Pillar 8 session duration, crash stage/component, and error-code arrays
/// against strict zero-PII and plausible numeric bounds.
pub fn validate_session_diagnostics(diag: &SessionDiagnosticsTelemetry) -> Result<(), StudioError> {
    if diag.session_active_ms > MAX_SESSION_REPORTED_DURATION_MS {
        return Err(StudioError::BadRequest(format!(
            "diagnostics.sessionActiveMs exceeds maximum bound ({MAX_SESSION_REPORTED_DURATION_MS}ms)"
        )));
    }
    if diag.session_idle_ms > MAX_SESSION_REPORTED_DURATION_MS {
        return Err(StudioError::BadRequest(format!(
            "diagnostics.sessionIdleMs exceeds maximum bound ({MAX_SESSION_REPORTED_DURATION_MS}ms)"
        )));
    }
    if let (Some(start), Some(end)) = (diag.session_started_at_ms, diag.session_ended_at_ms) {
        if end < start {
            return Err(StudioError::BadRequest(
                "diagnostics.sessionEndedAtMs cannot be earlier than sessionStartedAtMs"
                    .to_string(),
            ));
        }
    }

    if let Some(ref crash) = diag.crash {
        if let Some(ref comp) = crash.component {
            validate_structural_token("diagnostics.crash.component", comp, false)?;
            if comp.trim().len() > 64
                || !comp
                    .trim()
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'))
            {
                return Err(StudioError::Forbidden(
                    "privacy_violation: diagnostics.crash.component must be a canonical subsystem token"
                        .to_string(),
                ));
            }
        }
        if let Some(ref sig) = crash.signal {
            validate_structural_token("diagnostics.crash.signal", sig, false)?;
            if sig.trim().len() > 64
                || !sig
                    .trim()
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            {
                return Err(StudioError::Forbidden(
                    "privacy_violation: diagnostics.crash.signal must be a canonical signal token"
                        .to_string(),
                ));
            }
        }
        if let Some(ref ec) = crash.error_code {
            validate_canonical_error_code("diagnostics.crash.errorCode", ec)?;
        }
        if let Some(ref rec) = crash.recovered_via {
            validate_structural_token("diagnostics.crash.recoveredVia", rec, false)?;
            if rec.trim().len() > 48
                || !rec
                    .trim()
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            {
                return Err(StudioError::Forbidden(
                    "privacy_violation: diagnostics.crash.recoveredVia must be a canonical token"
                        .to_string(),
                ));
            }
        }
    }

    if diag.error_codes.len() > MAX_ERROR_CODES_PER_EVENT {
        return Err(StudioError::BadRequest(format!(
            "diagnostics.errorCodes exceeds maximum cap ({MAX_ERROR_CODES_PER_EVENT})"
        )));
    }
    for ec in &diag.error_codes {
        validate_canonical_error_code("diagnostics.errorCodes.code", &ec.code)?;
        if let Some(status) = ec.http_status {
            if !(100..=599).contains(&status) {
                return Err(StudioError::BadRequest(
                    "diagnostics.errorCodes.httpStatus must be 100..=599".to_string(),
                ));
            }
        }
        if ec.count == 0 || ec.count > 10_000 {
            return Err(StudioError::BadRequest(
                "diagnostics.errorCodes.count must be within 1..=10000".to_string(),
            ));
        }
    }

    Ok(())
}
