// [LAYER: INFRASTRUCTURE]
//! Pure Cloudflare D1 SQL row-parsing helpers for telemetry shards, curated publications,
//! CreditWatch surveillance entities, and personal session telemetry tables.

use crate::domain::{
    CrashStage, CreditPublication, CreditRating, CreditWatchCase, CreditWatchCaseStatus,
    CreditWatchDirection, CuratedPublicationRecord, D1GlxbShardCatalogRecord, DecisionAuthority,
    ErrorCodeSource, ErrorResolutionStatus, ErrorSeverity, EvidenceItem, EvidenceSufficiency,
    ExternalEvidenceRecord, PillarId, ProviderRatingState, PublicationKind, PublicationParagraph,
    RatingActionRecord, RatingActionType, RatingOutlook, RatingStatus, SessionCrashEventRecord,
    SessionLifecycleStatus, TelemetryShardDescriptor, UserDailyActivityRecord, UserErrorCodeRecord,
    UserTelemetrySessionRecord,
};
use crate::infrastructure::ledger::sql_builders::{parse_sql_enum, parse_sql_json};

pub(crate) fn parse_telemetry_shard_row(
    row: &serde_json::Value,
) -> Option<TelemetryShardDescriptor> {
    let (Some(r2_key), Some(bucket), Some(sha256)) = (
        row.get("r2_key").and_then(|v| v.as_str()),
        row.get("bucket").and_then(|v| v.as_str()),
        row.get("sha256").and_then(|v| v.as_str()),
    ) else {
        return None;
    };
    Some(TelemetryShardDescriptor {
        r2_key: r2_key.to_string(),
        bucket: bucket.to_string(),
        shard_id: row.get("shard_id").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
        seq: row.get("seq").and_then(|v| v.as_u64()).unwrap_or(0),
        format_version: row
            .get("format_version")
            .and_then(|v| v.as_u64())
            .unwrap_or(3) as u16,
        encoding: row.get("encoding").and_then(|v| v.as_u64()).unwrap_or(1) as u8,
        key_interned: row
            .get("key_interned")
            .and_then(|v| v.as_u64())
            .unwrap_or(1)
            != 0,
        record_count: row
            .get("record_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize,
        byte_size: row.get("byte_size").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
        raw_byte_size: row
            .get("raw_byte_size")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize,
        min_timestamp_ms: row
            .get("min_timestamp_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        max_timestamp_ms: row
            .get("max_timestamp_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        crc32: row.get("crc32").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        sha256: sha256.to_string(),
        created_at: row
            .get("created_at")
            .and_then(|v| v.as_str())
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&chrono::Utc))
            .unwrap_or_else(chrono::Utc::now),
    })
}

pub(crate) fn parse_curated_publication_row(
    row: &serde_json::Value,
) -> Option<CuratedPublicationRecord> {
    let (Some(rev), Some(sha)) = (
        row.get("revision").and_then(|v| v.as_u64()),
        row.get("snapshot_sha256").and_then(|v| v.as_str()),
    ) else {
        return None;
    };
    Some(CuratedPublicationRecord {
        revision: rev,
        published_at_ms: row
            .get("published_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        next_refresh_at_ms: row
            .get("next_refresh_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        cadence_seconds: row
            .get("cadence_seconds")
            .and_then(|v| v.as_u64())
            .unwrap_or(900),
        trigger_source: row
            .get("trigger_source")
            .and_then(|v| v.as_str())
            .unwrap_or("d1_hydrated")
            .to_string(),
        observed_turns: row
            .get("observed_turns")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        observed_models: row
            .get("observed_models")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize,
        sealed_shards: row
            .get("sealed_shards")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize,
        newly_sealed_shards: row
            .get("newly_sealed_shards")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize,
        shards_compacted: row
            .get("shards_compacted")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize,
        snapshot_sha256: sha.to_string(),
    })
}

pub(crate) fn parse_glxb_shard_catalog_row(
    row: &serde_json::Value,
) -> Option<D1GlxbShardCatalogRecord> {
    let (Some(rev), Some(route), Some(file_name), Some(sha256)) = (
        row.get("revision").and_then(|v| v.as_u64()),
        row.get("route").and_then(|v| v.as_str()),
        row.get("file_name").and_then(|v| v.as_str()),
        row.get("sha256").and_then(|v| v.as_str()),
    ) else {
        return None;
    };
    Some(D1GlxbShardCatalogRecord {
        revision: rev,
        route: route.to_string(),
        shard_id: row.get("shard_id").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
        schema_id: row
            .get("schema_id")
            .and_then(|v| v.as_str())
            .unwrap_or("meowacc.rankings.sharded_jsonb/v1")
            .to_string(),
        file_name: file_name.to_string(),
        record_count: row
            .get("record_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize,
        byte_size: row.get("byte_size").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
        raw_byte_size: row
            .get("raw_byte_size")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize,
        compressed: row.get("compressed").and_then(|v| v.as_u64()).unwrap_or(1) != 0,
        compression_ratio: row
            .get("compression_ratio")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0),
        sha256: sha256.to_string(),
        state_version: row
            .get("state_version")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        updated_at_ms: row
            .get("updated_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
    })
}

pub(crate) fn parse_creditwatch_state_row(row: &serde_json::Value) -> Option<ProviderRatingState> {
    let (Some(provider_id), Some(rating_str)) = (
        row.get("provider_id").and_then(|v| v.as_str()),
        row.get("current_rating").and_then(|v| v.as_str()),
    ) else {
        return None;
    };
    let current_rating = CreditRating::parse_code(rating_str)?;
    Some(ProviderRatingState {
        provider_id: provider_id.to_string(),
        current_rating,
        status: parse_sql_enum(row, "status").unwrap_or(RatingStatus::NotRated),
        outlook: parse_sql_enum(row, "outlook").unwrap_or(RatingOutlook::NotMeaningful),
        creditwatch: parse_sql_enum(row, "creditwatch").unwrap_or(CreditWatchDirection::None),
        active_creditwatch_case_id: row
            .get("active_creditwatch_case_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        authority: parse_sql_enum(row, "authority")
            .unwrap_or(DecisionAuthority::AlgorithmicSurveillance),
        committee_override: row
            .get("committee_override")
            .and_then(|v| v.as_u64())
            .unwrap_or(0)
            != 0,
        methodology_version: row
            .get("methodology_version")
            .and_then(|v| v.as_str())
            .unwrap_or("CW-METH-2026.1")
            .to_string(),
        last_action_id: row
            .get("last_action_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        last_action_type: parse_sql_enum(row, "last_action_type"),
        last_decided_at_ms: row
            .get("last_decided_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        last_reviewed_at_ms: row
            .get("last_reviewed_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        next_review_due_ms: row
            .get("next_review_due_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        observation_window_start_ms: row
            .get("observation_window_start_ms")
            .and_then(|v| v.as_u64()),
        observation_window_end_ms: row
            .get("observation_window_end_ms")
            .and_then(|v| v.as_u64()),
        observed_turns_at_decision: row
            .get("observed_turns_at_decision")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        evidence_sufficiency: parse_sql_enum(row, "evidence_sufficiency")
            .unwrap_or(EvidenceSufficiency::Insufficient),
        analyst_notes: row
            .get("analyst_notes")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
    })
}

pub(crate) fn parse_creditwatch_action_row(row: &serde_json::Value) -> Option<RatingActionRecord> {
    let (
        Some(action_id),
        Some(provider_id),
        Some(provider_display_name),
        Some(action_type),
        Some(previous_rating),
        Some(new_rating),
    ) = (
        row.get("action_id").and_then(|v| v.as_str()),
        row.get("provider_id").and_then(|v| v.as_str()),
        row.get("provider_display_name").and_then(|v| v.as_str()),
        parse_sql_enum::<RatingActionType>(row, "action_type"),
        row.get("previous_rating")
            .and_then(|v| v.as_str())
            .and_then(CreditRating::parse_code),
        row.get("new_rating")
            .and_then(|v| v.as_str())
            .and_then(CreditRating::parse_code),
    )
    else {
        return None;
    };
    Some(RatingActionRecord {
        action_id: action_id.to_string(),
        provider_id: provider_id.to_string(),
        provider_display_name: provider_display_name.to_string(),
        action_type,
        authority: parse_sql_enum(row, "authority")
            .unwrap_or(DecisionAuthority::AlgorithmicSurveillance),
        committee_chair: row
            .get("committee_chair")
            .and_then(|v| v.as_str())
            .unwrap_or("MEOW/ACC Surveillance Engine")
            .to_string(),
        methodology_version: row
            .get("methodology_version")
            .and_then(|v| v.as_str())
            .unwrap_or("CW-METH-2026.1")
            .to_string(),
        previous_rating,
        new_rating,
        previous_outlook: parse_sql_enum(row, "previous_outlook")
            .unwrap_or(RatingOutlook::NotMeaningful),
        new_outlook: parse_sql_enum(row, "new_outlook").unwrap_or(RatingOutlook::NotMeaningful),
        creditwatch_direction: parse_sql_enum(row, "creditwatch_direction")
            .unwrap_or(CreditWatchDirection::None),
        analytical_rationale: row
            .get("analytical_rationale")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        supporting_evidence: parse_sql_json::<Vec<EvidenceItem>>(row, "supporting_evidence_json")
            .unwrap_or_default(),
        triggering_events: parse_sql_json::<Vec<String>>(row, "triggering_events_json")
            .unwrap_or_default(),
        observation_window_start_ms: row
            .get("observation_window_start_ms")
            .and_then(|v| v.as_u64()),
        observation_window_end_ms: row
            .get("observation_window_end_ms")
            .and_then(|v| v.as_u64()),
        observed_turns: row
            .get("observed_turns")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        evidence_sufficiency: parse_sql_enum(row, "evidence_sufficiency")
            .unwrap_or(EvidenceSufficiency::Insufficient),
        confidence_assessment: row
            .get("confidence_assessment")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        decided_at_ms: row
            .get("decided_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        publication_id: row
            .get("publication_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        record_sha256: row
            .get("record_sha256")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

pub(crate) fn parse_creditwatch_case_row(row: &serde_json::Value) -> Option<CreditWatchCase> {
    let (
        Some(case_id),
        Some(provider_id),
        Some(provider_display_name),
        Some(rating_at_placement),
        Some(direction),
    ) = (
        row.get("case_id").and_then(|v| v.as_str()),
        row.get("provider_id").and_then(|v| v.as_str()),
        row.get("provider_display_name").and_then(|v| v.as_str()),
        row.get("rating_at_placement")
            .and_then(|v| v.as_str())
            .and_then(CreditRating::parse_code),
        parse_sql_enum::<CreditWatchDirection>(row, "direction"),
    )
    else {
        return None;
    };
    Some(CreditWatchCase {
        case_id: case_id.to_string(),
        provider_id: provider_id.to_string(),
        provider_display_name: provider_display_name.to_string(),
        rating_at_placement,
        direction,
        status: parse_sql_enum(row, "status").unwrap_or(CreditWatchCaseStatus::Active),
        authority: parse_sql_enum(row, "authority").unwrap_or(DecisionAuthority::RatingCommittee),
        placed_at_ms: row
            .get("placed_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        resolved_at_ms: row.get("resolved_at_ms").and_then(|v| v.as_u64()),
        expected_resolution_window: row
            .get("expected_resolution_window")
            .and_then(|v| v.as_str())
            .unwrap_or("30 days")
            .to_string(),
        trigger_events: parse_sql_json::<Vec<String>>(row, "trigger_events_json")
            .unwrap_or_default(),
        analytical_basis: row
            .get("analytical_basis")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        monitoring_criteria: parse_sql_json::<Vec<String>>(row, "monitoring_criteria_json")
            .unwrap_or_default(),
        placement_bulletin_id: row
            .get("placement_bulletin_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        resolution_bulletin_id: row
            .get("resolution_bulletin_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        resolution_action_id: row
            .get("resolution_action_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        resolution_summary: row
            .get("resolution_summary")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
    })
}

pub(crate) fn parse_creditwatch_publication_row(
    row: &serde_json::Value,
) -> Option<CreditPublication> {
    let (Some(publication_id), Some(kind), Some(title)) = (
        row.get("publication_id").and_then(|v| v.as_str()),
        parse_sql_enum::<PublicationKind>(row, "kind"),
        row.get("title").and_then(|v| v.as_str()),
    ) else {
        return None;
    };
    Some(CreditPublication {
        publication_id: publication_id.to_string(),
        kind,
        provider_id: row
            .get("provider_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        provider_display_name: row
            .get("provider_display_name")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        title: title.to_string(),
        subtitle: row
            .get("subtitle")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        dateline: row
            .get("dateline")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        published_at_ms: row
            .get("published_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        methodology_version: row
            .get("methodology_version")
            .and_then(|v| v.as_str())
            .unwrap_or("CW-METH-2026.1")
            .to_string(),
        authority: parse_sql_enum(row, "authority")
            .unwrap_or(DecisionAuthority::AlgorithmicSurveillance),
        rating_at_publication: row
            .get("rating_at_publication")
            .and_then(|v| v.as_str())
            .and_then(CreditRating::parse_code),
        previous_rating: row
            .get("previous_rating")
            .and_then(|v| v.as_str())
            .and_then(CreditRating::parse_code),
        outlook_at_publication: parse_sql_enum(row, "outlook_at_publication"),
        creditwatch_at_publication: parse_sql_enum(row, "creditwatch_at_publication"),
        related_action_id: row
            .get("related_action_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        related_case_id: row
            .get("related_case_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        summary: row
            .get("summary")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        paragraphs: parse_sql_json::<Vec<PublicationParagraph>>(row, "paragraphs_json")
            .unwrap_or_default(),
        key_metrics: parse_sql_json::<Vec<EvidenceItem>>(row, "key_metrics_json")
            .unwrap_or_default(),
        disclosures: parse_sql_json::<Vec<String>>(row, "disclosures_json").unwrap_or_default(),
        document_sha256: row
            .get("document_sha256")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

pub(crate) fn parse_creditwatch_external_evidence_row(
    row: &serde_json::Value,
) -> Option<ExternalEvidenceRecord> {
    let (Some(evidence_id), Some(provider_id), Some(pillar), Some(headline)) = (
        row.get("evidence_id").and_then(|v| v.as_str()),
        row.get("provider_id").and_then(|v| v.as_str()),
        parse_sql_enum::<PillarId>(row, "pillar"),
        row.get("headline").and_then(|v| v.as_str()),
    ) else {
        return None;
    };
    Some(ExternalEvidenceRecord {
        evidence_id: evidence_id.to_string(),
        provider_id: provider_id.to_string(),
        pillar,
        category: row
            .get("category")
            .and_then(|v| v.as_str())
            .unwrap_or("general")
            .to_string(),
        severity: row
            .get("severity")
            .and_then(|v| v.as_str())
            .unwrap_or("medium")
            .to_string(),
        headline: headline.to_string(),
        detail: row
            .get("detail")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        source_reference: row
            .get("source_reference")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        submitted_by: row
            .get("submitted_by")
            .and_then(|v| v.as_str())
            .unwrap_or("analyst")
            .to_string(),
        observed_at_ms: row
            .get("observed_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        recorded_at_ms: row
            .get("recorded_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        active: row.get("active").and_then(|v| v.as_u64()).unwrap_or(1) != 0,
        resolved_at_ms: row.get("resolved_at_ms").and_then(|v| v.as_u64()),
        resolution_note: row
            .get("resolution_note")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
    })
}

pub(crate) fn parse_user_telemetry_session_row(
    row: &serde_json::Value,
) -> Option<UserTelemetrySessionRecord> {
    let (Some(account_id), Some(org_id), Some(session_id)) = (
        row.get("account_id").and_then(|v| v.as_str()),
        row.get("org_id").and_then(|v| v.as_str()),
        row.get("session_id").and_then(|v| v.as_str()),
    ) else {
        return None;
    };
    Some(UserTelemetrySessionRecord {
        account_id: account_id.to_string(),
        org_id: org_id.to_string(),
        session_id: session_id.to_string(),
        harness: row
            .get("harness")
            .and_then(|v| v.as_str())
            .unwrap_or("meowacc")
            .to_string(),
        primary_provider: row
            .get("primary_provider")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string(),
        primary_model: row
            .get("primary_model")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string(),
        os_family: row
            .get("os_family")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        arch: row
            .get("arch")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        started_at_ms: row
            .get("started_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        last_event_at_ms: row
            .get("last_event_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        ended_at_ms: row.get("ended_at_ms").and_then(|v| v.as_u64()),
        active_duration_ms: row
            .get("active_duration_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        wall_duration_ms: row
            .get("wall_duration_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        llm_wait_ms: row.get("llm_wait_ms").and_then(|v| v.as_u64()).unwrap_or(0),
        tool_exec_ms: row
            .get("tool_exec_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        approval_wait_ms: row
            .get("approval_wait_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        turn_count: row.get("turn_count").and_then(|v| v.as_u64()).unwrap_or(0),
        completed_turns: row
            .get("completed_turns")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        failed_turns: row
            .get("failed_turns")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        verified_shipped_turns: row
            .get("verified_shipped_turns")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        prompt_tokens: row
            .get("prompt_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        cached_prompt_tokens: row
            .get("cached_prompt_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        completion_tokens: row
            .get("completion_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        reasoning_tokens: row
            .get("reasoning_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        metered_prompt_tokens: row
            .get("metered_prompt_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        metered_cached_prompt_tokens: row
            .get("metered_cached_prompt_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        metered_tokens: row
            .get("metered_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        non_metered_tokens: row
            .get("non_metered_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        estimated_usd: row
            .get("estimated_usd")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        lines_added: row.get("lines_added").and_then(|v| v.as_u64()).unwrap_or(0),
        lines_removed: row
            .get("lines_removed")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        files_changed: row
            .get("files_changed")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        status: parse_sql_enum::<SessionLifecycleStatus>(row, "status")
            .unwrap_or(SessionLifecycleStatus::Active),
        crashed: row.get("crashed").and_then(|v| v.as_u64()).unwrap_or(0) != 0,
        crash_stage: parse_sql_enum::<CrashStage>(row, "crash_stage"),
        crash_component: row
            .get("crash_component")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        crash_signal: row
            .get("crash_signal")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        crash_error_code: row
            .get("crash_error_code")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        crash_at_ms: row.get("crash_at_ms").and_then(|v| v.as_u64()),
        crash_fatal: row.get("crash_fatal").and_then(|v| v.as_u64()).unwrap_or(0) != 0,
        recovered_via: row
            .get("recovered_via")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        error_codes: parse_sql_json::<Vec<String>>(row, "error_codes_json").unwrap_or_default(),
        recorded_days_utc: parse_sql_json::<Vec<String>>(row, "recorded_days_utc_json")
            .unwrap_or_default(),
        crashed_days_utc: parse_sql_json::<Vec<String>>(row, "crashed_days_utc_json")
            .unwrap_or_default(),
    })
}

pub(crate) fn parse_user_daily_activity_row(
    row: &serde_json::Value,
) -> Option<UserDailyActivityRecord> {
    let (Some(account_id), Some(org_id), Some(day_utc)) = (
        row.get("account_id").and_then(|v| v.as_str()),
        row.get("org_id").and_then(|v| v.as_str()),
        row.get("day_utc").and_then(|v| v.as_str()),
    ) else {
        return None;
    };
    Some(UserDailyActivityRecord {
        account_id: account_id.to_string(),
        org_id: org_id.to_string(),
        day_utc: day_utc.to_string(),
        sessions_count: row
            .get("sessions_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        crashed_sessions_count: row
            .get("crashed_sessions_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        turns_count: row.get("turns_count").and_then(|v| v.as_u64()).unwrap_or(0),
        verified_ships_count: row
            .get("verified_ships_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        active_time_ms: row
            .get("active_time_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        total_tokens: row
            .get("total_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        prompt_tokens: row
            .get("prompt_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        cached_prompt_tokens: row
            .get("cached_prompt_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        completion_tokens: row
            .get("completion_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        reasoning_tokens: row
            .get("reasoning_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        estimated_usd: row
            .get("estimated_usd")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        error_events_count: row
            .get("error_events_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        lines_changed: row
            .get("lines_changed")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        top_model: row
            .get("top_model")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        top_harness: row
            .get("top_harness")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        seen_session_ids: parse_sql_json::<Vec<String>>(row, "seen_session_ids_json")
            .unwrap_or_default(),
        crashed_session_ids: parse_sql_json::<Vec<String>>(row, "crashed_session_ids_json")
            .unwrap_or_default(),
    })
}

pub(crate) fn parse_user_error_code_row(row: &serde_json::Value) -> Option<UserErrorCodeRecord> {
    let (Some(account_id), Some(org_id), Some(code)) = (
        row.get("account_id").and_then(|v| v.as_str()),
        row.get("org_id").and_then(|v| v.as_str()),
        row.get("code").and_then(|v| v.as_str()),
    ) else {
        return None;
    };
    Some(UserErrorCodeRecord {
        account_id: account_id.to_string(),
        org_id: org_id.to_string(),
        code: code.to_string(),
        source: parse_sql_enum::<ErrorCodeSource>(row, "source")
            .unwrap_or(ErrorCodeSource::Unknown),
        severity: parse_sql_enum::<ErrorSeverity>(row, "severity").unwrap_or(ErrorSeverity::Medium),
        stage: parse_sql_enum::<CrashStage>(row, "stage").unwrap_or(CrashStage::Unknown),
        http_status: row
            .get("http_status")
            .and_then(|v| v.as_u64())
            .and_then(|n| u16::try_from(n).ok()),
        exit_code: row
            .get("exit_code")
            .and_then(|v| v.as_i64())
            .and_then(|n| i32::try_from(n).ok()),
        retryable: row.get("retryable").and_then(|v| v.as_u64()).unwrap_or(0) != 0,
        occurrences: row.get("occurrences").and_then(|v| v.as_u64()).unwrap_or(0),
        affected_sessions: row
            .get("affected_sessions")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        crashed_sessions: row
            .get("crashed_sessions")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        first_seen_ms: row
            .get("first_seen_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        last_seen_ms: row
            .get("last_seen_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        last_session_id: row
            .get("last_session_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        last_provider: row
            .get("last_provider")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        last_model: row
            .get("last_model")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        last_harness: row
            .get("last_harness")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        resolution_status: parse_sql_enum::<ErrorResolutionStatus>(row, "resolution_status")
            .unwrap_or(ErrorResolutionStatus::NeedsAttention),
        resolution_note: row
            .get("resolution_note")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        resolved_at_ms: row.get("resolved_at_ms").and_then(|v| v.as_u64()),
        affected_session_ids: parse_sql_json::<Vec<String>>(row, "affected_session_ids_json")
            .unwrap_or_default(),
    })
}

pub(crate) fn parse_session_crash_event_row(
    row: &serde_json::Value,
) -> Option<SessionCrashEventRecord> {
    let (Some(crash_event_id), Some(account_id), Some(org_id), Some(session_id)) = (
        row.get("crash_event_id").and_then(|v| v.as_str()),
        row.get("account_id").and_then(|v| v.as_str()),
        row.get("org_id").and_then(|v| v.as_str()),
        row.get("session_id").and_then(|v| v.as_str()),
    ) else {
        return None;
    };
    Some(SessionCrashEventRecord {
        crash_event_id: crash_event_id.to_string(),
        account_id: account_id.to_string(),
        org_id: org_id.to_string(),
        session_id: session_id.to_string(),
        occurred_at_ms: row
            .get("occurred_at_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        stage: parse_sql_enum::<CrashStage>(row, "stage").unwrap_or(CrashStage::Unknown),
        component: row
            .get("component")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        signal: row
            .get("signal")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        error_code: row
            .get("error_code")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        fatal: row.get("fatal").and_then(|v| v.as_u64()).unwrap_or(0) != 0,
        recovered_via: row
            .get("recovered_via")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        provider: row
            .get("provider")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        model: row
            .get("model")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        harness: row
            .get("harness")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    })
}
