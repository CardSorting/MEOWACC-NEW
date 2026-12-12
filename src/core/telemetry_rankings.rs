// [LAYER: CORE]
//! Multi-lens 6-pillar ranking engine (Empirical Bayes confidence, 5-part score attribution,
//! Token-Mill rank delta, archetype & bottleneck diagnosis, and contrasting Hero Stories).

use std::collections::{BTreeMap, HashMap};

use chrono::{TimeZone, Utc};

use crate::core::telemetry_kernel::{ratio, LiveTelemetryRollups, ModelAccum, TelemetryKernel};
use crate::domain::{
    BottleneckKind, ConfidenceTier, EfficiencyQuadrant, HeroStoriesResponse, ModelRankingEntry,
    ModelRunEconomics, ModelTrendSummary, OrgEconomicsResponse, PedagogicalTakeHome,
    PredictabilityGrade, RankingSortBy, RankingWindow, RankingsQuery, ScoreBreakdown,
    TelemetryEvent, TelemetryQuery, TelemetryTrendsResponse, TrendAlert, TrendDirection,
    TrendPoint, TurnOutcome, TurnStorySnapshot, WorkdayProjection, TELEMETRY_SCHEMA_V2,
};

impl TelemetryKernel {
    /// Default 6-pillar Verified-Velocity rankings across `(provider, model)` pairs.
    pub fn rankings(&self) -> Vec<ModelRankingEntry> {
        self.rankings_with_query(&RankingsQuery::default())
    }

    /// Filterable, multi-lens 6-pillar rankings with Empirical Bayes sample confidence,
    /// full 5-component score attribution, rank delta vs raw token volume, and developer take-homes.
    pub fn rankings_with_query(&self, query: &RankingsQuery) -> Vec<ModelRankingEntry> {
        let from_ms = query.window.duration_ms().map(|dur| {
            let now_ms = Utc::now().timestamp_millis().max(0) as u64;
            now_ms.saturating_sub(dur)
        });

        let filtered_accum: Option<HashMap<(String, String), ModelAccum>> =
            if query.turn_kind.is_some()
                || query.arch.is_some()
                || query.window != RankingWindow::All
            {
                let mut map: HashMap<(String, String), ModelAccum> = HashMap::new();
                if let Ok(qres) = self.query(&TelemetryQuery {
                    from_ms,
                    limit: Some(2000),
                    ..Default::default()
                }) {
                    for ev in qres.events {
                        if let Some(tk) = query.turn_kind {
                            if ev.execution.turn_kind != tk {
                                continue;
                            }
                        }
                        if let Some(ref arch) = query.arch {
                            if !ev.arch.eq_ignore_ascii_case(arch.trim()) {
                                continue;
                            }
                        }
                        let mut tmp = LiveTelemetryRollups::default();
                        tmp.record(&ev);
                        for (k, v) in tmp.per_model {
                            let target = map.entry(k).or_default();
                            merge_model_accum(target, &v);
                        }
                    }
                }
                Some(map)
            } else {
                None
            };

        let guard = self.rollups.read();
        let source_map = filtered_accum.as_ref().unwrap_or(&guard.per_model);
        let min_turns = query.min_turns.unwrap_or(1);

        let mut entries: Vec<ModelRankingEntry> = source_map
            .iter()
            .filter(|(_, m)| m.turns >= min_turns)
            .map(|((provider, model), m)| build_ranking_entry(provider, model, m))
            .collect();

        // Assign 1-based raw-token ranks (OpenRouter-style) first so every row exposes its illusion delta.
        let mut by_tokens: Vec<(usize, u64)> = entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                (
                    i,
                    e.total_prompt_tokens
                        .saturating_add(e.total_completion_tokens),
                )
            })
            .collect();
        by_tokens.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        for (rank_idx, (entry_idx, _)) in by_tokens.into_iter().enumerate() {
            entries[entry_idx].rank_tokens = rank_idx + 1;
        }

        // Assign 1-based Zenith Verified-Velocity ranks.
        let mut by_zenith: Vec<(usize, f64, u64)> = entries
            .iter()
            .enumerate()
            .map(|(i, e)| (i, e.zenith_velocity_score, e.turns))
            .collect();
        by_zenith.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.2.cmp(&a.2)));
        for (rank_idx, (entry_idx, _, _)) in by_zenith.into_iter().enumerate() {
            entries[entry_idx].rank_zenith = rank_idx + 1;
            let e = &mut entries[entry_idx];
            e.rank_delta_vs_tokens = e.rank_tokens as i32 - e.rank_zenith as i32;
        }

        match query.sort_by {
            RankingSortBy::Zenith => entries.sort_by(|a, b| {
                a.rank_zenith
                    .cmp(&b.rank_zenith)
                    .then(b.turns.cmp(&a.turns))
            }),
            RankingSortBy::Tokens => entries.sort_by(|a, b| a.rank_tokens.cmp(&b.rank_tokens)),
            RankingSortBy::ShipRate => entries.sort_by(|a, b| {
                b.verified_ship_rate
                    .total_cmp(&a.verified_ship_rate)
                    .then(a.rank_zenith.cmp(&b.rank_zenith))
            }),
            RankingSortBy::Latency => entries.sort_by(|a, b| {
                a.turn_latency
                    .p50_ms
                    .cmp(&b.turn_latency.p50_ms)
                    .then(a.rank_zenith.cmp(&b.rank_zenith))
            }),
            RankingSortBy::KvCache => entries.sort_by(|a, b| {
                b.kv_cache_hit_rate.total_cmp(&a.kv_cache_hit_rate).then(
                    b.kv_prefix_stability_rate
                        .total_cmp(&a.kv_prefix_stability_rate),
                )
            }),
            RankingSortBy::Friction => entries.sort_by(|a, b| {
                a.ergonomic_friction_per_100_turns
                    .total_cmp(&b.ergonomic_friction_per_100_turns)
                    .then(a.rank_zenith.cmp(&b.rank_zenith))
            }),
            RankingSortBy::Efficiency => entries.sort_by(|a, b| {
                let ea = a.tokens_per_verified_line.unwrap_or(f64::INFINITY);
                let eb = b.tokens_per_verified_line.unwrap_or(f64::INFINITY);
                ea.total_cmp(&eb).then(a.rank_zenith.cmp(&b.rank_zenith))
            }),
        }

        entries
    }

    /// Synthesizes contrasting real turns and live engineering take-homes for `/rankings`.
    pub fn hero_stories(&self) -> HeroStoriesResponse {
        let sum = self.summary();
        if sum.total_turns == 0 {
            return HeroStoriesResponse {
                schema: TELEMETRY_SCHEMA_V2.to_string(),
                source: "empty".to_string(),
                total_turns_observed: 0,
                champion_turn: None,
                token_mill_turn: None,
                take_homes: Vec::new(),
                storage: sum.storage,
            };
        }

        let events = self
            .query(&TelemetryQuery {
                limit: Some(500),
                ..Default::default()
            })
            .map(|r| r.events)
            .unwrap_or_default();

        let champion = events
            .iter()
            .filter(|e| {
                e.execution.outcome == TurnOutcome::Completed
                    && !e.safety.cas_undo_invoked
                    && (!e.safety.ci_gate_ran || e.safety.ci_gate_passed)
            })
            .min_by_key(|e| (e.execution.duration_ms, e.tokens.prompt_tokens))
            .map(to_story_snapshot);

        let token_mill = events
            .iter()
            .filter(|e| champion.as_ref().is_none_or(|c| c.event_id != e.event_id))
            .max_by_key(|e| {
                let fail_boost: u64 = if e.execution.outcome != TurnOutcome::Completed
                    || e.safety.cas_undo_invoked
                    || (e.safety.ci_gate_ran && !e.safety.ci_gate_passed)
                {
                    1_000_000_000
                } else {
                    0
                };
                fail_boost.saturating_add(
                    e.tokens
                        .prompt_tokens
                        .saturating_add(e.tokens.completion_tokens),
                )
            })
            .map(to_story_snapshot);

        let take_homes = vec![
            PedagogicalTakeHome {
                id: "kv-cache-discipline".to_string(),
                pillar: "Prompt Cache Economics".to_string(),
                headline: format!(
                    "{:.0}% of prompt tokens reused from cache ({:.0}% stability).",
                    sum.kv_cache_hit_rate * 100.0,
                    sum.kv_prefix_stability_rate * 100.0
                ),
                evidence: format!(
                    "{} cached / {} prompt tokens across {} turns.",
                    sum.total_cached_prompt_tokens, sum.total_prompt_tokens, sum.total_turns
                ),
                rule: "Stable prompt caching saves more latency and budget over a multi-turn session than list price per million tokens.".to_string(),
            },
            PedagogicalTakeHome {
                id: "roundtrip-ergonomics".to_string(),
                pillar: "Execution Ergonomics".to_string(),
                headline: format!(
                    "{} redundant operations avoided ({:.0}% local hit rate).",
                    sum.total_subprocesses_avoided,
                    sum.roundtrip_cache_hit_rate * 100.0
                ),
                evidence: format!(
                    "{} duplicate reads deduplicated · {} stale-edit conflicts prevented.",
                    sum.total_coalesced_reads, sum.total_stale_file_saves
                ),
                rule: "Coding workflows feel fast when redundant lookups disappear and independent tool calls run in parallel.".to_string(),
            },
            PedagogicalTakeHome {
                id: "transactional-safety".to_string(),
                pillar: "Verified Shipping".to_string(),
                headline: format!(
                    "{} verified lines shipped with {} ms median checkpoint overhead.",
                    sum.total_verified_lines_changed, sum.cas_latency.p50_ms
                ),
                evidence: format!(
                    "{:.0}% sandboxed commands · {} verified files mutated.",
                    sum.sandboxed_command_rate * 100.0,
                    sum.total_verified_files_changed
                ),
                rule: "Fast, reversible checkpoints turn risky agent edits into confident, verifiable iteration.".to_string(),
            },
            PedagogicalTakeHome {
                id: "privacy-first-measurement".to_string(),
                pillar: "Privacy-First Telemetry".to_string(),
                headline: format!(
                    "{} verified turns measured with zero source code or prompts uploaded.",
                    sum.total_turns
                ),
                evidence: format!(
                    "100% structural metrics across {} completed turns and {} verified lines.",
                    sum.completed_turns, sum.total_verified_lines_changed
                ),
                rule: "The industry does not need invasive prompt logging to rank real engineering velocity.".to_string(),
            },
        ];

        HeroStoriesResponse {
            schema: TELEMETRY_SCHEMA_V2.to_string(),
            source: "live".to_string(),
            total_turns_observed: sum.total_turns,
            champion_turn: champion,
            token_mill_turn: token_mill,
            take_homes,
            storage: sum.storage,
        }
    }

    /// Computes chronological trend series, period-over-period movers, and automatic regression alerts.
    pub fn telemetry_trends(&self) -> TelemetryTrendsResponse {
        let mut events = self
            .query(&TelemetryQuery {
                limit: Some(2000),
                ..Default::default()
            })
            .map(|r| r.events)
            .unwrap_or_default();

        if events.is_empty() {
            return TelemetryTrendsResponse {
                schema: TELEMETRY_SCHEMA_V2.to_string(),
                source: "empty".to_string(),
                points: Vec::new(),
                movers: Vec::new(),
                alerts: Vec::new(),
            };
        }

        events.sort_by_key(|e| e.timestamp_ms);
        let min_ts = events.first().map(|e| e.timestamp_ms).unwrap_or(0);
        let max_ts = events.last().map(|e| e.timestamp_ms).unwrap_or(0);
        let span_ms = max_ts.saturating_sub(min_ts);
        // Bucket by day when span > 48h, else by hour.
        let bucket_ms: u64 = if span_ms > 48 * 3_600_000 {
            24 * 3_600_000
        } else {
            3_600_000
        };

        let mut by_bucket: BTreeMap<u64, Vec<&TelemetryEvent>> = BTreeMap::new();
        for ev in &events {
            let b = (ev.timestamp_ms / bucket_ms) * bucket_ms;
            by_bucket.entry(b).or_default().push(ev);
        }

        let mut points = Vec::with_capacity(by_bucket.len());
        for (b_start, slice) in by_bucket {
            let mut acc = ModelAccum::default();
            for ev in slice {
                let mut tmp = LiveTelemetryRollups::default();
                tmp.record(ev);
                for (_, m) in tmp.per_model {
                    merge_model_accum(&mut acc, &m);
                }
            }
            let entry = build_ranking_entry("fleet", "all", &acc);
            let secs = (b_start / 1000) as i64;
            let label = Utc
                .timestamp_opt(secs, 0)
                .single()
                .map(|dt| {
                    if bucket_ms >= 24 * 3_600_000 {
                        dt.format("%b %d").to_string()
                    } else {
                        dt.format("%H:00 UTC").to_string()
                    }
                })
                .unwrap_or_else(|| format!("{b_start}"));

            points.push(TrendPoint {
                label,
                bucket_start_ms: b_start,
                turns: acc.turns,
                verified_ship_rate: entry.verified_ship_rate,
                p50_ms: entry.turn_latency.p50_ms,
                kv_cache_hit_rate: entry.kv_cache_hit_rate,
                total_tokens: acc
                    .total_prompt_tokens
                    .saturating_add(acc.total_completion_tokens),
                zenith_velocity_score: entry.zenith_velocity_score,
            });
        }

        // Split each model's chronological history into prior half vs recent half to detect movers & regressions.
        let mut per_model_events: HashMap<(String, String), Vec<&TelemetryEvent>> = HashMap::new();
        for ev in &events {
            per_model_events
                .entry((ev.provider.clone(), ev.model.clone()))
                .or_default()
                .push(ev);
        }

        let mut movers = Vec::new();
        let mut alerts = Vec::new();

        for ((provider, model), list) in per_model_events {
            if list.len() < 4 {
                continue;
            }
            let mid = list.len() / 2;
            let mut prior_acc = ModelAccum::default();
            let mut recent_acc = ModelAccum::default();
            for ev in &list[..mid] {
                let mut tmp = LiveTelemetryRollups::default();
                tmp.record(ev);
                for (_, m) in tmp.per_model {
                    merge_model_accum(&mut prior_acc, &m);
                }
            }
            for ev in &list[mid..] {
                let mut tmp = LiveTelemetryRollups::default();
                tmp.record(ev);
                for (_, m) in tmp.per_model {
                    merge_model_accum(&mut recent_acc, &m);
                }
            }
            let prior = build_ranking_entry(&provider, &model, &prior_acc);
            let recent = build_ranking_entry(&provider, &model, &recent_acc);
            let score_delta = recent.zenith_velocity_score - prior.zenith_velocity_score;

            if prior.turn_latency.p50_ms > 0
                && recent.turn_latency.p50_ms as f64 > prior.turn_latency.p50_ms as f64 * 1.25
            {
                let pct = ((recent.turn_latency.p50_ms as f64 / prior.turn_latency.p50_ms as f64)
                    - 1.0)
                    * 100.0;
                alerts.push(TrendAlert {
                    kind: "latency_regression".to_string(),
                    severity: "warn".to_string(),
                    provider: provider.clone(),
                    model: model.clone(),
                    headline: format!("{model} median turn slowed +{pct:.0}%"),
                    detail: format!(
                        "p50 moved from {:.1}s to {:.1}s across recent turns.",
                        prior.turn_latency.p50_ms as f64 / 1000.0,
                        recent.turn_latency.p50_ms as f64 / 1000.0
                    ),
                });
            }
            if prior.kv_cache_hit_rate - recent.kv_cache_hit_rate >= 0.15 {
                let drop_pts = (prior.kv_cache_hit_rate - recent.kv_cache_hit_rate) * 100.0;
                alerts.push(TrendAlert {
                    kind: "cache_cliff".to_string(),
                    severity: "warn".to_string(),
                    provider: provider.clone(),
                    model: model.clone(),
                    headline: format!("{model} prompt cache dropped -{drop_pts:.0} pts"),
                    detail: format!(
                        "Cache reuse slid from {:.0}% to {:.0}%.",
                        prior.kv_cache_hit_rate * 100.0,
                        recent.kv_cache_hit_rate * 100.0
                    ),
                });
            }
            if score_delta >= 5.0 {
                alerts.push(TrendAlert {
                    kind: "velocity_breakout".to_string(),
                    severity: "positive".to_string(),
                    provider: provider.clone(),
                    model: model.clone(),
                    headline: format!("{model} velocity jumped +{score_delta:.1} pts"),
                    detail: format!(
                        "Verified ship rate reached {:.0}% at {:.1}s median.",
                        recent.verified_ship_rate * 100.0,
                        recent.turn_latency.p50_ms as f64 / 1000.0
                    ),
                });
            }

            movers.push(ModelTrendSummary {
                provider,
                model,
                recent_score: recent.zenith_velocity_score,
                prior_score: prior.zenith_velocity_score,
                score_delta,
                recent_p50_ms: recent.turn_latency.p50_ms,
                prior_p50_ms: prior.turn_latency.p50_ms,
                recent_ship_rate: recent.verified_ship_rate,
                prior_ship_rate: prior.verified_ship_rate,
            });
        }

        movers.sort_by(|a, b| b.score_delta.abs().total_cmp(&a.score_delta.abs()));

        TelemetryTrendsResponse {
            schema: TELEMETRY_SCHEMA_V2.to_string(),
            source: "live".to_string(),
            points,
            movers,
            alerts,
        }
    }

    /// Computes decision-maker run economics: effective cost per run, true cost per verified
    /// shipped run (exposing the failure waste tax), trend momentum, and org efficiency quadrants.
    pub fn org_economics(&self) -> OrgEconomicsResponse {
        let rankings = self.rankings();
        if rankings.is_empty() {
            return OrgEconomicsResponse {
                schema: TELEMETRY_SCHEMA_V2.to_string(),
                source: "empty".to_string(),
                models: Vec::new(),
            };
        }

        let trends = self.telemetry_trends();
        let mover_map: HashMap<(String, String), f64> = trends
            .movers
            .into_iter()
            .map(|m| ((m.provider, m.model), m.score_delta))
            .collect();

        let models = rankings
            .into_iter()
            .map(|r| {
                let metered_turns = r
                    .turns
                    .saturating_sub(r.local_no_bill_turns)
                    .saturating_sub(r.subscription_turns)
                    .saturating_sub(r.unknown_billing_turns);

                let billing_mode = if r.local_no_bill_turns == r.turns && r.turns > 0 {
                    "local_no_bill".to_string()
                } else if r.subscription_turns == r.turns && r.turns > 0 {
                    "subscription".to_string()
                } else if metered_turns > 0 && r.metered_usd_total > 0.0 {
                    "metered".to_string()
                } else {
                    "unknown".to_string()
                };

                let cost_per_run_usd = if billing_mode == "local_no_bill" {
                    Some(0.0)
                } else if metered_turns > 0 && r.metered_usd_total > 0.0 {
                    Some(r.metered_usd_total / metered_turns as f64)
                } else {
                    None
                };

                let cost_per_shipped_run_usd = cost_per_run_usd.map(|c| {
                    if c == 0.0 {
                        0.0
                    } else if r.verified_ship_rate > 0.05 {
                        c / r.verified_ship_rate
                    } else {
                        c * 20.0
                    }
                });

                let failure_waste_tax_pct = ((1.0 - r.verified_ship_rate).clamp(0.0, 1.0)) * 100.0;
                let trend_score_delta = mover_map
                    .get(&(r.provider.clone(), r.model.clone()))
                    .copied()
                    .unwrap_or(0.0);
                let trend_direction = if trend_score_delta >= 2.0 {
                    TrendDirection::Rising
                } else if trend_score_delta <= -2.0 {
                    TrendDirection::Cooling
                } else {
                    TrendDirection::Steady
                };

                let is_low_cost = cost_per_shipped_run_usd.is_none_or(|c| c <= 0.08);
                let efficiency_quadrant = if r.zenith_velocity_score >= 70.0 && is_low_cost {
                    EfficiencyQuadrant::EfficiencyLeader
                } else if r.zenith_velocity_score >= 70.0 {
                    EfficiencyQuadrant::PremiumPerformer
                } else if billing_mode == "local_no_bill"
                    || (is_low_cost && r.verified_ship_rate >= 0.70)
                {
                    EfficiencyQuadrant::LocalValue
                } else {
                    EfficiencyQuadrant::SpendTrap
                };

                let recommended_role = match efficiency_quadrant {
                    EfficiencyQuadrant::EfficiencyLeader => {
                        "Primary production driver — highest verified output per dollar".to_string()
                    }
                    EfficiencyQuadrant::PremiumPerformer => {
                        "Reserve for complex architecture & high-stakes refactors".to_string()
                    }
                    EfficiencyQuadrant::LocalValue => {
                        "High-volume local offload for tests, boilerplate & quick edits".to_string()
                    }
                    EfficiencyQuadrant::SpendTrap => {
                        "Audit & migrate off — retries and cache misses inflate true run cost"
                            .to_string()
                    }
                };

                ModelRunEconomics {
                    provider: r.provider,
                    model: r.model,
                    archetype: r.archetype,
                    billing_mode,
                    turns: r.turns,
                    zenith_velocity_score: r.zenith_velocity_score,
                    verified_ship_rate: r.verified_ship_rate,
                    p50_ms: r.turn_latency.p50_ms,
                    kv_cache_hit_rate: r.kv_cache_hit_rate,
                    cost_per_run_usd,
                    cost_per_shipped_run_usd,
                    failure_waste_tax_pct,
                    trend_score_delta,
                    trend_direction,
                    efficiency_quadrant,
                    recommended_role,
                }
            })
            .collect();

        OrgEconomicsResponse {
            schema: TELEMETRY_SCHEMA_V2.to_string(),
            source: "live".to_string(),
            models,
        }
    }
}

fn to_story_snapshot(ev: &TelemetryEvent) -> TurnStorySnapshot {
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

fn merge_model_accum(dst: &mut ModelAccum, src: &ModelAccum) {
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

fn build_ranking_entry(provider: &str, model: &str, m: &ModelAccum) -> ModelRankingEntry {
    let turn_lat = m.turn_latency.snapshot();
    let ttft_lat = m.ttft_latency.snapshot();
    let verified_ship_rate = ratio(m.verified_shipped_turns, m.turns);
    let ci_gate_pass_rate = (m.ci_gate_ran > 0).then(|| ratio(m.ci_gate_passed, m.ci_gate_ran));
    let kv_cache_hit_rate = ratio(m.total_cached_prompt_tokens, m.total_prompt_tokens);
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
    let metered_turns = m
        .turns
        .saturating_sub(m.local_no_bill_turns)
        .saturating_sub(m.subscription_turns)
        .saturating_sub(m.unknown_billing_turns);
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
        total_cached_prompt_tokens: m.total_cached_prompt_tokens,
        total_completion_tokens: m.total_completion_tokens,
        avg_total_tokens_per_turn,
        kv_cache_hit_rate,
        kv_prefix_stability_rate,
        verified_lines_changed: m.verified_lines_changed,
        tokens_per_verified_line,
        ergonomic_friction_per_100_turns: friction_per_100,
        metered_usd_total: m.metered_usd_total,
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
