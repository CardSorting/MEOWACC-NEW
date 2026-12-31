// [LAYER: CORE]
//! Shared formatting, canonical session ID derivation, and error-code enrichment helpers
//! for personal session insights (`meowacc.account.insights/v1`).

use chrono::{TimeZone, Utc};

use crate::domain::{
    explain_error_code, CrashStage, EnrichedErrorCodeDiagnostic, ErrorCodeSource, TelemetryEvent,
    UserErrorCodeRecord,
};
use crate::plumbing::sha256_hex;

pub(super) fn day_utc_from_ms(ts_ms: u64) -> String {
    let secs = (ts_ms / 1000) as i64;
    Utc.timestamp_opt(secs, 0)
        .single()
        .unwrap_or_else(Utc::now)
        .format("%Y-%m-%d")
        .to_string()
}

pub(super) fn canonical_session_id_for_event(ev: &TelemetryEvent) -> String {
    let trimmed = ev.session_hash.trim();
    if !trimmed.is_empty() {
        trimmed.chars().take(64).collect()
    } else {
        let day = day_utc_from_ms(ev.timestamp_ms);
        let harness = if ev.harness.trim().is_empty() {
            "meowacc"
        } else {
            ev.harness.trim()
        };
        format!(
            "sess-{}",
            &sha256_hex(format!("{harness}:{}:{day}", ev.client_install_hash).as_bytes())[..16]
        )
    }
}

pub(super) fn format_duration_plain(ms: u64) -> String {
    let total_secs = ms / 1000;
    if total_secs < 60 {
        return format!("{total_secs}s");
    }
    let mins = total_secs / 60;
    let rem_secs = total_secs % 60;
    if mins < 60 {
        return if rem_secs > 0 {
            format!("{mins}m {rem_secs}s")
        } else {
            format!("{mins}m")
        };
    }
    let hrs = mins / 60;
    let rem_mins = mins % 60;
    if rem_mins > 0 {
        format!("{hrs}h {rem_mins}m")
    } else {
        format!("{hrs}h")
    }
}

pub(super) fn format_tokens_plain(tokens: u64) -> String {
    if tokens >= 1_000_000_000 {
        format!("{:.2}B", tokens as f64 / 1_000_000_000.0)
    } else if tokens >= 1_000_000 {
        format!("{:.2}M", tokens as f64 / 1_000_000.0)
    } else if tokens >= 1_000 {
        format!("{:.1}K", tokens as f64 / 1_000.0)
    } else {
        tokens.to_string()
    }
}

pub(super) fn enrich_error_code_record(r: UserErrorCodeRecord) -> EnrichedErrorCodeDiagnostic {
    let k = explain_error_code(&r.code);
    let source = if r.source == ErrorCodeSource::Unknown {
        k.default_source
    } else {
        r.source
    };
    let stage = if r.stage == CrashStage::Unknown {
        k.default_stage
    } else {
        r.stage
    };
    EnrichedErrorCodeDiagnostic {
        code: r.code,
        plain_title: k.plain_title.to_string(),
        what_happened: k.what_happened.to_string(),
        how_to_fix: k.how_to_fix.to_string(),
        source,
        source_label: source.plain_label().to_string(),
        severity: r.severity,
        stage,
        stage_label: stage.plain_label().to_string(),
        http_status: r.http_status,
        exit_code: r.exit_code,
        retryable: r.retryable,
        occurrences: r.occurrences,
        affected_sessions: r.affected_sessions,
        crashed_sessions: r.crashed_sessions,
        first_seen_ms: r.first_seen_ms,
        last_seen_ms: r.last_seen_ms,
        last_session_id: r.last_session_id,
        last_provider: r.last_provider,
        last_model: r.last_model,
        last_harness: r.last_harness,
        resolution_status: r.resolution_status,
        resolution_note: r.resolution_note,
        resolved_at_ms: r.resolved_at_ms,
    }
}
