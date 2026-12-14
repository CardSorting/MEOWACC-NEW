// [LAYER: CORE]
//! Multi-lens 6-pillar ranking engine, hero stories, trend analysis & org economics.

mod curated_views;
mod scoring;

use std::collections::{BTreeMap, HashMap};

use chrono::{TimeZone, Utc};

use self::scoring::{build_ranking_entry, merge_model_accum, to_story_snapshot};
use crate::core::telemetry::kernel::{LiveTelemetryRollups, ModelAccum, TelemetryKernel};
use crate::domain::{
    EfficiencyQuadrant, HeroStoriesResponse, ModelRankingEntry, ModelRunEconomics,
    ModelTrendSummary, OrgEconomicsResponse, PedagogicalTakeHome, RankingSortBy, RankingWindow,
    RankingsQuery, TelemetryEvent, TelemetryTrendsResponse, TrendAlert, TrendDirection, TrendPoint,
    TurnOutcome, TELEMETRY_SCHEMA_V2,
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
                let mut rollups = LiveTelemetryRollups::default();
                if let Ok(events) = self.merged_events_since(from_ms) {
                    for ev in events {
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
                        rollups.record(&ev);
                    }
                }
                Some(rollups.per_model)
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

        // Populate market-share denominators (Verified Shipped Share vs Raw Token Share).
        let total_fleet_shipped: f64 = entries
            .iter()
            .map(|e| e.verified_ship_rate * (e.turns as f64))
            .sum();
        let total_fleet_tokens: u64 = entries
            .iter()
            .map(|e| {
                e.total_prompt_tokens
                    .saturating_add(e.total_completion_tokens)
            })
            .sum();
        for e in &mut entries {
            let model_shipped = e.verified_ship_rate * (e.turns as f64);
            e.verified_ship_share = if total_fleet_shipped > 0.0 {
                (model_shipped / total_fleet_shipped).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let model_tokens = e
                .total_prompt_tokens
                .saturating_add(e.total_completion_tokens);
            e.raw_token_share = if total_fleet_tokens > 0 {
                (model_tokens as f64 / total_fleet_tokens as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
        }

        // Attach period-over-period velocity score deltas so every model row & Trending lens have momentum.
        let trends_for_delta = self.telemetry_trends();
        let delta_map: HashMap<(String, String), f64> = trends_for_delta
            .movers
            .into_iter()
            .map(|m| ((m.provider, m.model), m.score_delta))
            .collect();
        for e in &mut entries {
            e.trend_score_delta = delta_map
                .get(&(e.provider.clone(), e.model.clone()))
                .copied();
        }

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
            RankingSortBy::Trending => entries.sort_by(|a, b| {
                let da = a.trend_score_delta.unwrap_or(0.0);
                let db = b.trend_score_delta.unwrap_or(0.0);
                db.total_cmp(&da).then(a.rank_zenith.cmp(&b.rank_zenith))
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

        let events = self.merged_events_since(None).unwrap_or_default();

        // Prefer a verified turn that actually shipped file changes and non-zero tokens for the Hero Champion.
        let champion = events
            .iter()
            .filter(|e| {
                e.execution.outcome == TurnOutcome::Completed
                    && !e.safety.cas_undo_invoked
                    && (!e.safety.ci_gate_ran || e.safety.ci_gate_passed)
                    && e.safety.files_changed_count > 0
                    && e.tokens.prompt_tokens > 0
            })
            .min_by_key(|e| (e.execution.duration_ms, e.tokens.prompt_tokens))
            .or_else(|| {
                events
                    .iter()
                    .filter(|e| {
                        e.execution.outcome == TurnOutcome::Completed
                            && !e.safety.cas_undo_invoked
                            && (!e.safety.ci_gate_ran || e.safety.ci_gate_passed)
                            && e.tokens.prompt_tokens > 0
                    })
                    .min_by_key(|e| (e.execution.duration_ms, e.tokens.prompt_tokens))
            })
            .or_else(|| {
                events
                    .iter()
                    .filter(|e| {
                        e.execution.outcome == TurnOutcome::Completed
                            && !e.safety.cas_undo_invoked
                            && (!e.safety.ci_gate_ran || e.safety.ci_gate_passed)
                    })
                    .min_by_key(|e| (e.execution.duration_ms, e.tokens.prompt_tokens))
            })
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
        self.telemetry_trends_for_window(RankingWindow::All)
    }

    /// Computes window-isolated chronological trend series, movers, and regression alerts.
    pub fn telemetry_trends_for_window(&self, window: RankingWindow) -> TelemetryTrendsResponse {
        let now_ms = Utc::now().timestamp_millis().max(0) as u64;
        let from_ms = window.duration_ms().map(|d| now_ms.saturating_sub(d));
        let mut events = self.merged_events_since(from_ms).unwrap_or_default();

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
            let mut bucket_rollups = LiveTelemetryRollups::default();
            for ev in slice {
                bucket_rollups.record(ev);
            }
            let mut acc = ModelAccum::default();
            for (_, m) in bucket_rollups.per_model {
                merge_model_accum(&mut acc, &m);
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
            let mut prior_rollups = LiveTelemetryRollups::default();
            let mut recent_rollups = LiveTelemetryRollups::default();
            for ev in &list[..mid] {
                prior_rollups.record(ev);
            }
            for ev in &list[mid..] {
                recent_rollups.record(ev);
            }
            let mut prior_acc = ModelAccum::default();
            for (_, m) in prior_rollups.per_model {
                merge_model_accum(&mut prior_acc, &m);
            }
            let mut recent_acc = ModelAccum::default();
            for (_, m) in recent_rollups.per_model {
                merge_model_accum(&mut recent_acc, &m);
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
        self.org_economics_for_window(RankingWindow::All)
    }

    /// Computes window-isolated run economics so `24h`/`7d`/`30d` snapshots never leak all-time costs.
    pub fn org_economics_for_window(&self, window: RankingWindow) -> OrgEconomicsResponse {
        let rankings = self.rankings_with_query(&RankingsQuery {
            window,
            ..Default::default()
        });
        if rankings.is_empty() {
            return OrgEconomicsResponse {
                schema: TELEMETRY_SCHEMA_V2.to_string(),
                source: "empty".to_string(),
                models: Vec::new(),
            };
        }

        let trends = self.telemetry_trends_for_window(window);
        let mover_map: HashMap<(String, String), f64> = trends
            .movers
            .into_iter()
            .map(|m| ((m.provider, m.model), m.score_delta))
            .collect();

        let models = rankings
            .into_iter()
            .map(|r| {
                let metered_turns = if r.metered_turns > 0 {
                    r.metered_turns
                } else {
                    r.turns
                        .saturating_sub(r.local_no_bill_turns)
                        .saturating_sub(r.subscription_turns)
                        .saturating_sub(r.unknown_billing_turns)
                };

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

                let cost_per_shipped_run_usd = if billing_mode == "local_no_bill" {
                    Some(0.0)
                } else if r.metered_usd_total > 0.0 && r.metered_verified_shipped_turns > 0 {
                    // Exact observed total metered spend divided by exact metered verified ships.
                    Some(r.metered_usd_total / r.metered_verified_shipped_turns as f64)
                } else {
                    cost_per_run_usd.map(|c| {
                        if c == 0.0 {
                            0.0
                        } else if r.verified_ship_rate > 0.05 {
                            c / r.verified_ship_rate
                        } else {
                            c * 20.0
                        }
                    })
                };

                // When metered spend is observed, report the exact share of USD burned on non-shipped
                // turns instead of assuming zero-token pre-inference failures cost the same as ships.
                let failure_waste_tax_pct = if r.metered_usd_total > 0.0 {
                    ((r.metered_waste_usd_total / r.metered_usd_total).clamp(0.0, 1.0)) * 100.0
                } else {
                    ((1.0 - r.verified_ship_rate).clamp(0.0, 1.0)) * 100.0
                };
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
