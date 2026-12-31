// [LAYER: CORE]
//! Phase A & Phase B of `market_snapshot`: per-venue market rows, canonical model asset
//! consolidation, cross-provider arbitrage spreads, and Verified/Raw Token Cap ranking.

use std::collections::{BTreeMap, HashMap};

use crate::core::telemetry::market::helpers::{
    bucket_series_to_sparkline, classify_billing, fallback_pillar_sparkline, infer_quadrant,
    select_adaptive_chart_series, sparkline_tone,
};
use crate::core::telemetry::market::snapshot::aggregation::{
    exact_percentile_u64, SnapshotEventRollup,
};
use crate::domain::{
    canonical_model_display_name, canonical_model_slug, derive_model_ticker,
    global_ranking_provider_factory, normalize_canonical_model_key, CanonicalModelAsset,
    ConfidenceTier, ModelRankingEntry, ModelRunEconomics, ModelTrendSummary, ModelVenueMarket,
    ScoreBreakdown, VenueArbitrageSummary, WorkdayProjection,
};

pub(super) fn build_venue_markets(
    rankings: &[ModelRankingEntry],
    econ_map: &HashMap<(String, String), &ModelRunEconomics>,
    mover_map: &HashMap<(String, String), &ModelTrendSummary>,
    rollup: &SnapshotEventRollup,
) -> (Vec<ModelVenueMarket>, u64, u64) {
    let factory = global_ranking_provider_factory();
    let mut venues: Vec<ModelVenueMarket> = Vec::with_capacity(rankings.len());

    for entry in rankings {
        let resolved = factory.resolve_model(&entry.provider, &entry.model);
        let lookup_key = (
            entry.provider.to_ascii_lowercase(),
            entry.model.to_ascii_lowercase(),
        );
        let econ = econ_map.get(&lookup_key).copied();
        let mover = mover_map.get(&lookup_key).copied();

        let raw_token_volume = entry
            .total_prompt_tokens
            .saturating_add(entry.total_completion_tokens);
        let cached_prompt_tokens = entry.total_cached_prompt_tokens;
        let fresh_prompt_tokens = entry.total_uncached_prompt_tokens.max(
            entry
                .total_prompt_tokens
                .saturating_sub(cached_prompt_tokens),
        );
        let completion_tokens = entry.total_completion_tokens;
        let reasoning_tokens = entry.total_reasoning_tokens;

        let velocity_mult = 0.5 + 0.5 * (entry.zenith_velocity_score / 100.0).clamp(0.0, 1.0);
        let verified_token_cap =
            ((raw_token_volume as f64) * entry.verified_ship_rate.clamp(0.0, 1.0) * velocity_mult)
                .round()
                .max(0.0) as u64;

        let (billing_mode, billing_badge) = classify_billing(entry, econ);
        let unit_ship_cost_usd = econ.and_then(|e| e.cost_per_shipped_run_usd).or_else(|| {
            if entry.metered_usd_total > 0.0 && entry.metered_verified_shipped_turns > 0 {
                Some(entry.metered_usd_total / entry.metered_verified_shipped_turns as f64)
            } else if entry.metered_usd_total > 0.0 && entry.verified_shipped_turns > 0 {
                Some(entry.metered_usd_total / entry.verified_shipped_turns as f64)
            } else if entry.metered_usd_total > 0.0 && entry.metered_turns > 0 {
                Some(entry.metered_usd_total / entry.metered_turns as f64)
            } else {
                None
            }
        });
        let cost_per_run_usd = econ.and_then(|e| e.cost_per_run_usd).or_else(|| {
            let denom = if entry.metered_turns > 0 {
                entry.metered_turns
            } else {
                entry.turns
            };
            if entry.metered_usd_total > 0.0 && denom > 0 {
                Some(entry.metered_usd_total / denom as f64)
            } else {
                None
            }
        });
        let effective_cost_per_1m_tok_usd = if entry.metered_usd_total > 0.0 && raw_token_volume > 0
        {
            Some((entry.metered_usd_total / raw_token_volume as f64) * 1_000_000.0)
        } else {
            None
        };
        let failure_waste_tax_pct = econ.map(|e| e.failure_waste_tax_pct).or_else(|| {
            if entry.metered_usd_total > 0.0 {
                Some(
                    ((entry.metered_waste_usd_total / entry.metered_usd_total).clamp(0.0, 1.0))
                        * 100.0,
                )
            } else {
                None
            }
        });

        let momentum_delta = mover
            .map(|m| m.score_delta)
            .or_else(|| econ.map(|e| e.trend_score_delta))
            .or(entry.trend_score_delta)
            .unwrap_or(0.0);
        let latency_delta_pct = mover.and_then(|m| {
            if m.prior_p50_ms > 0 {
                Some(
                    ((m.recent_p50_ms as f64 - m.prior_p50_ms as f64) / m.prior_p50_ms as f64)
                        * 100.0,
                )
            } else {
                None
            }
        });

        let real_7d = rollup
            .venue_7d
            .get(&lookup_key)
            .map(|b| bucket_series_to_sparkline(b, 14))
            .unwrap_or_default();
        let real_24h = rollup
            .venue_24h
            .get(&lookup_key)
            .map(|b| bucket_series_to_sparkline(b, 24))
            .unwrap_or_default();

        let (sparkline_7d, sparkline_source) = if real_7d.len() >= 2 {
            (real_7d, "history_7d")
        } else if real_24h.len() >= 2 {
            (real_24h.clone(), "history_24h")
        } else if let Some(m) = mover {
            let d = m.recent_score - m.prior_score;
            (
                vec![
                    m.prior_score,
                    m.prior_score + d * 0.25,
                    m.prior_score + d * 0.6,
                    m.prior_score + d * 0.85,
                    m.recent_score,
                ]
                .into_iter()
                .map(|v| (v.clamp(0.0, 100.0) * 10.0).round() / 10.0)
                .collect(),
                "mover",
            )
        } else {
            (fallback_pillar_sparkline(entry), "pillar_profile")
        };

        let sparkline_24h = if real_24h.len() >= 2 {
            real_24h
        } else {
            sparkline_7d.clone()
        };

        let tone = sparkline_tone(
            momentum_delta,
            entry.verified_ship_rate,
            entry.zenith_velocity_score,
        );

        let display_name = if entry.model_display_name.is_empty() {
            resolved.model_display_name.clone()
        } else {
            entry.model_display_name.clone()
        };

        venues.push(ModelVenueMarket {
            key: format!("{}:{}", entry.provider, entry.model),
            canonical_slug: canonical_model_slug(&entry.model),
            provider: entry.provider.clone(),
            provider_display_name: if entry.provider_display_name.is_empty() {
                resolved.provider_display_name.clone()
            } else {
                entry.provider_display_name.clone()
            },
            provider_monogram: if entry.provider_monogram.is_empty() {
                resolved.provider_monogram.clone()
            } else {
                entry.provider_monogram.clone()
            },
            provider_color: if entry.provider_color.is_empty() {
                resolved.provider_color.clone()
            } else {
                entry.provider_color.clone()
            },
            provider_tier: resolved.provider_tier,
            wire_protocol: resolved.wire_protocol.as_str().to_string(),
            model: entry.model.clone(),
            display_name,
            ticker: derive_model_ticker(&entry.provider, &entry.model),
            model_role: if entry.model_role.is_empty() {
                resolved.model_role.clone()
            } else {
                entry.model_role.clone()
            },
            context_window_tokens: u64::from(resolved.context_window_tokens),
            is_local: resolved.is_local || billing_mode == "local_no_bill",
            rank_verified_cap: 1,
            rank_raw_cap: 1,
            cap_inversion_delta: 0,
            zenith_velocity_score: entry.zenith_velocity_score,
            verified_ship_rate: entry.verified_ship_rate,
            confidence_tier: entry.confidence_tier,
            sample_confidence: entry.sample_confidence,
            turns: entry.turns,
            completed_turns: entry.completed_turns,
            verified_shipped_turns: entry.verified_shipped_turns,
            verified_token_cap,
            verified_cap_share_pct: 0.0,
            raw_token_volume,
            raw_cap_share_pct: 0.0,
            fresh_prompt_tokens,
            cached_prompt_tokens,
            completion_tokens,
            reasoning_tokens,
            kv_cache_hit_rate: entry.kv_cache_hit_rate,
            exact_kv_cache_hit_rate: entry.exact_kv_cache_hit_rate,
            kv_prefix_stability_rate: entry.kv_prefix_stability_rate,
            exact_token_metering_rate: entry.exact_token_metering_rate,
            unit_ship_cost_usd,
            cost_per_run_usd,
            effective_cost_per_1m_tok_usd,
            failure_waste_tax_pct,
            metered_usd_total: entry.metered_usd_total,
            metered_waste_usd_total: entry.metered_waste_usd_total,
            billing_mode: billing_mode.to_string(),
            billing_badge: billing_badge.to_string(),
            efficiency_quadrant: infer_quadrant(entry, econ),
            p50_ms: entry.turn_latency.p50_ms,
            p95_ms: entry.turn_latency.p95_ms,
            ttft_p50_ms: entry.ttft_latency.p50_ms,
            tokens_per_verified_line: entry.tokens_per_verified_line,
            verified_lines_changed: entry.verified_lines_changed,
            momentum_delta,
            latency_delta_pct,
            sparkline_7d,
            sparkline_24h,
            sparkline_tone: tone.to_string(),
            sparkline_source: sparkline_source.to_string(),
            chart_series: select_adaptive_chart_series(
                rollup.venue_7d.get(&lookup_key),
                rollup.venue_24h.get(&lookup_key),
                rollup.venue_fine.get(&lookup_key),
            ),
            score_breakdown: entry.score_breakdown,
            workday_40_turns: entry.workday_40_turns,
            archetype: entry.archetype.clone(),
            dominant_bottleneck: entry.dominant_bottleneck,
            take_home: entry.take_home.clone(),
        });
    }

    let total_verified_token_cap: u64 = venues.iter().map(|v| v.verified_token_cap).sum();
    let total_raw_token_volume: u64 = venues.iter().map(|v| v.raw_token_volume).sum();

    // Assign 1-based Verified Cap & Raw Cap ranks to venues
    assign_venue_ranks(
        &mut venues,
        total_verified_token_cap,
        total_raw_token_volume,
    );

    (venues, total_verified_token_cap, total_raw_token_volume)
}

pub(super) fn build_canonical_assets(
    venues: &[ModelVenueMarket],
    rollup: &SnapshotEventRollup,
    total_verified_token_cap: u64,
    total_raw_token_volume: u64,
) -> Vec<CanonicalModelAsset> {
    let mut by_canonical: BTreeMap<String, Vec<ModelVenueMarket>> = BTreeMap::new();
    for v in venues {
        let key = normalize_canonical_model_key(&v.model);
        by_canonical.entry(key).or_default().push(v.clone());
    }

    let mut assets: Vec<CanonicalModelAsset> = Vec::with_capacity(by_canonical.len());
    for (canonical_key, mut group) in by_canonical {
        group.sort_by(|a, b| {
            b.verified_token_cap
                .cmp(&a.verified_token_cap)
                .then(b.turns.cmp(&a.turns))
        });
        let lead = group[0].clone();
        let turns: u64 = group.iter().map(|v| v.turns).sum();
        let completed_turns: u64 = group.iter().map(|v| v.completed_turns).sum();
        let verified_shipped_turns: u64 = group.iter().map(|v| v.verified_shipped_turns).sum();
        let verified_token_cap: u64 = group.iter().map(|v| v.verified_token_cap).sum();
        let raw_token_volume: u64 = group.iter().map(|v| v.raw_token_volume).sum();
        let fresh_prompt_tokens: u64 = group.iter().map(|v| v.fresh_prompt_tokens).sum();
        let cached_prompt_tokens: u64 = group.iter().map(|v| v.cached_prompt_tokens).sum();
        let completion_tokens: u64 = group.iter().map(|v| v.completion_tokens).sum();
        let reasoning_tokens: u64 = group.iter().map(|v| v.reasoning_tokens).sum();
        let verified_lines_changed: u64 = group.iter().map(|v| v.verified_lines_changed).sum();
        let asset_rm = rollup.asset_raw_metrics.get(&canonical_key);

        let total_prompt = fresh_prompt_tokens.saturating_add(cached_prompt_tokens);
        let kv_cache_hit_rate = if total_prompt > 0 {
            (cached_prompt_tokens as f64 / total_prompt as f64).clamp(0.0, 1.0)
        } else {
            lead.kv_cache_hit_rate
        };
        let exact_kv_cache_hit_rate = asset_rm
            .filter(|am| am.exact_prompt_tokens > 0)
            .map(|am| {
                (am.exact_cached_prompt_tokens.min(am.exact_prompt_tokens) as f64
                    / am.exact_prompt_tokens as f64)
                    .clamp(0.0, 1.0)
            })
            .or(lead.exact_kv_cache_hit_rate);
        let w_sum = turns.max(1) as f64;
        let zenith_velocity_score = group
            .iter()
            .map(|v| v.zenith_velocity_score * (v.turns as f64))
            .sum::<f64>()
            / w_sum;
        let verified_ship_rate = if turns > 0 {
            (verified_shipped_turns as f64 / turns as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let kv_prefix_stability_rate = group
            .iter()
            .map(|v| v.kv_prefix_stability_rate * (v.turns as f64))
            .sum::<f64>()
            / w_sum;
        let exact_token_metering_rate = group
            .iter()
            .map(|v| v.exact_token_metering_rate * (v.turns as f64))
            .sum::<f64>()
            / w_sum;
        let momentum_delta = group
            .iter()
            .map(|v| v.momentum_delta * (v.turns as f64))
            .sum::<f64>()
            / w_sum;
        // Exact empirical percentiles across all raw events belonging to this canonical asset
        // (eliminates statistically invalid weighted-median averaging and max-of-p95 inflation).
        let (p50_ms, p95_ms) = if let Some(am) = asset_rm.filter(|a| !a.durations_ms.is_empty()) {
            let mut sorted = am.durations_ms.clone();
            sorted.sort_unstable();
            (
                exact_percentile_u64(&sorted, 0.50),
                exact_percentile_u64(&sorted, 0.95),
            )
        } else {
            (lead.p50_ms, lead.p95_ms)
        };
        let ttft_p50_ms = if let Some(am) = asset_rm.filter(|a| !a.ttfts_ms.is_empty()) {
            let mut sorted = am.ttfts_ms.clone();
            sorted.sort_unstable();
            exact_percentile_u64(&sorted, 0.50)
        } else {
            lead.ttft_p50_ms
        };
        let asset_metered_usd_total: f64 = asset_rm
            .filter(|am| am.metered_usd > 0.0)
            .map(|am| am.metered_usd)
            .unwrap_or_else(|| group.iter().map(|v| v.metered_usd_total).sum());
        let asset_metered_waste_usd_total: f64 = asset_rm
            .filter(|am| am.metered_usd > 0.0)
            .map(|am| am.metered_waste_usd)
            .unwrap_or_else(|| group.iter().map(|v| v.metered_waste_usd_total).sum());
        let asset_effective_cost_per_1m_tok_usd = asset_rm
            .filter(|am| am.metered_usd > 0.0 && am.metered_raw_tokens > 0)
            .map(|am| (am.metered_usd / am.metered_raw_tokens as f64) * 1_000_000.0)
            .or(lead.effective_cost_per_1m_tok_usd);
        let asset_failure_waste_tax_pct = if asset_metered_usd_total > 0.0 {
            Some(
                ((asset_metered_waste_usd_total / asset_metered_usd_total).clamp(0.0, 1.0)) * 100.0,
            )
        } else {
            lead.failure_waste_tax_pct
        };

        // Cross-Provider Arbitrage & Spread summary
        let metered_costs: Vec<(&ModelVenueMarket, f64)> = group
            .iter()
            .filter_map(|v| v.unit_ship_cost_usd.filter(|c| *c > 0.0).map(|c| (v, c)))
            .collect();
        let cheapest_metered = metered_costs
            .iter()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .copied();
        let priciest_metered = metered_costs
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .copied();
        let cost_spread_pct = match (cheapest_metered, priciest_metered) {
            (Some((_, low)), Some((_, high))) if low > 0.0 && high > low => {
                Some(((high - low) / low) * 100.0)
            }
            _ => None,
        };

        let fastest_venue = group
            .iter()
            .filter(|v| v.p50_ms > 0)
            .min_by_key(|v| v.p50_ms);
        let slowest_venue = group
            .iter()
            .filter(|v| v.p50_ms > 0)
            .max_by_key(|v| v.p50_ms);
        let latency_spread_ratio = match (fastest_venue, slowest_venue) {
            (Some(f), Some(s)) if f.p50_ms > 0 && s.p50_ms > f.p50_ms => {
                Some(s.p50_ms as f64 / f.p50_ms as f64)
            }
            _ => None,
        };
        let best_cache_venue = group
            .iter()
            .max_by(|a, b| a.kv_cache_hit_rate.total_cmp(&b.kv_cache_hit_rate));

        let arbitrage = VenueArbitrageSummary {
            venue_count: group.len(),
            cheapest_provider: cheapest_metered
                .map(|(v, _)| v.provider_display_name.clone())
                .or_else(|| {
                    group
                        .iter()
                        .find(|v| v.is_local)
                        .map(|v| v.provider_display_name.clone())
                }),
            cheapest_ship_cost_usd: cheapest_metered.map(|(_, c)| c).or_else(|| {
                if group.iter().any(|v| v.is_local) {
                    Some(0.0)
                } else {
                    None
                }
            }),
            fastest_provider: fastest_venue.map(|v| v.provider_display_name.clone()),
            fastest_p50_ms: fastest_venue.map(|v| v.p50_ms).unwrap_or(p50_ms),
            best_cache_provider: best_cache_venue.map(|v| v.provider_display_name.clone()),
            best_cache_hit_rate: best_cache_venue
                .map(|v| v.kv_cache_hit_rate)
                .unwrap_or(kv_cache_hit_rate),
            cost_spread_pct,
            latency_spread_ratio,
        };

        let real_a7d = rollup
            .asset_7d
            .get(&canonical_key)
            .map(|b| bucket_series_to_sparkline(b, 14))
            .unwrap_or_default();
        let real_a24h = rollup
            .asset_24h
            .get(&canonical_key)
            .map(|b| bucket_series_to_sparkline(b, 24))
            .unwrap_or_default();
        let (sparkline_7d, sparkline_source) = if real_a7d.len() >= 2 {
            (real_a7d, "history_7d".to_string())
        } else if real_a24h.len() >= 2 {
            (real_a24h.clone(), "history_24h".to_string())
        } else {
            (lead.sparkline_7d.clone(), lead.sparkline_source.clone())
        };
        let sparkline_24h = if real_a24h.len() >= 2 {
            real_a24h
        } else {
            sparkline_7d.clone()
        };

        let tokens_per_verified_line = if verified_lines_changed > 0 {
            Some(raw_token_volume as f64 / verified_lines_changed as f64)
        } else {
            lead.tokens_per_verified_line
        };

        let display_name = canonical_model_display_name(&lead.display_name);
        let ticker = if group.len() > 1 {
            derive_model_ticker("canonical", &canonical_key)
        } else {
            lead.ticker.clone()
        };

        let confidence_tier = if turns >= 30 {
            ConfidenceTier::Established
        } else if turns >= 10 {
            ConfidenceTier::Emerging
        } else {
            ConfidenceTier::Preliminary
        };
        let sample_confidence = (turns as f64 / (turns as f64 + 12.0)).clamp(0.0, 1.0);

        let weighted_breakdown = ScoreBreakdown {
            verified_ship_pts: group
                .iter()
                .map(|v| v.score_breakdown.verified_ship_pts * v.turns as f64)
                .sum::<f64>()
                / w_sum,
            cache_discipline_pts: group
                .iter()
                .map(|v| v.score_breakdown.cache_discipline_pts * v.turns as f64)
                .sum::<f64>()
                / w_sum,
            responsiveness_pts: group
                .iter()
                .map(|v| v.score_breakdown.responsiveness_pts * v.turns as f64)
                .sum::<f64>()
                / w_sum,
            dag_parallelism_pts: group
                .iter()
                .map(|v| v.score_breakdown.dag_parallelism_pts * v.turns as f64)
                .sum::<f64>()
                / w_sum,
            low_friction_pts: group
                .iter()
                .map(|v| v.score_breakdown.low_friction_pts * v.turns as f64)
                .sum::<f64>()
                / w_sum,
            raw_score: zenith_velocity_score,
            confidence_adjusted_score: zenith_velocity_score,
        };

        let workday_40_turns = WorkdayProjection {
            turns_per_day: 40,
            total_wait_minutes: group
                .iter()
                .map(|v| v.workday_40_turns.total_wait_minutes * v.turns as f64)
                .sum::<f64>()
                / w_sum,
            expected_shipped_turns: (verified_ship_rate * 40.0).round().max(0.0) as u32,
            expected_interruptions: (group
                .iter()
                .map(|v| (v.workday_40_turns.expected_interruptions as f64) * v.turns as f64)
                .sum::<f64>()
                / w_sum)
                .round()
                .max(0.0) as u32,
            estimated_daily_usd: cheapest_metered.map(|(_, c)| c * 40.0),
        };

        let tone = sparkline_tone(momentum_delta, verified_ship_rate, zenith_velocity_score);

        assets.push(CanonicalModelAsset {
            slug: canonical_key.clone(),
            canonical_model_id: canonical_key.clone(),
            display_name,
            ticker,
            model_role: lead.model_role.clone(),
            context_window_tokens: group
                .iter()
                .map(|v| v.context_window_tokens)
                .max()
                .unwrap_or(lead.context_window_tokens),
            primary_provider: lead.provider.clone(),
            primary_provider_display_name: lead.provider_display_name.clone(),
            primary_provider_monogram: lead.provider_monogram.clone(),
            primary_provider_color: lead.provider_color.clone(),
            primary_provider_tier: lead.provider_tier,
            is_local: group.iter().all(|v| v.is_local),
            rank_verified_cap: 1,
            rank_raw_cap: 1,
            cap_inversion_delta: 0,
            venue_count: group.len(),
            zenith_velocity_score,
            verified_ship_rate,
            confidence_tier,
            sample_confidence,
            turns,
            completed_turns,
            verified_shipped_turns,
            verified_token_cap,
            verified_cap_share_pct: if total_verified_token_cap > 0 {
                (verified_token_cap as f64 / total_verified_token_cap as f64) * 100.0
            } else {
                0.0
            },
            raw_token_volume,
            raw_cap_share_pct: if total_raw_token_volume > 0 {
                (raw_token_volume as f64 / total_raw_token_volume as f64) * 100.0
            } else {
                0.0
            },
            fresh_prompt_tokens,
            cached_prompt_tokens,
            completion_tokens,
            reasoning_tokens,
            kv_cache_hit_rate,
            exact_kv_cache_hit_rate,
            kv_prefix_stability_rate,
            exact_token_metering_rate,
            best_unit_ship_cost_usd: arbitrage.cheapest_ship_cost_usd,
            effective_cost_per_1m_tok_usd: asset_effective_cost_per_1m_tok_usd,
            failure_waste_tax_pct: asset_failure_waste_tax_pct,
            metered_usd_total: asset_metered_usd_total,
            metered_waste_usd_total: asset_metered_waste_usd_total,
            billing_mode: lead.billing_mode.clone(),
            billing_badge: if group.len() > 1 {
                format!("{} Venues", group.len())
            } else {
                lead.billing_badge.clone()
            },
            efficiency_quadrant: lead.efficiency_quadrant,
            p50_ms,
            p95_ms,
            ttft_p50_ms,
            tokens_per_verified_line,
            verified_lines_changed,
            momentum_delta,
            sparkline_7d,
            sparkline_24h,
            sparkline_tone: tone.to_string(),
            sparkline_source,
            chart_series: select_adaptive_chart_series(
                rollup.asset_7d.get(&canonical_key),
                rollup.asset_24h.get(&canonical_key),
                rollup.asset_fine.get(&canonical_key),
            ),
            first_seen_at_ms: rollup
                .asset_seen_bounds
                .get(&canonical_key)
                .map(|(f, _)| *f),
            last_seen_at_ms: rollup
                .asset_seen_bounds
                .get(&canonical_key)
                .map(|(_, l)| *l),
            score_breakdown: weighted_breakdown,
            workday_40_turns,
            archetype: lead.archetype.clone(),
            dominant_bottleneck: lead.dominant_bottleneck,
            take_home: lead.take_home.clone(),
            arbitrage,
            venues: group,
        });
    }

    assign_asset_ranks(&mut assets);
    assets
}

fn assign_venue_ranks(
    venues: &mut [ModelVenueMarket],
    total_verified_cap: u64,
    total_raw_volume: u64,
) {
    let mut by_ver: Vec<(usize, u64, f64, u64)> = venues
        .iter()
        .enumerate()
        .map(|(i, v)| (i, v.verified_token_cap, v.zenith_velocity_score, v.turns))
        .collect();
    by_ver.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then(b.2.total_cmp(&a.2))
            .then(b.3.cmp(&a.3))
            .then(a.0.cmp(&b.0))
    });
    for (r, (idx, _, _, _)) in by_ver.into_iter().enumerate() {
        venues[idx].rank_verified_cap = r + 1;
    }

    let mut by_raw: Vec<(usize, u64, u64)> = venues
        .iter()
        .enumerate()
        .map(|(i, v)| (i, v.raw_token_volume, v.turns))
        .collect();
    by_raw.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then(a.0.cmp(&b.0)));
    for (r, (idx, _, _)) in by_raw.into_iter().enumerate() {
        venues[idx].rank_raw_cap = r + 1;
    }

    for v in venues.iter_mut() {
        v.cap_inversion_delta = v.rank_raw_cap as i32 - v.rank_verified_cap as i32;
        v.verified_cap_share_pct = if total_verified_cap > 0 {
            (v.verified_token_cap as f64 / total_verified_cap as f64) * 100.0
        } else {
            0.0
        };
        v.raw_cap_share_pct = if total_raw_volume > 0 {
            (v.raw_token_volume as f64 / total_raw_volume as f64) * 100.0
        } else {
            0.0
        };
    }

    venues.sort_by_key(|v| v.rank_verified_cap);
}

fn assign_asset_ranks(assets: &mut [CanonicalModelAsset]) {
    let mut by_ver: Vec<(usize, u64, f64, u64)> = assets
        .iter()
        .enumerate()
        .map(|(i, a)| (i, a.verified_token_cap, a.zenith_velocity_score, a.turns))
        .collect();
    by_ver.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then(b.2.total_cmp(&a.2))
            .then(b.3.cmp(&a.3))
            .then(a.0.cmp(&b.0))
    });
    for (r, (idx, _, _, _)) in by_ver.into_iter().enumerate() {
        assets[idx].rank_verified_cap = r + 1;
    }

    let mut by_raw: Vec<(usize, u64, u64)> = assets
        .iter()
        .enumerate()
        .map(|(i, a)| (i, a.raw_token_volume, a.turns))
        .collect();
    by_raw.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then(a.0.cmp(&b.0)));
    for (r, (idx, _, _)) in by_raw.into_iter().enumerate() {
        assets[idx].rank_raw_cap = r + 1;
    }

    for a in assets.iter_mut() {
        a.cap_inversion_delta = a.rank_raw_cap as i32 - a.rank_verified_cap as i32;
    }

    assets.sort_by_key(|a| a.rank_verified_cap);
}
