// [LAYER: CORE]
//! Single-pass provider telemetry aggregation for `CW-METH-2026.1` evidence extraction.

use std::collections::BTreeMap;

use crate::core::creditwatch::methodology::types::{percentile_u64, ProviderTelemetryEvidence};
use crate::domain::{BillingKind, PrefixStabilityKind, TelemetryEvent, TurnOutcome};

#[derive(Default)]
struct BucketStats {
    turns: u64,
    non_cancelled_turns: u64,
    completed: u64,
    failed: u64,
    provider_round_ms: Vec<u64>,
    tpot_us: Vec<u64>,
}

pub fn aggregate_provider_telemetry(
    provider_id: &str,
    events: &[&TelemetryEvent],
    failover_attributed_events: &[&TelemetryEvent],
) -> ProviderTelemetryEvidence {
    let turns = events.len() as u64;
    if turns == 0 {
        let mut rate_limit_hits = 0u64;
        let mut server_error_hits = 0u64;
        let mut timeout_hits = 0u64;
        let mut network_error_hits = 0u64;
        let mut budget_error_hits = 0u64;
        let mut contract_error_hits = 0u64;
        let mut auth_error_hits = 0u64;
        let mut backoff_wait_ms_total = 0u64;
        let mut window_start_ms = u64::MAX;
        let mut window_end_ms = 0u64;
        for ev in failover_attributed_events {
            window_start_ms = window_start_ms.min(ev.timestamp_ms);
            window_end_ms = window_end_ms.max(ev.timestamp_ms);
            let pc = &ev.provider_credit;
            rate_limit_hits = rate_limit_hits.saturating_add(pc.rate_limit_hits as u64);
            server_error_hits = server_error_hits.saturating_add(pc.server_error_hits as u64);
            timeout_hits = timeout_hits.saturating_add(pc.timeout_hits as u64);
            network_error_hits = network_error_hits.saturating_add(pc.network_error_hits as u64);
            budget_error_hits = budget_error_hits.saturating_add(pc.budget_error_hits as u64);
            contract_error_hits = contract_error_hits.saturating_add(pc.contract_error_hits as u64);
            auth_error_hits = auth_error_hits.saturating_add(pc.auth_error_hits as u64);
            backoff_wait_ms_total = backoff_wait_ms_total.saturating_add(pc.backoff_wait_ms);
        }
        let failed_primary_failover_events = failover_attributed_events.len() as u64;
        return ProviderTelemetryEvidence {
            provider_id: provider_id.to_string(),
            turns: 0,
            completed_turns: 0,
            failed_turns: 0,
            cancelled_turns: 0,
            rolled_back_turns: 0,
            deferred_turns: 0,
            verified_ship_rate: 0.0,
            provider_delivery_rate: 0.0,
            total_retries: 0,
            retry_rate: 0.0,
            tool_calls: 0,
            tool_failures: 0,
            p50_ms: 0,
            p95_ms: 0,
            p99_ms: 0,
            provider_round_p50_ms: 0,
            provider_round_p95_ms: 0,
            provider_round_p99_ms: 0,
            tpot_p50_us: None,
            tpot_p95_us: None,
            tpot_sample_count: 0,
            inference_turns: 0,
            ttft_p50_ms: 0,
            ttft_p95_ms: 0,
            tail_ratio: None,
            bucket_latency_cv: None,
            ship_rate_swing_pct: None,
            distinct_time_buckets: 0,
            degraded_buckets: 0,
            latency_spike_buckets: 0,
            overlapped_outage_latency_buckets: 0,
            recovery_trajectory: "unobserved".to_string(),
            active_models_count: 0,
            max_model_concentration_pct: 0.0,
            kv_cache_hit_rate: 0.0,
            kv_prefix_stability_rate: 0.0,
            exact_token_metering_rate: 0.0,
            failure_waste_tax_pct: None,
            metered_usd_total: 0.0,
            metered_turns: 0,
            subscription_turns: 0,
            local_turns: 0,
            parallel_tool_turns: 0,
            rate_limit_hits,
            server_error_hits,
            timeout_hits,
            network_error_hits,
            budget_error_hits,
            contract_error_hits,
            auth_error_hits,
            fallback_model_turns: 0,
            provider_failover_turns: failed_primary_failover_events,
            failed_primary_failover_events,
            rescue_failover_turns: 0,
            backoff_wait_ms_total,
            avg_intra_turn_jitter: None,
            window_start_ms: (window_start_ms != u64::MAX).then_some(window_start_ms),
            window_end_ms: (window_end_ms > 0).then_some(window_end_ms),
        };
    }

    let mut completed_turns = 0u64;
    let mut failed_turns = 0u64;
    let mut cancelled_turns = 0u64;
    let mut rolled_back_turns = 0u64;
    let mut deferred_turns = 0u64;
    let mut total_retries = 0u64;
    let mut tool_calls = 0u64;
    let mut tool_failures = 0u64;
    let mut durations: Vec<u64> = Vec::with_capacity(events.len());
    let mut provider_round_latencies: Vec<u64> = Vec::with_capacity(events.len());
    let mut all_provider_round_latencies: Vec<u64> = Vec::with_capacity(events.len());
    let mut tpot_us_samples: Vec<u64> = Vec::with_capacity(events.len());
    let mut inference_turns = 0u64;
    let mut ttfts: Vec<u64> = Vec::new();
    let mut model_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut prompt_total = 0u64;
    let mut cached_total = 0u64;
    let mut stable_prefix_turns = 0u64;
    let mut exact_token_turns = 0u64;
    let mut turns_with_tokens = 0u64;
    let mut total_raw_tokens = 0u64;
    let mut exact_raw_tokens = 0u64;
    let mut metered_usd_total = 0.0f64;
    let mut wasted_usd_total = 0.0f64;
    let mut metered_turns = 0u64;
    let mut subscription_turns = 0u64;
    let mut local_turns = 0u64;
    let mut parallel_tool_turns = 0u64;
    let mut rate_limit_hits = 0u64;
    let mut server_error_hits = 0u64;
    let mut timeout_hits = 0u64;
    let mut network_error_hits = 0u64;
    let mut budget_error_hits = 0u64;
    let mut contract_error_hits = 0u64;
    let mut auth_error_hits = 0u64;
    let mut fallback_model_turns = 0u64;
    let mut provider_failover_turns = 0u64;
    let mut rescue_failover_turns = 0u64;
    let mut backoff_wait_ms_total = 0u64;
    let mut jitter_ratios: Vec<f64> = Vec::new();
    let mut window_start_ms = u64::MAX;
    let mut window_end_ms = 0u64;

    // Adaptive bucket size: 1h if span <= 72h, else 24h so multi-day windows remain clean
    for ev in events {
        window_start_ms = window_start_ms.min(ev.timestamp_ms);
        window_end_ms = window_end_ms.max(ev.timestamp_ms);
    }
    let span_ms = window_end_ms.saturating_sub(window_start_ms);
    let bucket_ms: u64 = if span_ms > 72 * 3_600_000 {
        24 * 3_600_000
    } else if span_ms > 6 * 3_600_000 {
        3_600_000
    } else {
        600_000
    };

    let mut buckets: BTreeMap<u64, BucketStats> = BTreeMap::new();

    for ev in events {
        let ci_ok = !ev.safety.ci_gate_ran || ev.safety.ci_gate_passed;
        let is_completed =
            ev.execution.outcome == TurnOutcome::Completed && !ev.safety.cas_undo_invoked && ci_ok;
        match ev.execution.outcome {
            TurnOutcome::Completed => {
                if is_completed {
                    completed_turns += 1;
                } else if ev.safety.cas_undo_invoked {
                    rolled_back_turns += 1;
                } else {
                    failed_turns += 1;
                }
            }
            TurnOutcome::Failed => failed_turns += 1,
            TurnOutcome::Cancelled => cancelled_turns += 1,
            TurnOutcome::RolledBack => rolled_back_turns += 1,
            TurnOutcome::Deferred => deferred_turns += 1,
        }
        total_retries = total_retries.saturating_add(ev.dag.retries as u64);
        let summary_calls: u64 = ev.dag.tool_summaries.iter().map(|t| t.calls as u64).sum();
        let summary_fails: u64 = ev
            .dag
            .tool_summaries
            .iter()
            .map(|t| t.calls.saturating_sub(t.successes) as u64)
            .sum();
        if summary_calls > 0 {
            tool_calls = tool_calls.saturating_add(summary_calls);
            tool_failures = tool_failures.saturating_add(summary_fails);
        } else if ev.dag.tools_run > 0 {
            // Historical HEAV3NS-MICRO receipts record `dag.tools_run` even when per-tool
            // breakdowns (`tool_summaries`) were not emitted; honor observed tool volume
            // and attribute any failed shell commands cleanly.
            let run = ev.dag.tools_run as u64;
            tool_calls = tool_calls.saturating_add(run);
            tool_failures =
                tool_failures.saturating_add((ev.safety.commands_failed as u64).min(run));
        }
        if ev.dag.parallel_tool_rounds > 0 {
            parallel_tool_turns += 1;
        }
        durations.push(ev.execution.duration_ms);
        let timing = ev.resolved_timing();
        let rounds = ev.execution.llm_rounds.max(1) as u64;
        let raw_provider_ms = timing
            .provider_wait_ms
            .filter(|&ms| ms > 0)
            .unwrap_or(timing.active_ms);
        let per_round_ms = (raw_provider_ms / rounds).max(1);
        all_provider_round_latencies.push(per_round_ms);
        let turn_raw_tokens = ev
            .tokens
            .prompt_tokens
            .saturating_add(ev.tokens.completion_tokens);
        let ran_inference = is_completed || turn_raw_tokens > 0;
        let mut turn_tpot_us: Option<u64> = None;
        if ran_inference {
            inference_turns += 1;
            provider_round_latencies.push(per_round_ms);
            // Workload-invariant TPOT (microseconds per output token) over completed
            // generation turns (>= 50 completion tokens) so user-cancelled idle turns
            // and varying prompt/output sizes never masquerade as latency spikes.
            if is_completed && ev.tokens.completion_tokens >= 50 && raw_provider_ms > 0 {
                let ttft_deduct = ev.execution.ttft_ms.unwrap_or(0).min(raw_provider_ms / 2);
                let decode_ms = raw_provider_ms.saturating_sub(ttft_deduct).max(1);
                let us_per_tok = ((decode_ms as f64) * 1_000.0
                    / (ev.tokens.completion_tokens as f64))
                    .round()
                    .max(1.0) as u64;
                tpot_us_samples.push(us_per_tok);
                turn_tpot_us = Some(us_per_tok);
            }
        }
        if let Some(ttft) = ev.execution.ttft_ms {
            if ttft > 0 && ran_inference {
                ttfts.push(ttft);
            }
        }
        *model_counts
            .entry(ev.model.trim().to_ascii_lowercase())
            .or_insert(0) += 1;

        prompt_total = prompt_total.saturating_add(ev.tokens.prompt_tokens);
        let clamped_cached = ev.tokens.cached_prompt_tokens.min(ev.tokens.prompt_tokens);
        cached_total = cached_total.saturating_add(clamped_cached);
        if matches!(
            ev.tokens.prefix_status,
            PrefixStabilityKind::PinnedInitial | PrefixStabilityKind::Stable
        ) {
            stable_prefix_turns += 1;
        }
        total_raw_tokens = total_raw_tokens.saturating_add(turn_raw_tokens);
        if turn_raw_tokens > 0 {
            turns_with_tokens += 1;
            if ev.tokens.tokens_exact {
                exact_raw_tokens = exact_raw_tokens.saturating_add(turn_raw_tokens);
                exact_token_turns += 1;
            }
        } else if ev.tokens.tokens_exact {
            exact_token_turns += 1;
        }
        match ev.tokens.billing_kind {
            BillingKind::Metered => metered_turns += 1,
            BillingKind::Subscription => subscription_turns += 1,
            BillingKind::LocalNoBill => local_turns += 1,
            BillingKind::Unknown => {}
        }
        if ev.tokens.billing_kind == BillingKind::Metered {
            if let Some(usd) = ev.tokens.estimated_usd {
                if usd.is_finite() && usd > 0.0 {
                    metered_usd_total += usd;
                    if !is_completed {
                        wasted_usd_total += usd;
                    }
                }
            }
        }

        let bkey = (ev.timestamp_ms / bucket_ms) * bucket_ms;
        let pc = &ev.provider_credit;
        // Primary-Provider Failover Attribution: if another primary provider failed and THIS
        // provider rescued the turn via fallback chain, credit the rescue cleanly without
        // penalizing the rescuer for the failed primary's HTTP faults/backoff!
        let rescued_different_primary = pc.provider_failover_triggered
            && pc
                .failed_primary_provider
                .as_deref()
                .is_some_and(|fp| !fp.eq_ignore_ascii_case(provider_id));
        if rescued_different_primary {
            rescue_failover_turns += 1;
        } else {
            rate_limit_hits = rate_limit_hits.saturating_add(pc.rate_limit_hits as u64);
            server_error_hits = server_error_hits.saturating_add(pc.server_error_hits as u64);
            timeout_hits = timeout_hits.saturating_add(pc.timeout_hits as u64);
            network_error_hits = network_error_hits.saturating_add(pc.network_error_hits as u64);
            budget_error_hits = budget_error_hits.saturating_add(pc.budget_error_hits as u64);
            contract_error_hits = contract_error_hits.saturating_add(pc.contract_error_hits as u64);
            auth_error_hits = auth_error_hits.saturating_add(pc.auth_error_hits as u64);
            if pc.fallback_model_triggered {
                fallback_model_turns += 1;
            }
            if pc.provider_failover_triggered {
                provider_failover_turns += 1;
            }
            backoff_wait_ms_total = backoff_wait_ms_total.saturating_add(pc.backoff_wait_ms);
        }
        // Only measure intra-turn round jitter on multi-round inference turns with a
        // meaningful >= 500ms floor so instant cached tool-dispatch acks vs long code-gen
        // rounds do not fabricate artificial 15x–20x jitter ratios.
        if ev.execution.llm_rounds >= 2
            && pc.min_round_llm_ms >= 500
            && pc.max_round_llm_ms >= pc.min_round_llm_ms
        {
            jitter_ratios.push((pc.max_round_llm_ms as f64) / (pc.min_round_llm_ms as f64));
        }
        let b = buckets.entry(bkey).or_default();
        b.turns += 1;
        if ev.execution.outcome != TurnOutcome::Cancelled {
            b.non_cancelled_turns += 1;
        }
        if is_completed {
            b.completed += 1;
        } else if matches!(
            ev.execution.outcome,
            TurnOutcome::Failed | TurnOutcome::RolledBack
        ) || (ev.execution.outcome == TurnOutcome::Completed && !is_completed)
        {
            b.failed += 1;
        }
        if ran_inference {
            b.provider_round_ms.push(per_round_ms);
        }
        if let Some(us_per_tok) = turn_tpot_us {
            b.tpot_us.push(us_per_tok);
        }
    }

    // Attribute failover faults that forced HEAV3NS-MICRO to abandon THIS provider as primary
    let failed_primary_failover_events = failover_attributed_events.len() as u64;
    for ev in failover_attributed_events {
        let pc = &ev.provider_credit;
        provider_failover_turns += 1;
        rate_limit_hits = rate_limit_hits.saturating_add(pc.rate_limit_hits as u64);
        server_error_hits = server_error_hits.saturating_add(pc.server_error_hits as u64);
        timeout_hits = timeout_hits.saturating_add(pc.timeout_hits as u64);
        network_error_hits = network_error_hits.saturating_add(pc.network_error_hits as u64);
        budget_error_hits = budget_error_hits.saturating_add(pc.budget_error_hits as u64);
        contract_error_hits = contract_error_hits.saturating_add(pc.contract_error_hits as u64);
        auth_error_hits = auth_error_hits.saturating_add(pc.auth_error_hits as u64);
        backoff_wait_ms_total = backoff_wait_ms_total.saturating_add(pc.backoff_wait_ms);
    }

    durations.sort_unstable();
    ttfts.sort_unstable();
    tpot_us_samples.sort_unstable();
    let effective_round_latencies = if provider_round_latencies.is_empty() {
        &mut all_provider_round_latencies
    } else {
        &mut provider_round_latencies
    };
    effective_round_latencies.sort_unstable();

    let p50_ms = percentile_u64(&durations, 0.50);
    let p95_ms = percentile_u64(&durations, 0.95);
    let p99_ms = percentile_u64(&durations, 0.99);
    let provider_round_p50_ms = percentile_u64(effective_round_latencies, 0.50);
    let provider_round_p95_ms = percentile_u64(effective_round_latencies, 0.95);
    let provider_round_p99_ms = percentile_u64(effective_round_latencies, 0.99);
    let ttft_p50_ms = percentile_u64(&ttfts, 0.50);
    let ttft_p95_ms = percentile_u64(&ttfts, 0.95);
    let tpot_sample_count = tpot_us_samples.len() as u64;
    let use_tpot_consistency = tpot_us_samples.len() >= 3;
    let (tpot_p50_us, tpot_p95_us) = if !tpot_us_samples.is_empty() {
        (
            Some(percentile_u64(&tpot_us_samples, 0.50)),
            Some(percentile_u64(&tpot_us_samples, 0.95)),
        )
    } else {
        (None, None)
    };
    // Prefer workload-invariant TPOT (us/token) tail ratio when >= 3 completed generation
    // samples exist; fall back to per-round provider wait for ultra-short / non-generative traffic.
    let tail_ratio = if use_tpot_consistency {
        match (tpot_p50_us, tpot_p95_us) {
            (Some(p50), Some(p95)) if p50 > 0 => Some((p95 as f64) / (p50 as f64)),
            _ => None,
        }
    } else if provider_round_p50_ms > 0 {
        Some((provider_round_p95_ms as f64) / (provider_round_p50_ms as f64))
    } else {
        None
    };

    let mut bucket_p50s: Vec<f64> = Vec::with_capacity(buckets.len());
    let mut bucket_delivery_rates: Vec<(u64, u64, f64)> = Vec::with_capacity(buckets.len());
    let mut degraded_buckets = 0usize;
    let mut latency_spike_buckets = 0usize;
    let mut overlapped_outage_latency_buckets = 0usize;
    let min_bucket_sample_for_noise_filter = if turns >= 10 { 2u64 } else { 1u64 };

    for b in buckets.values_mut() {
        let mut is_degraded = false;
        if b.non_cancelled_turns > 0 {
            let bdelivery = (b.completed as f64) / (b.non_cancelled_turns as f64);
            bucket_delivery_rates.push((b.non_cancelled_turns, b.completed, bdelivery));
            if b.non_cancelled_turns >= min_bucket_sample_for_noise_filter {
                is_degraded = bdelivery < 0.72
                    || (b.failed > 0 && (b.failed as f64 / b.non_cancelled_turns as f64) >= 0.25);
            }
        }

        let mut is_latency_spike = false;
        if use_tpot_consistency {
            if !b.tpot_us.is_empty() {
                b.tpot_us.sort_unstable();
                let bp50 = percentile_u64(&b.tpot_us, 0.50);
                let bp95 = percentile_u64(&b.tpot_us, 0.95);
                let ref_p50 = tpot_p50_us.unwrap_or(0);
                bucket_p50s.push(bp50 as f64);
                is_latency_spike = ref_p50 > 0
                    && ((bp95 as f64) >= (ref_p50 as f64) * 3.5
                        || (bp50 as f64) >= (ref_p50 as f64) * 2.2);
            }
        } else if !b.provider_round_ms.is_empty() {
            b.provider_round_ms.sort_unstable();
            let bp50 = percentile_u64(&b.provider_round_ms, 0.50);
            let bp95 = percentile_u64(&b.provider_round_ms, 0.95);
            bucket_p50s.push(bp50 as f64);
            is_latency_spike = provider_round_p50_ms > 0
                && ((bp95 as f64) >= (provider_round_p50_ms as f64) * 3.5
                    || (bp50 as f64) >= (provider_round_p50_ms as f64) * 2.2);
        }

        if is_degraded {
            degraded_buckets += 1;
        }
        if is_latency_spike {
            latency_spike_buckets += 1;
        }
        if is_degraded && is_latency_spike {
            overlapped_outage_latency_buckets += 1;
        }
    }

    let bucket_latency_cv = if bucket_p50s.len() >= 2 {
        let mean = bucket_p50s.iter().sum::<f64>() / (bucket_p50s.len() as f64);
        if mean > 1.0 {
            let var = bucket_p50s.iter().map(|x| (x - mean).powi(2)).sum::<f64>()
                / (bucket_p50s.len() as f64);
            Some(var.sqrt() / mean)
        } else {
            Some(0.0)
        }
    } else {
        None
    };

    let substantive_delivery_rates: Vec<f64> = bucket_delivery_rates
        .iter()
        .filter(|(nc, _, _)| *nc >= min_bucket_sample_for_noise_filter)
        .map(|(_, _, rate)| *rate)
        .collect();
    let ship_rate_swing_pct = if substantive_delivery_rates.len() >= 2 {
        let min_s = substantive_delivery_rates
            .iter()
            .copied()
            .fold(f64::INFINITY, f64::min);
        let max_s = substantive_delivery_rates
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        Some(((max_s - min_s) * 100.0).max(0.0))
    } else {
        None
    };

    // Turn-weighted chronological trajectory: split buckets into earlier (first 2/3)
    // vs recent (final 1/3) and weight by non-cancelled turns so a single 1-turn noise
    // bucket cannot flip an entire multi-hour surveillance window to "deteriorating".
    let recovery_trajectory = if bucket_delivery_rates.len() < 3 {
        "insufficient_window".to_string()
    } else {
        let split = (bucket_delivery_rates.len() * 2) / 3;
        let (earlier_nc, earlier_comp) = bucket_delivery_rates[..split]
            .iter()
            .fold((0u64, 0u64), |(nc, comp), (bnc, bcomp, _)| {
                (nc + *bnc, comp + *bcomp)
            });
        let (recent_nc, recent_comp) = bucket_delivery_rates[split..]
            .iter()
            .fold((0u64, 0u64), |(nc, comp), (bnc, bcomp, _)| {
                (nc + *bnc, comp + *bcomp)
            });
        if earlier_nc < 3 || recent_nc < 3 {
            "stable".to_string()
        } else {
            let earlier = (earlier_comp as f64) / (earlier_nc as f64);
            let recent = (recent_comp as f64) / (recent_nc as f64);
            // Do not flag Prime delivery (>= 88% recent non-cancelled delivery with 0 degraded buckets)
            // as "deteriorating" merely because an earlier small window happened to be 100.0%.
            if recent - earlier >= 0.08 {
                "recovering".to_string()
            } else if (earlier - recent >= 0.10 && recent < 0.88) || (earlier - recent >= 0.16) {
                "deteriorating".to_string()
            } else {
                "stable".to_string()
            }
        }
    };

    let max_model_turns = model_counts.values().copied().max().unwrap_or(0);
    let max_model_concentration_pct = (max_model_turns as f64 / turns as f64) * 100.0;
    // Exact KV-cache hit ratio: prompt_tokens ALREADY includes cached_prompt_tokens
    // across OpenAI, Anthropic, and Gemini wire dialects (clamped per-event above).
    let kv_cache_hit_rate = if prompt_total > 0 {
        (cached_total as f64) / (prompt_total as f64)
    } else {
        0.0
    };
    let failure_waste_tax_pct = if metered_usd_total > 0.0001 {
        Some((wasted_usd_total / metered_usd_total) * 100.0)
    } else {
        None
    };
    let non_cancelled_turns = turns.saturating_sub(cancelled_turns);
    let provider_delivery_rate = if non_cancelled_turns > 0 {
        (completed_turns as f64) / (non_cancelled_turns as f64)
    } else {
        0.0
    };
    let exact_token_metering_rate = if total_raw_tokens > 0 {
        (exact_raw_tokens as f64) / (total_raw_tokens as f64)
    } else if turns_with_tokens > 0 {
        (exact_token_turns as f64) / (turns_with_tokens as f64)
    } else {
        (exact_token_turns as f64) / (turns as f64)
    };

    ProviderTelemetryEvidence {
        provider_id: provider_id.to_string(),
        turns,
        completed_turns,
        failed_turns,
        cancelled_turns,
        rolled_back_turns,
        deferred_turns,
        verified_ship_rate: (completed_turns as f64) / (turns as f64),
        provider_delivery_rate,
        total_retries,
        retry_rate: (total_retries as f64) / (turns as f64),
        tool_calls,
        tool_failures,
        p50_ms,
        p95_ms,
        p99_ms,
        provider_round_p50_ms,
        provider_round_p95_ms,
        provider_round_p99_ms,
        tpot_p50_us,
        tpot_p95_us,
        tpot_sample_count,
        inference_turns,
        ttft_p50_ms,
        ttft_p95_ms,
        tail_ratio,
        bucket_latency_cv,
        ship_rate_swing_pct,
        distinct_time_buckets: buckets.len(),
        degraded_buckets,
        latency_spike_buckets,
        overlapped_outage_latency_buckets,
        recovery_trajectory,
        active_models_count: model_counts.len(),
        max_model_concentration_pct,
        kv_cache_hit_rate,
        kv_prefix_stability_rate: (stable_prefix_turns as f64) / (turns as f64),
        exact_token_metering_rate,
        failure_waste_tax_pct,
        metered_usd_total,
        metered_turns,
        subscription_turns,
        local_turns,
        parallel_tool_turns,
        rate_limit_hits,
        server_error_hits,
        timeout_hits,
        network_error_hits,
        budget_error_hits,
        contract_error_hits,
        auth_error_hits,
        fallback_model_turns,
        provider_failover_turns,
        failed_primary_failover_events,
        rescue_failover_turns,
        backoff_wait_ms_total,
        avg_intra_turn_jitter: if jitter_ratios.is_empty() {
            None
        } else {
            Some(jitter_ratios.iter().sum::<f64>() / (jitter_ratios.len() as f64))
        },
        window_start_ms: Some(window_start_ms),
        window_end_ms: Some(window_end_ms),
    }
}
