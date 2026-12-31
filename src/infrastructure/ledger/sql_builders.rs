// [LAYER: INFRASTRUCTURE]
//! Parameterized Cloudflare D1 SQL statement builders and JSON/enum row-deserialization
//! helpers for telemetry shards, CreditWatch ratings, and personal session insights.

use serde::Serialize;

use crate::domain::{
    CreditPublication, CreditWatchCase, CuratedPublicationRecord, D1GlxbShardCatalogRecord,
    ErrorResolutionStatus, ExternalEvidenceRecord, ProviderRatingState, RatingActionRecord,
    SessionCrashEventRecord, TelemetryShardDescriptor, UserDailyActivityRecord,
    UserErrorCodeRecord, UserTelemetrySessionRecord,
};

pub(crate) fn parse_sql_enum<T: serde::de::DeserializeOwned>(
    row: &serde_json::Value,
    col: &str,
) -> Option<T> {
    let s = row.get(col).and_then(|v| v.as_str())?;
    serde_json::from_value(serde_json::Value::String(s.to_string())).ok()
}

pub(crate) fn parse_sql_json<T: serde::de::DeserializeOwned>(
    row: &serde_json::Value,
    col: &str,
) -> Option<T> {
    let s = row.get(col).and_then(|v| v.as_str())?;
    serde_json::from_str(s).ok()
}

pub(crate) fn enum_sql_str<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|j| j.as_str().map(str::to_string))
        .unwrap_or_default()
}

pub(crate) fn sql_save_telemetry_shard(
    desc: &TelemetryShardDescriptor,
) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT INTO telemetry_shards (
            r2_key, bucket, shard_id, seq, format_version, encoding, key_interned,
            record_count, byte_size, raw_byte_size, min_timestamp_ms, max_timestamp_ms,
            crc32, sha256, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
        ON CONFLICT(r2_key) DO UPDATE SET
            record_count = excluded.record_count,
            byte_size = excluded.byte_size,
            raw_byte_size = excluded.raw_byte_size,
            min_timestamp_ms = excluded.min_timestamp_ms,
            max_timestamp_ms = excluded.max_timestamp_ms,
            crc32 = excluded.crc32,
            sha256 = excluded.sha256"
            .to_string(),
        vec![
            serde_json::json!(desc.r2_key),
            serde_json::json!(desc.bucket),
            serde_json::json!(desc.shard_id),
            serde_json::json!(desc.seq),
            serde_json::json!(desc.format_version),
            serde_json::json!(desc.encoding),
            serde_json::json!(if desc.key_interned { 1 } else { 0 }),
            serde_json::json!(desc.record_count),
            serde_json::json!(desc.byte_size),
            serde_json::json!(desc.raw_byte_size),
            serde_json::json!(desc.min_timestamp_ms),
            serde_json::json!(desc.max_timestamp_ms),
            serde_json::json!(desc.crc32),
            serde_json::json!(desc.sha256),
            serde_json::json!(desc.created_at.to_rfc3339()),
        ],
    )
}

pub(crate) fn sql_save_curated_publication(
    rec: &CuratedPublicationRecord,
    state_version: u64,
) -> Vec<(String, Vec<serde_json::Value>)> {
    let insert_pub = (
        "INSERT INTO ranking_publication_snapshots (
            revision, published_at_ms, next_refresh_at_ms, cadence_seconds, trigger_source,
            observed_turns, observed_models, sealed_shards, newly_sealed_shards,
            shards_compacted, snapshot_sha256
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
        ON CONFLICT(revision) DO UPDATE SET
            published_at_ms = excluded.published_at_ms,
            next_refresh_at_ms = excluded.next_refresh_at_ms,
            observed_turns = excluded.observed_turns,
            observed_models = excluded.observed_models,
            sealed_shards = excluded.sealed_shards,
            snapshot_sha256 = excluded.snapshot_sha256"
            .to_string(),
        vec![
            serde_json::json!(rec.revision),
            serde_json::json!(rec.published_at_ms),
            serde_json::json!(rec.next_refresh_at_ms),
            serde_json::json!(rec.cadence_seconds),
            serde_json::json!(rec.trigger_source),
            serde_json::json!(rec.observed_turns),
            serde_json::json!(rec.observed_models),
            serde_json::json!(rec.sealed_shards),
            serde_json::json!(rec.newly_sealed_shards),
            serde_json::json!(rec.shards_compacted),
            serde_json::json!(rec.snapshot_sha256),
        ],
    );
    // Monotonic optimistic state_version guard (exact GALXAI-NEW-main 0008 pattern)
    let update_schedule = (
        "UPDATE ranking_schedule_state
         SET latest_revision = ?1,
             last_published_at_ms = ?2,
             next_refresh_at_ms = ?3,
             cadence_seconds = ?4,
             bundle_sha256 = ?5,
             state_version = ?6,
             updated_at = datetime('now')
         WHERE schedule_id = 'primary' AND state_version < ?6"
            .to_string(),
        vec![
            serde_json::json!(rec.revision),
            serde_json::json!(rec.published_at_ms),
            serde_json::json!(rec.next_refresh_at_ms),
            serde_json::json!(rec.cadence_seconds),
            serde_json::json!(rec.snapshot_sha256),
            serde_json::json!(state_version),
        ],
    );
    vec![insert_pub, update_schedule]
}

pub(crate) fn sql_save_glxb_shard_catalog(
    records: &[D1GlxbShardCatalogRecord],
    state_version: u64,
) -> Vec<(String, Vec<serde_json::Value>)> {
    let mut stmts = Vec::with_capacity(records.len() + 1);
    let mut total_compressed = 0usize;
    let mut total_raw = 0usize;
    for rec in records {
        total_compressed = total_compressed.saturating_add(rec.byte_size);
        total_raw = total_raw.saturating_add(rec.raw_byte_size);
        stmts.push((
            "INSERT INTO ranking_glxb_shards (
                revision, route, shard_id, schema_id, file_name, record_count,
                byte_size, raw_byte_size, compressed, compression_ratio, sha256,
                state_version, updated_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
            ON CONFLICT(revision, route, shard_id) DO UPDATE SET
                file_name = excluded.file_name,
                record_count = excluded.record_count,
                byte_size = excluded.byte_size,
                raw_byte_size = excluded.raw_byte_size,
                compressed = excluded.compressed,
                compression_ratio = excluded.compression_ratio,
                sha256 = excluded.sha256,
                state_version = excluded.state_version,
                updated_at_ms = excluded.updated_at_ms
            WHERE ranking_glxb_shards.state_version <= excluded.state_version"
                .to_string(),
            vec![
                serde_json::json!(rec.revision),
                serde_json::json!(rec.route),
                serde_json::json!(rec.shard_id),
                serde_json::json!(rec.schema_id),
                serde_json::json!(rec.file_name),
                serde_json::json!(rec.record_count),
                serde_json::json!(rec.byte_size),
                serde_json::json!(rec.raw_byte_size),
                serde_json::json!(if rec.compressed { 1 } else { 0 }),
                serde_json::json!(rec.compression_ratio),
                serde_json::json!(rec.sha256),
                serde_json::json!(state_version),
                serde_json::json!(rec.updated_at_ms),
            ],
        ));
    }
    if !records.is_empty() {
        stmts.push((
            "UPDATE ranking_schedule_state
             SET total_compressed_bytes = ?1,
                 total_raw_bytes = ?2,
                 state_version = ?3,
                 updated_at = datetime('now')
             WHERE schedule_id = 'primary' AND state_version < ?3"
                .to_string(),
            vec![
                serde_json::json!(total_compressed),
                serde_json::json!(total_raw),
                serde_json::json!(state_version),
            ],
        ));
    }
    stmts
}

pub(crate) fn sql_save_creditwatch_state(
    st: &ProviderRatingState,
    state_version: u64,
) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT INTO creditwatch_provider_ratings (
            provider_id, current_rating, status, outlook, creditwatch, active_creditwatch_case_id,
            authority, committee_override, methodology_version, last_action_id, last_action_type,
            last_decided_at_ms, last_reviewed_at_ms, next_review_due_ms,
            observation_window_start_ms, observation_window_end_ms,
            observed_turns_at_decision, evidence_sufficiency, analyst_notes, state_version
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
        ON CONFLICT(provider_id) DO UPDATE SET
            current_rating = excluded.current_rating,
            status = excluded.status,
            outlook = excluded.outlook,
            creditwatch = excluded.creditwatch,
            active_creditwatch_case_id = excluded.active_creditwatch_case_id,
            authority = excluded.authority,
            committee_override = excluded.committee_override,
            methodology_version = excluded.methodology_version,
            last_action_id = excluded.last_action_id,
            last_action_type = excluded.last_action_type,
            last_decided_at_ms = excluded.last_decided_at_ms,
            last_reviewed_at_ms = excluded.last_reviewed_at_ms,
            next_review_due_ms = excluded.next_review_due_ms,
            observation_window_start_ms = excluded.observation_window_start_ms,
            observation_window_end_ms = excluded.observation_window_end_ms,
            observed_turns_at_decision = excluded.observed_turns_at_decision,
            evidence_sufficiency = excluded.evidence_sufficiency,
            analyst_notes = excluded.analyst_notes,
            state_version = excluded.state_version"
            .to_string(),
        vec![
            serde_json::json!(st.provider_id),
            serde_json::json!(st.current_rating.as_str()),
            serde_json::json!(enum_sql_str(&st.status)),
            serde_json::json!(enum_sql_str(&st.outlook)),
            serde_json::json!(enum_sql_str(&st.creditwatch)),
            serde_json::json!(st.active_creditwatch_case_id),
            serde_json::json!(enum_sql_str(&st.authority)),
            serde_json::json!(i32::from(st.committee_override)),
            serde_json::json!(st.methodology_version),
            serde_json::json!(st.last_action_id),
            serde_json::json!(st.last_action_type.as_ref().map(enum_sql_str)),
            serde_json::json!(st.last_decided_at_ms),
            serde_json::json!(st.last_reviewed_at_ms),
            serde_json::json!(st.next_review_due_ms),
            serde_json::json!(st.observation_window_start_ms),
            serde_json::json!(st.observation_window_end_ms),
            serde_json::json!(st.observed_turns_at_decision),
            serde_json::json!(enum_sql_str(&st.evidence_sufficiency)),
            serde_json::json!(st.analyst_notes),
            serde_json::json!(state_version),
        ],
    )
}

pub(crate) fn sql_save_creditwatch_action(
    a: &RatingActionRecord,
) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO creditwatch_rating_actions (
            action_id, provider_id, provider_display_name, action_type, authority, committee_chair,
            methodology_version, previous_rating, new_rating, previous_outlook, new_outlook,
            creditwatch_direction, analytical_rationale, supporting_evidence_json,
            triggering_events_json, observation_window_start_ms, observation_window_end_ms,
            observed_turns, evidence_sufficiency, confidence_assessment, decided_at_ms,
            publication_id, record_sha256
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)"
            .to_string(),
        vec![
            serde_json::json!(a.action_id),
            serde_json::json!(a.provider_id),
            serde_json::json!(a.provider_display_name),
            serde_json::json!(enum_sql_str(&a.action_type)),
            serde_json::json!(enum_sql_str(&a.authority)),
            serde_json::json!(a.committee_chair),
            serde_json::json!(a.methodology_version),
            serde_json::json!(a.previous_rating.as_str()),
            serde_json::json!(a.new_rating.as_str()),
            serde_json::json!(enum_sql_str(&a.previous_outlook)),
            serde_json::json!(enum_sql_str(&a.new_outlook)),
            serde_json::json!(enum_sql_str(&a.creditwatch_direction)),
            serde_json::json!(a.analytical_rationale),
            serde_json::json!(serde_json::to_string(&a.supporting_evidence).unwrap_or_default()),
            serde_json::json!(serde_json::to_string(&a.triggering_events).unwrap_or_default()),
            serde_json::json!(a.observation_window_start_ms),
            serde_json::json!(a.observation_window_end_ms),
            serde_json::json!(a.observed_turns),
            serde_json::json!(enum_sql_str(&a.evidence_sufficiency)),
            serde_json::json!(a.confidence_assessment),
            serde_json::json!(a.decided_at_ms),
            serde_json::json!(a.publication_id),
            serde_json::json!(a.record_sha256),
        ],
    )
}

pub(crate) fn sql_save_creditwatch_case(c: &CreditWatchCase) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO creditwatch_surveillance_cases (
            case_id, provider_id, provider_display_name, rating_at_placement, direction, status,
            authority, placed_at_ms, resolved_at_ms, expected_resolution_window,
            trigger_events_json, analytical_basis, monitoring_criteria_json,
            placement_bulletin_id, resolution_bulletin_id, resolution_action_id, resolution_summary
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)"
            .to_string(),
        vec![
            serde_json::json!(c.case_id),
            serde_json::json!(c.provider_id),
            serde_json::json!(c.provider_display_name),
            serde_json::json!(c.rating_at_placement.as_str()),
            serde_json::json!(enum_sql_str(&c.direction)),
            serde_json::json!(enum_sql_str(&c.status)),
            serde_json::json!(enum_sql_str(&c.authority)),
            serde_json::json!(c.placed_at_ms),
            serde_json::json!(c.resolved_at_ms),
            serde_json::json!(c.expected_resolution_window),
            serde_json::json!(serde_json::to_string(&c.trigger_events).unwrap_or_default()),
            serde_json::json!(c.analytical_basis),
            serde_json::json!(serde_json::to_string(&c.monitoring_criteria).unwrap_or_default()),
            serde_json::json!(c.placement_bulletin_id),
            serde_json::json!(c.resolution_bulletin_id),
            serde_json::json!(c.resolution_action_id),
            serde_json::json!(c.resolution_summary),
        ],
    )
}

pub(crate) fn sql_save_creditwatch_publication(
    p: &CreditPublication,
) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO creditwatch_publications (
            publication_id, kind, provider_id, provider_display_name, title, subtitle, dateline,
            published_at_ms, methodology_version, authority, rating_at_publication,
            previous_rating, outlook_at_publication, creditwatch_at_publication,
            related_action_id, related_case_id, summary, paragraphs_json, key_metrics_json,
            disclosures_json, document_sha256
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)"
            .to_string(),
        vec![
            serde_json::json!(p.publication_id),
            serde_json::json!(enum_sql_str(&p.kind)),
            serde_json::json!(p.provider_id),
            serde_json::json!(p.provider_display_name),
            serde_json::json!(p.title),
            serde_json::json!(p.subtitle),
            serde_json::json!(p.dateline),
            serde_json::json!(p.published_at_ms),
            serde_json::json!(p.methodology_version),
            serde_json::json!(enum_sql_str(&p.authority)),
            serde_json::json!(p.rating_at_publication.map(|r| r.as_str())),
            serde_json::json!(p.previous_rating.map(|r| r.as_str())),
            serde_json::json!(p.outlook_at_publication.as_ref().map(enum_sql_str)),
            serde_json::json!(p.creditwatch_at_publication.as_ref().map(enum_sql_str)),
            serde_json::json!(p.related_action_id),
            serde_json::json!(p.related_case_id),
            serde_json::json!(p.summary),
            serde_json::json!(serde_json::to_string(&p.paragraphs).unwrap_or_default()),
            serde_json::json!(serde_json::to_string(&p.key_metrics).unwrap_or_default()),
            serde_json::json!(serde_json::to_string(&p.disclosures).unwrap_or_default()),
            serde_json::json!(p.document_sha256),
        ],
    )
}

pub(crate) fn sql_save_creditwatch_external_evidence(
    e: &ExternalEvidenceRecord,
) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO creditwatch_external_evidence (
            evidence_id, provider_id, pillar, category, severity, headline, detail,
            source_reference, submitted_by, observed_at_ms, recorded_at_ms, active,
            resolved_at_ms, resolution_note
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)"
            .to_string(),
        vec![
            serde_json::json!(e.evidence_id),
            serde_json::json!(e.provider_id),
            serde_json::json!(enum_sql_str(&e.pillar)),
            serde_json::json!(e.category),
            serde_json::json!(e.severity),
            serde_json::json!(e.headline),
            serde_json::json!(e.detail),
            serde_json::json!(e.source_reference),
            serde_json::json!(e.submitted_by),
            serde_json::json!(e.observed_at_ms),
            serde_json::json!(e.recorded_at_ms),
            serde_json::json!(i32::from(e.active)),
            serde_json::json!(e.resolved_at_ms),
            serde_json::json!(e.resolution_note),
        ],
    )
}

pub(crate) fn sql_resolve_creditwatch_external_evidence(
    evidence_id: &str,
    resolution_note: &str,
    resolved_at_ms: u64,
) -> (String, Vec<serde_json::Value>) {
    (
        "UPDATE creditwatch_external_evidence
         SET active = 0, resolved_at_ms = ?2, resolution_note = ?3
         WHERE evidence_id = ?1"
            .to_string(),
        vec![
            serde_json::json!(evidence_id),
            serde_json::json!(resolved_at_ms),
            serde_json::json!(resolution_note),
        ],
    )
}

pub(crate) fn sql_upsert_user_telemetry_session(
    s: &UserTelemetrySessionRecord,
) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO user_telemetry_sessions (
            account_id, org_id, session_id, harness, primary_provider, primary_model,
            os_family, arch, started_at_ms, last_event_at_ms, ended_at_ms,
            active_duration_ms, wall_duration_ms, llm_wait_ms, tool_exec_ms, approval_wait_ms,
            turn_count, completed_turns, failed_turns, verified_shipped_turns,
            prompt_tokens, cached_prompt_tokens, completion_tokens, reasoning_tokens,
            metered_prompt_tokens, metered_cached_prompt_tokens, metered_tokens, non_metered_tokens,
            estimated_usd, lines_added, lines_removed, files_changed,
            status, crashed, crash_stage, crash_component, crash_signal, crash_error_code,
            crash_at_ms, crash_fatal, recovered_via, error_codes_json,
            recorded_days_utc_json, crashed_days_utc_json
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28,?29,?30,?31,?32,?33,?34,?35,?36,?37,?38,?39,?40,?41,?42,?43,?44)"
            .to_string(),
        vec![
            serde_json::json!(s.account_id),
            serde_json::json!(s.org_id),
            serde_json::json!(s.session_id),
            serde_json::json!(s.harness),
            serde_json::json!(s.primary_provider),
            serde_json::json!(s.primary_model),
            serde_json::json!(s.os_family),
            serde_json::json!(s.arch),
            serde_json::json!(s.started_at_ms),
            serde_json::json!(s.last_event_at_ms),
            serde_json::json!(s.ended_at_ms),
            serde_json::json!(s.active_duration_ms),
            serde_json::json!(s.wall_duration_ms),
            serde_json::json!(s.llm_wait_ms),
            serde_json::json!(s.tool_exec_ms),
            serde_json::json!(s.approval_wait_ms),
            serde_json::json!(s.turn_count),
            serde_json::json!(s.completed_turns),
            serde_json::json!(s.failed_turns),
            serde_json::json!(s.verified_shipped_turns),
            serde_json::json!(s.prompt_tokens),
            serde_json::json!(s.cached_prompt_tokens),
            serde_json::json!(s.completion_tokens),
            serde_json::json!(s.reasoning_tokens),
            serde_json::json!(s.metered_prompt_tokens),
            serde_json::json!(s.metered_cached_prompt_tokens),
            serde_json::json!(s.metered_tokens),
            serde_json::json!(s.non_metered_tokens),
            serde_json::json!(s.estimated_usd),
            serde_json::json!(s.lines_added),
            serde_json::json!(s.lines_removed),
            serde_json::json!(s.files_changed),
            serde_json::json!(s.status.as_str()),
            serde_json::json!(i32::from(s.crashed)),
            serde_json::json!(s.crash_stage.map(|st| st.as_str())),
            serde_json::json!(s.crash_component),
            serde_json::json!(s.crash_signal),
            serde_json::json!(s.crash_error_code),
            serde_json::json!(s.crash_at_ms),
            serde_json::json!(i32::from(s.crash_fatal)),
            serde_json::json!(s.recovered_via),
            serde_json::json!(serde_json::to_string(&s.error_codes).unwrap_or_else(|_| "[]".to_string())),
            serde_json::json!(serde_json::to_string(&s.recorded_days_utc).unwrap_or_else(|_| "[]".to_string())),
            serde_json::json!(serde_json::to_string(&s.crashed_days_utc).unwrap_or_else(|_| "[]".to_string())),
        ],
    )
}

pub(crate) fn sql_upsert_user_daily_activity(
    d: &UserDailyActivityRecord,
) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO user_daily_activity (
            account_id, org_id, day_utc, sessions_count, crashed_sessions_count,
            turns_count, verified_ships_count, active_time_ms, total_tokens,
            prompt_tokens, cached_prompt_tokens, completion_tokens, reasoning_tokens,
            estimated_usd, error_events_count, lines_changed, top_model, top_harness,
            seen_session_ids_json, crashed_session_ids_json
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20)"
            .to_string(),
        vec![
            serde_json::json!(d.account_id),
            serde_json::json!(d.org_id),
            serde_json::json!(d.day_utc),
            serde_json::json!(d.sessions_count),
            serde_json::json!(d.crashed_sessions_count),
            serde_json::json!(d.turns_count),
            serde_json::json!(d.verified_ships_count),
            serde_json::json!(d.active_time_ms),
            serde_json::json!(d.total_tokens),
            serde_json::json!(d.prompt_tokens),
            serde_json::json!(d.cached_prompt_tokens),
            serde_json::json!(d.completion_tokens),
            serde_json::json!(d.reasoning_tokens),
            serde_json::json!(d.estimated_usd),
            serde_json::json!(d.error_events_count),
            serde_json::json!(d.lines_changed),
            serde_json::json!(d.top_model),
            serde_json::json!(d.top_harness),
            serde_json::json!(
                serde_json::to_string(&d.seen_session_ids).unwrap_or_else(|_| "[]".to_string())
            ),
            serde_json::json!(
                serde_json::to_string(&d.crashed_session_ids).unwrap_or_else(|_| "[]".to_string())
            ),
        ],
    )
}

pub(crate) fn sql_upsert_user_error_code(
    e: &UserErrorCodeRecord,
) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO user_error_code_diagnostics (
            account_id, org_id, code, source, severity, stage, http_status, exit_code,
            retryable, occurrences, affected_sessions, crashed_sessions,
            first_seen_ms, last_seen_ms, last_session_id, last_provider, last_model,
            last_harness, resolution_status, resolution_note, resolved_at_ms,
            affected_session_ids_json
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22)"
            .to_string(),
        vec![
            serde_json::json!(e.account_id),
            serde_json::json!(e.org_id),
            serde_json::json!(e.code),
            serde_json::json!(e.source.as_str()),
            serde_json::json!(e.severity.as_str()),
            serde_json::json!(e.stage.as_str()),
            serde_json::json!(e.http_status),
            serde_json::json!(e.exit_code),
            serde_json::json!(i32::from(e.retryable)),
            serde_json::json!(e.occurrences),
            serde_json::json!(e.affected_sessions),
            serde_json::json!(e.crashed_sessions),
            serde_json::json!(e.first_seen_ms),
            serde_json::json!(e.last_seen_ms),
            serde_json::json!(e.last_session_id),
            serde_json::json!(e.last_provider),
            serde_json::json!(e.last_model),
            serde_json::json!(e.last_harness),
            serde_json::json!(e.resolution_status.as_str()),
            serde_json::json!(e.resolution_note),
            serde_json::json!(e.resolved_at_ms),
            serde_json::json!(
                serde_json::to_string(&e.affected_session_ids).unwrap_or_else(|_| "[]".to_string())
            ),
        ],
    )
}

pub(crate) fn sql_update_user_error_code_status(
    account_id: &str,
    org_id: &str,
    code: &str,
    status: ErrorResolutionStatus,
    resolution_note: Option<&str>,
    resolved_at_ms: Option<u64>,
) -> (String, Vec<serde_json::Value>) {
    (
        "UPDATE user_error_code_diagnostics
         SET resolution_status = ?4, resolution_note = ?5, resolved_at_ms = ?6
         WHERE account_id = ?1 AND org_id = ?2 AND code = ?3"
            .to_string(),
        vec![
            serde_json::json!(account_id),
            serde_json::json!(org_id),
            serde_json::json!(code),
            serde_json::json!(status.as_str()),
            serde_json::json!(resolution_note),
            serde_json::json!(resolved_at_ms),
        ],
    )
}

pub(crate) fn sql_record_session_crash_event(
    c: &SessionCrashEventRecord,
) -> (String, Vec<serde_json::Value>) {
    (
        "INSERT OR REPLACE INTO session_crash_events (
            crash_event_id, account_id, org_id, session_id, occurred_at_ms,
            stage, component, signal, error_code, fatal, recovered_via,
            provider, model, harness
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)"
            .to_string(),
        vec![
            serde_json::json!(c.crash_event_id),
            serde_json::json!(c.account_id),
            serde_json::json!(c.org_id),
            serde_json::json!(c.session_id),
            serde_json::json!(c.occurred_at_ms),
            serde_json::json!(c.stage.as_str()),
            serde_json::json!(c.component),
            serde_json::json!(c.signal),
            serde_json::json!(c.error_code),
            serde_json::json!(i32::from(c.fatal)),
            serde_json::json!(c.recovered_via),
            serde_json::json!(c.provider),
            serde_json::json!(c.model),
            serde_json::json!(c.harness),
        ],
    )
}
