// [LAYER: CORE]
//! 6-pillar Empirical Bayes scoring, archetype/bottleneck diagnosis, and story snapshots.

use crate::core::telemetry::kernel::{ratio, ModelAccum};
use crate::domain::{
    global_ranking_provider_factory, BottleneckKind, ConfidenceTier, ModelRankingEntry,
    PredictabilityGrade, ScoreBreakdown, TelemetryEvent, TurnStorySnapshot, WorkdayProjection,
};

pub(super) fn to_story_snapshot(ev: &TelemetryEvent) -> TurnStorySnapshot {
    let total_tokens = ev
        .tokens
        .prompt_tokens
        .saturating_add(ev.tokens.completion_tokens);
    TurnStorySnapshot {
        event_id: ev.event_id.clone(),
        provider: ev.provider.clone(),
        model: ev.model.clone(),
        outcome: ev.execution.outcome,
        duration_ms: ev.execution.duration_ms,
        ttft_ms: ev.execution.ttft_ms,
        llm_rounds: ev.execution.llm_rounds,
        llm_wait_ms: ev.execution.llm_wait_ms,
        tool_exec_ms: ev.execution.tool_exec_ms,
        cas_ms: ev.execution.cas_ms,
        approval_wait_ms: ev.execution.approval_wait_ms,
        max_parallel_tools: ev.dag.max_parallel_tools,
        coalesced_reads: ev.dag.coalesced_reads,
        retries: ev.dag.retries,
        total_tokens,
        cached_prompt_tokens: ev.tokens.cached_prompt_tokens,
        kv_cache_hit_rate: ratio(ev.tokens.cached_prompt_tokens, ev.tokens.prompt_tokens),
        prefix_status: ev.tokens.prefix_status,
        files_changed_count: ev.safety.files_changed_count,
        lines_added: ev.safety.lines_added,
        lines_removed: ev.safety.lines_removed,
        ci_gate_passed: ev.safety.ci_gate_passed,
        ci_gate_ran: ev.safety.ci_gate_ran,
        cas_undo_invoked: ev.safety.cas_undo_invoked,
        subprocesses_avoided: ev.ergonomics.subprocesses_avoided,
        estimated_usd: ev.tokens.estimated_usd,
        billing_kind: ev.tokens.billing_kind,
    }
}

pub(super) fn merge_model_accum(dst: &mut ModelAccum, src: &ModelAccum) {
    dst.turns = dst.turns.saturating_add(src.turns);
    dst.completed_turns = dst.completed_turns.saturating_add(src.completed_turns);
    dst.verified_shipped_turns = dst
        .verified_shipped_turns
        .saturating_add(src.verified_shipped_turns);
    dst.ci_gate_ran = dst.ci_gate_ran.saturating_add(src.ci_gate_ran);
    dst.ci_gate_passed = dst.ci_gate_passed.saturating_add(src.ci_gate_passed);
    dst.turn_latency.merge(&src.turn_latency);
    dst.ttft_latency.merge(&src.ttft_latency);
    dst.total_duration_ms = dst.total_duration_ms.saturating_add(src.total_duration_ms);
    dst.total_llm_wait_ms = dst.total_llm_wait_ms.saturating_add(src.total_llm_wait_ms);
    dst.total_tool_exec_ms = dst
        .total_tool_exec_ms
        .saturating_add(src.total_tool_exec_ms);
    dst.total_cas_ms = dst.total_cas_ms.saturating_add(src.total_cas_ms);
    dst.total_approval_wait_ms = dst
        .total_approval_wait_ms
        .saturating_add(src.total_approval_wait_ms);
    dst.total_llm_rounds = dst.total_llm_rounds.saturating_add(src.total_llm_rounds);
    dst.total_max_parallel_tools = dst
        .total_max_parallel_tools
        .saturating_add(src.total_max_parallel_tools);
    dst.total_coalesced_reads = dst
        .total_coalesced_reads
        .saturating_add(src.total_coalesced_reads);
    dst.total_prompt_tokens = dst
        .total_prompt_tokens
        .saturating_add(src.total_prompt_tokens);
    dst.total_cached_prompt_tokens = dst
        .total_cached_prompt_tokens
        .saturating_add(src.total_cached_prompt_tokens);
    dst.total_completion_tokens = dst
        .total_completion_tokens
        .saturating_add(src.total_completion_tokens);
    dst.total_reasoning_tokens = dst
        .total_reasoning_tokens
        .saturating_add(src.total_reasoning_tokens);
    dst.exact_token_turns = dst.exact_token_turns.saturating_add(src.exact_token_turns);
    dst.exact_prompt_tokens = dst
        .exact_prompt_tokens
        .saturating_add(src.exact_prompt_tokens);
    dst.exact_cached_prompt_tokens = dst
        .exact_cached_prompt_tokens
        .saturating_add(src.exact_cached_prompt_tokens);
    dst.exact_completion_tokens = dst
        .exact_completion_tokens
        .saturating_add(src.exact_completion_tokens);
    dst.prefix_checked_turns = dst
        .prefix_checked_turns
        .saturating_add(src.prefix_checked_turns);
    dst.prefix_stable_turns = dst
        .prefix_stable_turns
        .saturating_add(src.prefix_stable_turns);
    dst.prefix_drift_turns = dst
        .prefix_drift_turns
        .saturating_add(src.prefix_drift_turns);
    dst.verified_lines_changed = dst
        .verified_lines_changed
        .saturating_add(src.verified_lines_changed);
    dst.friction_events = dst.friction_events.saturating_add(src.friction_events);
    dst.metered_usd_total += src.metered_usd_total;
    dst.metered_waste_usd_total += src.metered_waste_usd_total;
    dst.metered_turns = dst.metered_turns.saturating_add(src.metered_turns);
    dst.metered_verified_shipped_turns = dst
        .metered_verified_shipped_turns
        .saturating_add(src.metered_verified_shipped_turns);
    dst.local_no_bill_turns = dst
        .local_no_bill_turns
        .saturating_add(src.local_no_bill_turns);
    dst.subscription_turns = dst
        .subscription_turns
        .saturating_add(src.subscription_turns);
    dst.unknown_billing_turns = dst
        .unknown_billing_turns
        .saturating_add(src.unknown_billing_turns);
}

pub(super) fn build_ranking_entry(
    provider: &str,
    model: &str,
    m: &ModelAccum,
) -> ModelRankingEntry {
    let resolved = global_ranking_provider_factory().resolve_model(provider, model);
    let turn_lat = m.turn_latency.snapshot();
    let ttft_lat = m.ttft_latency.snapshot();
    let verified_ship_rate = ratio(m.verified_shipped_turns, m.turns);
    let ci_gate_pass_rate = (m.ci_gate_ran > 0).then(|| ratio(m.ci_gate_passed, m.ci_gate_ran));
    let cached_prompt_tokens = m.total_cached_prompt_tokens.min(m.total_prompt_tokens);
    let kv_cache_hit_rate = ratio(cached_prompt_tokens, m.total_prompt_tokens);
    let exact_kv_cache_hit_rate = (m.exact_prompt_tokens > 0).then(|| {
        ratio(
            m.exact_cached_prompt_tokens.min(m.exact_prompt_tokens),
            m.exact_prompt_tokens,
        )
    });
    let kv_prefix_stability_rate = ratio(m.prefix_stable_turns, m.prefix_checked_turns);
    let drift_rate = ratio(m.prefix_drift_turns, m.prefix_checked_turns);

    let llm_wait_share = ratio(m.total_llm_wait_ms, m.total_duration_ms);
    let tool_exec_share = ratio(m.total_tool_exec_ms, m.total_duration_ms);
    let cas_overhead_share = ratio(m.total_cas_ms, m.total_duration_ms);
    let approval_wait_share = ratio(m.total_approval_wait_ms, m.total_duration_ms);
    let overhead_share = (1.0
        - (llm_wait_share + tool_exec_share + cas_overhead_share + approval_wait_share))
        .clamp(0.0, 1.0);

    let avg_llm_rounds = if m.turns > 0 {
        m.total_llm_rounds as f64 / m.turns as f64
    } else {
        0.0
    };
    let avg_max_parallel_tools = if m.turns > 0 {
        m.total_max_parallel_tools as f64 / m.turns as f64
    } else {
        0.0
    };
    let coalesced_reads_per_turn = if m.turns > 0 {
        m.total_coalesced_reads as f64 / m.turns as f64
    } else {
        0.0
    };
    let friction_per_100 = if m.turns > 0 {
        (m.friction_events as f64 * 100.0) / m.turns as f64
    } else {
        0.0
    };
    let total_tokens = m
        .total_prompt_tokens
        .saturating_add(m.total_completion_tokens);
    let avg_total_tokens_per_turn = if m.turns > 0 {
        total_tokens as f64 / m.turns as f64
    } else {
        0.0
    };
    let tokens_per_verified_line = (m.verified_lines_changed > 0)
        .then(|| total_tokens as f64 / m.verified_lines_changed as f64);

    // Tail-latency predictability: blend p50 (65%) + p95 (35%) so wild tail spikes cannot hide behind a good median.
    let tail_jitter_ratio = if turn_lat.p50_ms > 0 {
        turn_lat.p95_ms as f64 / turn_lat.p50_ms as f64
    } else {
        1.0
    };
    let predictability_grade = if tail_jitter_ratio <= 2.5 {
        PredictabilityGrade::Steady
    } else if tail_jitter_ratio <= 4.5 {
        PredictabilityGrade::Spiky
    } else {
        PredictabilityGrade::Volatile
    };
    let effective_latency_ms = 0.65 * (turn_lat.p50_ms as f64) + 0.35 * (turn_lat.p95_ms as f64);

    // 5-component raw score (0..=100)
    let verified_ship_pts = 30.0 * verified_ship_rate * ci_gate_pass_rate.unwrap_or(1.0);
    let cache_discipline_pts = 20.0 * (0.5 * kv_cache_hit_rate + 0.5 * kv_prefix_stability_rate);
    let responsiveness_pts = 20.0 / (1.0 + (effective_latency_ms / 15_000.0));
    let dag_parallelism_pts =
        15.0 * (1.0 - (1.0 / (1.0 + avg_max_parallel_tools + coalesced_reads_per_turn)));
    let low_friction_pts = 15.0 / (1.0 + (friction_per_100 / 25.0));
    let raw_score = (verified_ship_pts
        + cache_discipline_pts
        + responsiveness_pts
        + dag_parallelism_pts
        + low_friction_pts)
        .clamp(0.0, 100.0);

    // Concrete 40-turn workday translation so developers internalize real minutes, edits, and cost.
    const WORKDAY_TURNS: u32 = 40;
    let workday_wait_mins = (turn_lat.mean_ms * f64::from(WORKDAY_TURNS)) / 60_000.0;
    let workday_shipped = (verified_ship_rate * f64::from(WORKDAY_TURNS)).round() as u32;
    let workday_interruptions =
        ((friction_per_100 / 100.0) * f64::from(WORKDAY_TURNS)).round() as u32;
    let metered_turns = if m.metered_turns > 0 {
        m.metered_turns
    } else {
        m.turns
            .saturating_sub(m.local_no_bill_turns)
            .saturating_sub(m.subscription_turns)
            .saturating_sub(m.unknown_billing_turns)
    };
    let estimated_daily_usd = (metered_turns > 0 && m.metered_usd_total > 0.0)
        .then(|| (m.metered_usd_total / metered_turns as f64) * f64::from(WORKDAY_TURNS));
    let workday_40_turns = WorkdayProjection {
        turns_per_day: WORKDAY_TURNS,
        total_wait_minutes: workday_wait_mins,
        expected_shipped_turns: workday_shipped,
        expected_interruptions: workday_interruptions,
        estimated_daily_usd,
    };

    // Empirical Bayes shrinkage toward neutral prior (50.0) so 1 lucky turn cannot beat 100 proven turns.
    const PRIOR_K: f64 = 10.0;
    const PRIOR_SCORE: f64 = 50.0;
    let sample_confidence = (m.turns as f64) / (m.turns as f64 + PRIOR_K);
    let confidence_adjusted_score =
        (raw_score * sample_confidence + PRIOR_SCORE * (1.0 - sample_confidence)).clamp(0.0, 100.0);
    let confidence_tier = if m.turns >= 25 {
        ConfidenceTier::Established
    } else if m.turns >= 5 {
        ConfidenceTier::Emerging
    } else {
        ConfidenceTier::Preliminary
    };

    let dominant_bottleneck = if drift_rate >= 0.25 {
        BottleneckKind::CacheDrift
    } else if approval_wait_share >= 0.30 {
        BottleneckKind::ApprovalWait
    } else if cas_overhead_share >= 0.20 {
        BottleneckKind::CasIo
    } else if tool_exec_share >= 0.40 {
        BottleneckKind::ToolExec
    } else if llm_wait_share >= 0.55 {
        BottleneckKind::LlmWait
    } else {
        BottleneckKind::Balanced
    };

    let (archetype, take_home) = diagnose_archetype_and_take_home(
        verified_ship_rate,
        kv_cache_hit_rate,
        drift_rate,
        turn_lat.p50_ms,
        avg_llm_rounds,
        avg_max_parallel_tools,
        friction_per_100,
        dominant_bottleneck,
    );

    ModelRankingEntry {
        provider: provider.to_string(),
        model: model.to_string(),
        rank_zenith: 0,
        rank_tokens: 0,
        rank_delta_vs_tokens: 0,
        turns: m.turns,
        completed_turns: m.completed_turns,
        verified_shipped_turns: m.verified_shipped_turns,
        sample_confidence,
        confidence_tier,
        verified_ship_rate,
        ci_gate_pass_rate,
        turn_latency: turn_lat,
        ttft_latency: ttft_lat,
        tail_jitter_ratio,
        predictability_grade,
        llm_wait_share,
        tool_exec_share,
        cas_overhead_share,
        approval_wait_share,
        overhead_share,
        avg_llm_rounds,
        avg_max_parallel_tools,
        coalesced_reads_per_turn,
        total_prompt_tokens: m.total_prompt_tokens,
        total_cached_prompt_tokens: cached_prompt_tokens,
        total_completion_tokens: m.total_completion_tokens,
        avg_total_tokens_per_turn,
        kv_cache_hit_rate,
        exact_kv_cache_hit_rate,
        kv_prefix_stability_rate,
        verified_lines_changed: m.verified_lines_changed,
        tokens_per_verified_line,
        ergonomic_friction_per_100_turns: friction_per_100,
        metered_usd_total: m.metered_usd_total,
        metered_waste_usd_total: m.metered_waste_usd_total,
        metered_turns,
        metered_verified_shipped_turns: m.metered_verified_shipped_turns,
        local_no_bill_turns: m.local_no_bill_turns,
        subscription_turns: m.subscription_turns,
        unknown_billing_turns: m.unknown_billing_turns,
        score_breakdown: ScoreBreakdown {
            verified_ship_pts,
            cache_discipline_pts,
            responsiveness_pts,
            dag_parallelism_pts,
            low_friction_pts,
            raw_score,
            confidence_adjusted_score,
        },
        zenith_velocity_score: confidence_adjusted_score,
        workday_40_turns,
        archetype,
        dominant_bottleneck,
        take_home,
        verified_ship_share: 0.0,
        raw_token_share: 0.0,
        trend_score_delta: None,
        provider_display_name: resolved.provider_display_name,
        provider_monogram: resolved.provider_monogram,
        provider_color: resolved.provider_color,
        provider_tier: resolved.provider_tier.as_str().to_string(),
        model_display_name: resolved.model_display_name,
        model_role: resolved.model_role,
        is_catalog_model: resolved.is_catalog_model,
        total_uncached_prompt_tokens: m
            .total_prompt_tokens
            .saturating_sub(m.total_cached_prompt_tokens.min(m.total_prompt_tokens)),
        total_reasoning_tokens: m.total_reasoning_tokens,
        avg_prompt_tokens_per_turn: if m.turns > 0 {
            m.total_prompt_tokens as f64 / m.turns as f64
        } else {
            0.0
        },
        avg_cached_tokens_per_turn: if m.turns > 0 {
            m.total_cached_prompt_tokens.min(m.total_prompt_tokens) as f64 / m.turns as f64
        } else {
            0.0
        },
        avg_completion_tokens_per_turn: if m.turns > 0 {
            m.total_completion_tokens as f64 / m.turns as f64
        } else {
            0.0
        },
        input_output_token_ratio: if m.total_completion_tokens > 0 {
            m.total_prompt_tokens as f64 / m.total_completion_tokens as f64
        } else {
            0.0
        },
        tokens_per_verified_ship: (m.verified_shipped_turns > 0).then(|| {
            m.total_prompt_tokens
                .saturating_add(m.total_completion_tokens) as f64
                / m.verified_shipped_turns as f64
        }),
        exact_token_metering_rate: ratio(m.exact_token_turns, m.turns),
    }
}

#[allow(clippy::too_many_arguments)]
fn diagnose_archetype_and_take_home(
    ship_rate: f64,
    kv_hit: f64,
    drift_rate: f64,
    p50_ms: u64,
    avg_rounds: f64,
    avg_parallel: f64,
    friction_per_100: f64,
    bottleneck: BottleneckKind,
) -> (String, String) {
    if ship_rate < 0.50 && (avg_rounds >= 5.0 || friction_per_100 >= 80.0) {
        return (
            "Token Mill Thrasher".to_string(),
            format!(
                "Burns {:.1} LLM rounds per turn with {:.0}% verified ship rate — looks busy on token charts while stalling real work.",
                avg_rounds,
                ship_rate * 100.0
            ),
        );
    }
    if drift_rate >= 0.25 {
        return (
            "Cache Buster".to_string(),
            format!(
                "Prefix drifted on {:.0}% of turns, forcing full prompt re-prefill instead of reusing KV cache.",
                drift_rate * 100.0
            ),
        );
    }
    if friction_per_100 >= 50.0 {
        return (
            "High-Friction Runner".to_string(),
            format!(
                "{friction_per_100:.0} friction events per 100 turns (retries, denials, or rollbacks) interrupt developer flow."
            ),
        );
    }
    if ship_rate >= 0.85 && p50_ms <= 5_000 && avg_parallel >= 2.0 {
        return (
            "Ship-First Sprinter".to_string(),
            format!(
                "Ships {:.0}% of turns in {:.1}s p50 while fanning out {:.1} parallel tools per round.",
                ship_rate * 100.0,
                p50_ms as f64 / 1000.0,
                avg_parallel
            ),
        );
    }
    if ship_rate >= 0.80 && kv_hit >= 0.70 {
        return (
            "Cache-Pinned Workhorse".to_string(),
            format!(
                "Reuses {:.0}% of prompt tokens from KV cache while maintaining {:.0}% verified ship rate.",
                kv_hit * 100.0,
                ship_rate * 100.0
            ),
        );
    }
    let bn_note = match bottleneck {
        BottleneckKind::LlmWait => "Most wall-clock sits in model wait; tighter context or faster time-to-first-token will move the needle.",
        BottleneckKind::ToolExec => "Tool execution dominates turn time; parallelizing non-conflicting reads yields the biggest win.",
        BottleneckKind::CasIo => "Checkpoint snapshot I/O is elevated; large untracked build artifacts may be slowing turns.",
        BottleneckKind::ApprovalWait => "Human approval wait dominates turn duration; tune permission defaults for safe read/edit flows.",
        BottleneckKind::CacheDrift => "Prompt cache instability is forcing full re-prefill across turns.",
        BottleneckKind::Balanced => "Balanced latency waterfall across model wait, tool execution, and safety checkpoints.",
    };
    ("Steady Builder".to_string(), bn_note.to_string())
}
