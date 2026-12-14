// [LAYER: CORE]
//! Unified `market_snapshot` engine: venues, canonical model consolidation, cross-provider arbitrage & exchanges.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::Utc;

use crate::core::telemetry::kernel::{CachedMarketSnapshot, TelemetryKernel};
use crate::core::telemetry::market::categories::build_market_categories;
use crate::core::telemetry::market::harnesses::build_market_harnesses;
use crate::core::telemetry::market::{
    bucket_series_to_sparkline, classify_billing, compute_sentiment, fallback_pillar_sparkline,
    infer_quadrant, select_adaptive_chart_series, sparkline_tone, BucketAccum,
};
use crate::domain::{
    canonical_model_display_name, canonical_model_slug, derive_model_ticker,
    global_ranking_harness_factory, global_ranking_provider_factory, normalize_canonical_model_key,
    BillingKind, CanonicalModelAsset, ConfidenceTier, EfficiencyQuadrant, MarketChartPoint,
    MarketDominanceSlice, MarketGlobalPulse, MarketSnapshotResponse, ModelRunEconomics,
    ModelTrendSummary, ModelVenueMarket, ProviderExchangeEntry, RankingWindow, RankingsQuery,
    ScoreBreakdown, SeasonIndex, TurnOutcome, VelocitySentimentIndex, VenueArbitrageSummary,
    WorkdayProjection, MARKET_SNAPSHOT_SCHEMA_V1,
};

#[derive(Default)]
struct AssetEventMetrics {
    durations_ms: Vec<u64>,
    ttfts_ms: Vec<u64>,
    exact_prompt_tokens: u64,
    exact_cached_prompt_tokens: u64,
    metered_usd: f64,
    metered_waste_usd: f64,
    metered_raw_tokens: u64,
}

#[derive(Default)]
struct ProviderEventMetrics {
    durations_ms: Vec<u64>,
    ttfts_ms: Vec<u64>,
    prompt_tokens: u64,
    cached_prompt_tokens: u64,
    metered_usd: f64,
    metered_waste_usd: f64,
}

#[derive(Default)]
struct WindowEventMetrics {
    turns: u64,
    raw_completed_turns: u64,
    verified_shipped_turns: u64,
    verified_lines: u64,
    prompt_tokens: u64,
    cached_prompt_tokens: u64,
    completion_tokens: u64,
    reasoning_tokens: u64,
    exact_token_turns: u64,
    exact_prompt_tokens: u64,
    exact_cached_prompt_tokens: u64,
    exact_completion_tokens: u64,
    durations_ms: Vec<u64>,
    metered_usd: f64,
    waste_usd: f64,
    cloud_ships: u64,
    subscription_ships: u64,
    local_ships: u64,
    last_event_at_ms: Option<u64>,
    observed_harnesses: BTreeSet<String>,
    native_heav3ns_turns: u64,
}

fn exact_percentile_u64(sorted: &[u64], pct: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = (((sorted.len().saturating_sub(1)) as f64) * pct.clamp(0.0, 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

impl TelemetryKernel {
    /// Builds the authoritative CoinMarketCap-style `meowacc.market/v1` snapshot uniting
    /// canonical model assets, cross-provider execution venues, arbitrage spreads, real bucketed
    /// sparklines, and all 65+ Factory provider exchanges.
    pub fn market_snapshot(&self, window: RankingWindow) -> MarketSnapshotResponse {
        let now_ms = Utc::now().timestamp_millis().max(0) as u64;
        let schedule = self.schedule_metadata();
        let current_mutation_seq = self.mutation_seq();
        {
            let cache = self.market_cache.read();
            if let Some(hit) = cache.get(&window) {
                let state_unchanged = hit.revision == schedule.revision
                    && hit.observed_turns == schedule.observed_turns
                    && hit.last_ingest_at_ms == schedule.last_ingest_at_ms
                    && hit.mutation_seq == current_mutation_seq;
                let window_fresh = window == RankingWindow::All
                    || now_ms.saturating_sub(hit.computed_at_ms) < 60_000;
                if state_unchanged && window_fresh {
                    let mut cloned = hit.snapshot.clone();
                    cloned.schedule = schedule;
                    return cloned;
                }
            }
        }

        let factory = global_ranking_provider_factory();
        let harness_factory = global_ranking_harness_factory();
        let org_econ = self.org_economics_for_window(window);
        let trends = self.telemetry_trends_for_window(window);

        let rankings = self.rankings_with_query(&RankingsQuery {
            window,
            ..Default::default()
        });

        let econ_map: HashMap<(String, String), &ModelRunEconomics> = org_econ
            .models
            .iter()
            .map(|e| {
                (
                    (
                        e.provider.to_ascii_lowercase(),
                        e.model.to_ascii_lowercase(),
                    ),
                    e,
                )
            })
            .collect();
        let mover_map: HashMap<(String, String), &ModelTrendSummary> = trends
            .movers
            .iter()
            .map(|m| {
                (
                    (
                        m.provider.to_ascii_lowercase(),
                        m.model.to_ascii_lowercase(),
                    ),
                    m,
                )
            })
            .collect();

        // Single-pass unclamped time-series bucketing for true per-venue, per-asset, per-provider,
        // and global interactive charts (`MarketChartPoint`) + sparklines.
        let from_ms = window.duration_ms().map(|d| now_ms.saturating_sub(d));
        let all_events = self.merged_events_since(from_ms).unwrap_or_default();
        let cutoff_24h = now_ms.saturating_sub(24 * 3_600_000);
        let cutoff_7d = now_ms.saturating_sub(7 * 24 * 3_600_000);

        let mut global_day: BTreeMap<u64, BucketAccum> = BTreeMap::new();
        let mut global_hour: BTreeMap<u64, BucketAccum> = BTreeMap::new();
        let mut global_fine: BTreeMap<u64, BucketAccum> = BTreeMap::new();
        let mut venue_7d: HashMap<(String, String), BTreeMap<u64, BucketAccum>> = HashMap::new();
        let mut venue_24h: HashMap<(String, String), BTreeMap<u64, BucketAccum>> = HashMap::new();
        let mut venue_fine: HashMap<(String, String), BTreeMap<u64, BucketAccum>> = HashMap::new();
        let mut asset_7d: HashMap<String, BTreeMap<u64, BucketAccum>> = HashMap::new();
        let mut asset_24h: HashMap<String, BTreeMap<u64, BucketAccum>> = HashMap::new();
        let mut asset_fine: HashMap<String, BTreeMap<u64, BucketAccum>> = HashMap::new();
        let mut prov_7d: HashMap<String, BTreeMap<u64, BucketAccum>> = HashMap::new();
        let mut prov_24h: HashMap<String, BTreeMap<u64, BucketAccum>> = HashMap::new();
        let mut prov_fine: HashMap<String, BTreeMap<u64, BucketAccum>> = HashMap::new();
        let mut asset_seen_bounds: HashMap<String, (u64, u64)> = HashMap::new();
        let mut asset_raw_metrics: HashMap<String, AssetEventMetrics> = HashMap::new();
        let mut prov_raw_metrics: HashMap<String, ProviderEventMetrics> = HashMap::new();
        let mut win_metrics = WindowEventMetrics::default();

        for ev in &all_events {
            let norm_p = factory.normalize_provider_id(&ev.provider);
            let norm_m = factory.resolve_model(&norm_p, &ev.model).model_id;
            let vkey = (norm_p.to_ascii_lowercase(), norm_m.to_ascii_lowercase());
            let cslug = canonical_model_slug(&norm_m);
            let norm_h = harness_factory.normalize_harness_id(&ev.harness);

            let ci_ok = !ev.safety.ci_gate_ran || ev.safety.ci_gate_passed;
            let verified_shipped = ev.execution.outcome == TurnOutcome::Completed
                && !ev.safety.cas_undo_invoked
                && ci_ok;
            let cached_clamped = ev.tokens.cached_prompt_tokens.min(ev.tokens.prompt_tokens);
            let raw_tok = ev
                .tokens
                .prompt_tokens
                .saturating_add(ev.tokens.completion_tokens);

            win_metrics.turns += 1;
            if ev.execution.outcome == TurnOutcome::Completed {
                win_metrics.raw_completed_turns += 1;
            }
            win_metrics.observed_harnesses.insert(norm_h.clone());
            if norm_h == "meowacc" {
                win_metrics.native_heav3ns_turns += 1;
            }
            win_metrics.last_event_at_ms = Some(
                win_metrics
                    .last_event_at_ms
                    .map_or(ev.timestamp_ms, |prev| prev.max(ev.timestamp_ms)),
            );
            win_metrics.prompt_tokens = win_metrics
                .prompt_tokens
                .saturating_add(ev.tokens.prompt_tokens);
            win_metrics.cached_prompt_tokens = win_metrics
                .cached_prompt_tokens
                .saturating_add(cached_clamped);
            win_metrics.completion_tokens = win_metrics
                .completion_tokens
                .saturating_add(ev.tokens.completion_tokens);
            win_metrics.reasoning_tokens = win_metrics
                .reasoning_tokens
                .saturating_add(ev.tokens.reasoning_tokens);
            if ev.tokens.tokens_exact {
                win_metrics.exact_token_turns += 1;
                win_metrics.exact_prompt_tokens = win_metrics
                    .exact_prompt_tokens
                    .saturating_add(ev.tokens.prompt_tokens);
                win_metrics.exact_cached_prompt_tokens = win_metrics
                    .exact_cached_prompt_tokens
                    .saturating_add(cached_clamped);
                win_metrics.exact_completion_tokens = win_metrics
                    .exact_completion_tokens
                    .saturating_add(ev.tokens.completion_tokens);
            }
            win_metrics.durations_ms.push(ev.execution.duration_ms);
            if verified_shipped {
                win_metrics.verified_shipped_turns += 1;
                win_metrics.verified_lines = win_metrics.verified_lines.saturating_add(
                    (ev.safety.lines_added as u64).saturating_add(ev.safety.lines_removed as u64),
                );
                match ev.tokens.billing_kind {
                    BillingKind::Metered => win_metrics.cloud_ships += 1,
                    BillingKind::Subscription => win_metrics.subscription_ships += 1,
                    BillingKind::LocalNoBill => win_metrics.local_ships += 1,
                    BillingKind::Unknown => {}
                }
            }
            let metered_usd = if ev.tokens.billing_kind == BillingKind::Metered {
                ev.tokens
                    .estimated_usd
                    .filter(|u| u.is_finite() && *u > 0.0)
                    .unwrap_or(0.0)
            } else {
                0.0
            };
            if metered_usd > 0.0 {
                win_metrics.metered_usd += metered_usd;
                if !verified_shipped {
                    win_metrics.waste_usd += metered_usd;
                }
            }

            let am = asset_raw_metrics.entry(cslug.clone()).or_default();
            am.durations_ms.push(ev.execution.duration_ms);
            if let Some(ttft) = ev.execution.ttft_ms {
                if ttft > 0 {
                    am.ttfts_ms.push(ttft);
                }
            }
            if ev.tokens.tokens_exact {
                am.exact_prompt_tokens = am
                    .exact_prompt_tokens
                    .saturating_add(ev.tokens.prompt_tokens);
                am.exact_cached_prompt_tokens =
                    am.exact_cached_prompt_tokens.saturating_add(cached_clamped);
            }
            if metered_usd > 0.0 {
                am.metered_usd += metered_usd;
                am.metered_raw_tokens = am.metered_raw_tokens.saturating_add(raw_tok);
                if !verified_shipped {
                    am.metered_waste_usd += metered_usd;
                }
            }

            let pm = prov_raw_metrics.entry(norm_p.clone()).or_default();
            pm.durations_ms.push(ev.execution.duration_ms);
            if let Some(ttft) = ev.execution.ttft_ms {
                if ttft > 0 {
                    pm.ttfts_ms.push(ttft);
                }
            }
            pm.prompt_tokens = pm.prompt_tokens.saturating_add(ev.tokens.prompt_tokens);
            pm.cached_prompt_tokens = pm.cached_prompt_tokens.saturating_add(cached_clamped);
            if metered_usd > 0.0 {
                pm.metered_usd += metered_usd;
                if !verified_shipped {
                    pm.metered_waste_usd += metered_usd;
                }
            }

            let day_bucket = (ev.timestamp_ms / (24 * 3_600_000)) * (24 * 3_600_000);
            let hour_bucket = (ev.timestamp_ms / 3_600_000) * 3_600_000;
            let fine_bucket = (ev.timestamp_ms / 600_000) * 600_000;

            asset_seen_bounds
                .entry(cslug.clone())
                .and_modify(|(first, last)| {
                    if ev.timestamp_ms < *first {
                        *first = ev.timestamp_ms;
                    }
                    if ev.timestamp_ms > *last {
                        *last = ev.timestamp_ms;
                    }
                })
                .or_insert((ev.timestamp_ms, ev.timestamp_ms));

            global_day.entry(day_bucket).or_default().record(ev);
            global_hour.entry(hour_bucket).or_default().record(ev);
            global_fine.entry(fine_bucket).or_default().record(ev);

            if ev.timestamp_ms >= cutoff_7d || window == RankingWindow::All {
                venue_7d
                    .entry(vkey.clone())
                    .or_default()
                    .entry(day_bucket)
                    .or_default()
                    .record(ev);
                asset_7d
                    .entry(cslug.clone())
                    .or_default()
                    .entry(day_bucket)
                    .or_default()
                    .record(ev);
                prov_7d
                    .entry(norm_p.clone())
                    .or_default()
                    .entry(day_bucket)
                    .or_default()
                    .record(ev);
            }
            if ev.timestamp_ms >= cutoff_24h || all_events.len() <= 200 {
                venue_24h
                    .entry(vkey.clone())
                    .or_default()
                    .entry(hour_bucket)
                    .or_default()
                    .record(ev);
                asset_24h
                    .entry(cslug.clone())
                    .or_default()
                    .entry(hour_bucket)
                    .or_default()
                    .record(ev);
                prov_24h
                    .entry(norm_p.clone())
                    .or_default()
                    .entry(hour_bucket)
                    .or_default()
                    .record(ev);
            }
            venue_fine
                .entry(vkey)
                .or_default()
                .entry(fine_bucket)
                .or_default()
                .record(ev);
            asset_fine
                .entry(cslug)
                .or_default()
                .entry(fine_bucket)
                .or_default()
                .record(ev);
            prov_fine
                .entry(norm_p)
                .or_default()
                .entry(fine_bucket)
                .or_default()
                .record(ev);
        }

        // Phase A: Build every ModelVenueMarket row
        let mut venues: Vec<ModelVenueMarket> = Vec::with_capacity(rankings.len());
        for entry in &rankings {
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
            let verified_token_cap = ((raw_token_volume as f64)
                * entry.verified_ship_rate.clamp(0.0, 1.0)
                * velocity_mult)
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
            let effective_cost_per_1m_tok_usd =
                if entry.metered_usd_total > 0.0 && raw_token_volume > 0 {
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

            let real_7d = venue_7d
                .get(&lookup_key)
                .map(|b| bucket_series_to_sparkline(b, 14))
                .unwrap_or_default();
            let real_24h = venue_24h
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
                    venue_7d.get(&lookup_key),
                    venue_24h.get(&lookup_key),
                    venue_fine.get(&lookup_key),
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

        // Phase B: Consolidate venues into Canonical Model Assets (CMC Currencies) with Cross-Provider Arbitrage
        let mut by_canonical: BTreeMap<String, Vec<ModelVenueMarket>> = BTreeMap::new();
        for v in &venues {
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
            let asset_rm = asset_raw_metrics.get(&canonical_key);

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
            let (p50_ms, p95_ms) = if let Some(am) = asset_rm.filter(|a| !a.durations_ms.is_empty())
            {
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
                    ((asset_metered_waste_usd_total / asset_metered_usd_total).clamp(0.0, 1.0))
                        * 100.0,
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

            let real_a7d = asset_7d
                .get(&canonical_key)
                .map(|b| bucket_series_to_sparkline(b, 14))
                .unwrap_or_default();
            let real_a24h = asset_24h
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
                    asset_7d.get(&canonical_key),
                    asset_24h.get(&canonical_key),
                    asset_fine.get(&canonical_key),
                ),
                first_seen_at_ms: asset_seen_bounds.get(&canonical_key).map(|(f, _)| *f),
                last_seen_at_ms: asset_seen_bounds.get(&canonical_key).map(|(_, l)| *l),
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

        // Phase C: Build Provider Exchanges Hub across ALL 65+ Factory providers
        let mut venues_by_provider: HashMap<String, Vec<ModelVenueMarket>> = HashMap::new();
        for v in &venues {
            let norm = factory.normalize_provider_id(&v.provider);
            venues_by_provider.entry(norm).or_default().push(v.clone());
        }

        let total_fleet_ships: u64 = venues.iter().map(|v| v.verified_shipped_turns).sum();
        let catalog = factory.catalog();
        let mut seen_providers = BTreeSet::new();
        let mut exchanges: Vec<ProviderExchangeEntry> = Vec::with_capacity(catalog.len());

        for desc in catalog {
            if desc.id == "custom" {
                continue;
            }
            seen_providers.insert(desc.id.clone());
            let listed = venues_by_provider.remove(&desc.id).unwrap_or_default();
            let p_spark = prov_7d
                .get(&desc.id)
                .map(|b| bucket_series_to_sparkline(b, 14))
                .unwrap_or_default();
            let p_chart = select_adaptive_chart_series(
                prov_7d.get(&desc.id),
                prov_24h.get(&desc.id),
                prov_fine.get(&desc.id),
            );
            let pm = prov_raw_metrics.get(&desc.id);
            exchanges.push(build_exchange_entry(
                desc.id,
                desc.display_name,
                desc.monogram,
                desc.color_hex,
                desc.tier,
                desc.wire_protocol.as_str().to_string(),
                desc.billing_hint,
                desc.is_local,
                desc.models.into_iter().map(|m| m.id).collect(),
                listed,
                pm,
                p_spark,
                p_chart,
                total_fleet_ships,
                total_raw_token_volume,
            ));
        }

        // Include any real observed custom providers not in the static catalog
        for (prov_id, listed) in venues_by_provider {
            if seen_providers.contains(&prov_id) || listed.is_empty() {
                continue;
            }
            let first = &listed[0];
            let p_spark = prov_7d
                .get(&prov_id)
                .map(|b| bucket_series_to_sparkline(b, 14))
                .unwrap_or_default();
            let p_chart = select_adaptive_chart_series(
                prov_7d.get(&prov_id),
                prov_24h.get(&prov_id),
                prov_fine.get(&prov_id),
            );
            let pm = prov_raw_metrics.get(&prov_id);
            exchanges.push(build_exchange_entry(
                prov_id,
                first.provider_display_name.clone(),
                first.provider_monogram.clone(),
                first.provider_color.clone(),
                first.provider_tier,
                first.wire_protocol.clone(),
                first.billing_badge.clone(),
                first.is_local,
                Vec::new(),
                listed,
                pm,
                p_spark,
                p_chart,
                total_fleet_ships,
                total_raw_token_volume,
            ));
        }

        // Rank observed exchanges first by Exchange Trust & Velocity Score, then Verified Token Cap;
        // keep unobserved catalog venues alphabetically sorted after live venues.
        exchanges.sort_by(|a, b| {
            b.observed_live
                .cmp(&a.observed_live)
                .then(b.verified_token_cap.cmp(&a.verified_token_cap))
                .then(b.exchange_score.total_cmp(&a.exchange_score))
                .then(a.display_name.cmp(&b.display_name))
        });
        let mut live_rank = 0usize;
        for ex in &mut exchanges {
            if ex.observed_live {
                live_rank += 1;
                ex.rank_exchange = Some(live_rank);
            } else {
                ex.rank_exchange = None;
            }
        }

        // Phase D: Global Market Pulse
        let top_dominance: Vec<MarketDominanceSlice> = exchanges
            .iter()
            .filter(|e| e.observed_live)
            .take(4)
            .map(|e| MarketDominanceSlice {
                provider: e.id.clone(),
                display_name: e.display_name.clone(),
                monogram: e.monogram.clone(),
                color_hex: e.color_hex.clone(),
                verified_share_pct: e.verified_ship_share_pct,
                raw_token_share_pct: e.raw_token_share_pct,
                turns: e.turns,
            })
            .collect();

        // Phase D: Global Market Pulse — computed directly from exact single-pass window events
        // (eliminating all-time leakage into windowed queries and 8.8x waste USD overstatement).
        let (
            global_total_turns,
            global_completed_turns,
            global_verified_shipped_turns,
            global_verified_lines,
            global_prompt_tokens,
            global_cached_prompt_tokens,
            global_completion_tokens,
            global_reasoning_tokens,
            global_raw_volume,
            global_ship_rate,
            global_cache_rate,
            global_exact_cache_rate,
            global_exact_metering_rate,
            global_exact_volume_rate,
            global_median_ms,
            global_p95_ms,
            global_metered_usd,
            global_waste_usd,
            cloud_ship_share_pct,
            subscription_ship_share_pct,
            local_ship_share_pct,
        ) = if win_metrics.turns > 0 || window != RankingWindow::All {
            win_metrics.durations_ms.sort_unstable();
            let w_ship = if win_metrics.turns > 0 {
                (win_metrics.verified_shipped_turns as f64 / win_metrics.turns as f64)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            let w_cache = if win_metrics.prompt_tokens > 0 {
                (win_metrics
                    .cached_prompt_tokens
                    .min(win_metrics.prompt_tokens) as f64
                    / win_metrics.prompt_tokens as f64)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            let w_exact_cache = (win_metrics.exact_prompt_tokens > 0).then(|| {
                (win_metrics
                    .exact_cached_prompt_tokens
                    .min(win_metrics.exact_prompt_tokens) as f64
                    / win_metrics.exact_prompt_tokens as f64)
                    .clamp(0.0, 1.0)
            });
            let w_exact_metering = if win_metrics.turns > 0 {
                (win_metrics.exact_token_turns as f64 / win_metrics.turns as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let w_p50 = exact_percentile_u64(&win_metrics.durations_ms, 0.50);
            let w_p95 = exact_percentile_u64(&win_metrics.durations_ms, 0.95);
            let rail_denom = win_metrics
                .cloud_ships
                .saturating_add(win_metrics.subscription_ships)
                .saturating_add(win_metrics.local_ships);
            let (c_pct, s_pct, l_pct) = if rail_denom > 0 {
                (
                    (win_metrics.cloud_ships as f64 / rail_denom as f64) * 100.0,
                    (win_metrics.subscription_ships as f64 / rail_denom as f64) * 100.0,
                    (win_metrics.local_ships as f64 / rail_denom as f64) * 100.0,
                )
            } else {
                (0.0, 0.0, 0.0)
            };
            let w_raw = win_metrics
                .prompt_tokens
                .saturating_add(win_metrics.completion_tokens);
            let w_exact_raw = win_metrics
                .exact_prompt_tokens
                .saturating_add(win_metrics.exact_completion_tokens);
            let w_exact_volume = if w_raw > 0 {
                (w_exact_raw.min(w_raw) as f64 / w_raw as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (
                win_metrics.turns,
                win_metrics.raw_completed_turns,
                win_metrics.verified_shipped_turns,
                win_metrics.verified_lines,
                win_metrics.prompt_tokens,
                win_metrics
                    .cached_prompt_tokens
                    .min(win_metrics.prompt_tokens),
                win_metrics.completion_tokens,
                win_metrics.reasoning_tokens,
                w_raw,
                w_ship,
                w_cache,
                w_exact_cache,
                w_exact_metering,
                w_exact_volume,
                w_p50,
                w_p95,
                win_metrics.metered_usd,
                win_metrics.waste_usd,
                c_pct,
                s_pct,
                l_pct,
            )
        } else {
            let sum = self.summary();
            let raw = sum
                .total_prompt_tokens
                .saturating_add(sum.total_completion_tokens);
            let ship_rate = if sum.total_turns > 0 {
                (sum.verified_shipped_turns as f64 / sum.total_turns as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let metered_usd: f64 = rankings.iter().map(|r| r.metered_usd_total).sum();
            let waste_usd: f64 = rankings.iter().map(|r| r.metered_waste_usd_total).sum();
            (
                sum.total_turns,
                sum.completed_turns,
                sum.verified_shipped_turns,
                sum.total_verified_lines_changed,
                sum.total_prompt_tokens,
                sum.total_cached_prompt_tokens.min(sum.total_prompt_tokens),
                sum.total_completion_tokens,
                0,
                raw,
                ship_rate,
                sum.kv_cache_hit_rate,
                sum.exact_kv_cache_hit_rate,
                sum.exact_token_metering_rate,
                sum.exact_token_metering_rate,
                sum.turn_latency.p50_ms,
                sum.turn_latency.p95_ms,
                metered_usd,
                waste_usd,
                0.0,
                0.0,
                0.0,
            )
        };

        let global_chart_series =
            select_adaptive_chart_series(Some(&global_day), Some(&global_hour), Some(&global_fine));
        // Strictly chronological global sparkline: never substitute unrelated cross-model scores
        // as a fake time series.
        let global_sparkline: Vec<f64> = if trends.points.len() >= 2 {
            trends
                .points
                .iter()
                .map(|p| p.zenith_velocity_score)
                .collect()
        } else if global_chart_series.len() >= 2 {
            global_chart_series.iter().map(|p| p.velocity).collect()
        } else {
            Vec::new()
        };
        let global_sparkline_delta = if global_sparkline.len() >= 2 {
            global_sparkline[global_sparkline.len() - 1] - global_sparkline[0]
        } else {
            0.0
        };

        let sentiment = if global_total_turns == 0 {
            VelocitySentimentIndex {
                score: 0,
                label: "Awaiting Telemetry".to_string(),
                tone: "neutral".to_string(),
                ship_component: 0,
                cache_component: 0,
                speed_component: 0,
                hygiene_component: 0,
            }
        } else {
            compute_sentiment(
                global_ship_rate,
                global_cache_rate,
                global_median_ms,
                &rankings,
            )
        };

        let cloud_median_vel = {
            let cloud_vels: Vec<f64> = assets
                .iter()
                .filter(|a| !a.is_local)
                .map(|a| a.zenith_velocity_score)
                .collect();
            if cloud_vels.is_empty() {
                60.0
            } else {
                cloud_vels.iter().sum::<f64>() / cloud_vels.len() as f64
            }
        };
        let local_outperforming_count = assets
            .iter()
            .filter(|a| a.is_local && a.zenith_velocity_score >= cloud_median_vel)
            .count();
        let season_raw = (local_ship_share_pct * 0.70
            + subscription_ship_share_pct * 0.30
            + (local_outperforming_count as f64 * 10.0).min(20.0))
        .clamp(0.0, 100.0)
        .round() as u8;
        let season_label = if season_raw >= 75 {
            "Sovereign Local Season"
        } else if season_raw >= 45 {
            "Hybrid Routing Season"
        } else if subscription_ship_share_pct >= 50.0 {
            "Subscription Seat Season"
        } else {
            "Frontier Cloud Season"
        };
        let season_index = Some(SeasonIndex {
            score: season_raw,
            label: season_label.to_string(),
            local_share_pct: local_ship_share_pct,
            subscription_share_pct: subscription_ship_share_pct,
            cloud_metered_share_pct: cloud_ship_share_pct,
            local_outperforming_count,
            evaluated_models_count: assets.len(),
        });

        let meow_composite_index = if total_verified_token_cap > 0 {
            let weighted = assets
                .iter()
                .map(|a| a.zenith_velocity_score * (a.verified_token_cap as f64))
                .sum::<f64>()
                / total_verified_token_cap as f64;
            (weighted * 10.0).round() / 10.0
        } else {
            0.0
        };

        let global = MarketGlobalPulse {
            observed_models: assets.len(),
            observed_venues: venues.len(),
            observed_providers: exchanges.iter().filter(|e| e.observed_live).count(),
            factory_providers_count: exchanges.len(),
            registered_providers_count: factory.registered_count(),
            total_verified_token_cap,
            total_raw_token_volume: global_raw_volume,
            total_prompt_tokens: global_prompt_tokens,
            total_cached_prompt_tokens: global_cached_prompt_tokens,
            total_completion_tokens: global_completion_tokens,
            total_reasoning_tokens: global_reasoning_tokens,
            total_turns: global_total_turns,
            total_completed_turns: global_completed_turns,
            total_verified_shipped_turns: global_verified_shipped_turns,
            total_verified_lines: global_verified_lines,
            blended_ship_rate_pct: global_ship_rate * 100.0,
            blended_cache_hit_pct: global_cache_rate * 100.0,
            exact_cache_hit_pct: global_exact_cache_rate.map(|r| r * 100.0),
            exact_token_metering_rate_pct: global_exact_metering_rate * 100.0,
            exact_token_volume_pct: global_exact_volume_rate * 100.0,
            last_event_at_ms: win_metrics.last_event_at_ms.or(schedule.last_ingest_at_ms),
            observed_harnesses_count: win_metrics.observed_harnesses.len(),
            native_heav3ns_turns: win_metrics.native_heav3ns_turns,
            median_turn_ms: global_median_ms,
            p95_turn_ms: global_p95_ms,
            total_metered_usd: global_metered_usd,
            estimated_waste_usd: global_waste_usd,
            top_dominance,
            cloud_ship_share_pct,
            subscription_ship_share_pct,
            local_ship_share_pct,
            sentiment,
            season_index,
            meow_composite_index,
            global_sparkline,
            global_sparkline_delta,
            chart_series: global_chart_series,
            efficiency_leaders_count: venues
                .iter()
                .filter(|v| v.efficiency_quadrant == EfficiencyQuadrant::EfficiencyLeader)
                .count(),
            spend_traps_count: venues
                .iter()
                .filter(|v| v.efficiency_quadrant == EfficiencyQuadrant::SpendTrap)
                .count(),
        };

        let asset_durations: HashMap<String, Vec<u64>> = asset_raw_metrics
            .into_iter()
            .map(|(slug, m)| (slug, m.durations_ms))
            .collect();
        let categories = build_market_categories(
            &assets,
            &exchanges,
            &asset_durations,
            total_verified_token_cap,
            &global.global_sparkline,
        );

        let harnesses = build_market_harnesses(&all_events, factory);

        let snapshot = MarketSnapshotResponse {
            schema: MARKET_SNAPSHOT_SCHEMA_V1.to_string(),
            window: window.as_str().to_string(),
            schedule: schedule.clone(),
            global,
            assets,
            venues,
            exchanges,
            categories,
            harnesses,
        };

        self.market_cache.write().insert(
            window,
            CachedMarketSnapshot {
                revision: schedule.revision,
                observed_turns: schedule.observed_turns,
                last_ingest_at_ms: schedule.last_ingest_at_ms,
                mutation_seq: current_mutation_seq,
                computed_at_ms: now_ms,
                snapshot: snapshot.clone(),
            },
        );

        snapshot
    }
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

#[allow(clippy::too_many_arguments)]
fn build_exchange_entry(
    id: String,
    display_name: String,
    monogram: String,
    color_hex: String,
    tier: crate::domain::RankingProviderTier,
    wire_protocol: String,
    billing_hint: String,
    is_local: bool,
    catalog_model_ids: Vec<String>,
    mut listed_models: Vec<ModelVenueMarket>,
    raw_metrics: Option<&ProviderEventMetrics>,
    real_sparkline_7d: Vec<f64>,
    chart_series: Vec<MarketChartPoint>,
    total_fleet_ships: u64,
    total_raw_token_volume: u64,
) -> ProviderExchangeEntry {
    listed_models.sort_by_key(|v| v.rank_verified_cap);
    let turns: u64 = listed_models.iter().map(|v| v.turns).sum();
    let completed_turns: u64 = listed_models.iter().map(|v| v.completed_turns).sum();
    let verified_shipped_turns: u64 = listed_models.iter().map(|v| v.verified_shipped_turns).sum();
    let observed_live = turns > 0;
    let verified_token_cap: u64 = listed_models.iter().map(|v| v.verified_token_cap).sum();
    let raw_token_volume: u64 = listed_models.iter().map(|v| v.raw_token_volume).sum();

    let w_sum = turns.max(1) as f64;
    let verified_ship_rate = if observed_live {
        (verified_shipped_turns as f64 / w_sum).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let avg_kv_cache_hit_rate = if let Some(rm) = raw_metrics.filter(|r| r.prompt_tokens > 0) {
        (rm.cached_prompt_tokens as f64 / rm.prompt_tokens as f64).clamp(0.0, 1.0)
    } else if observed_live {
        let total_prompt: u64 = listed_models
            .iter()
            .map(|v| v.fresh_prompt_tokens.saturating_add(v.cached_prompt_tokens))
            .sum();
        if total_prompt > 0 {
            let total_cached: u64 = listed_models.iter().map(|v| v.cached_prompt_tokens).sum();
            (total_cached as f64 / total_prompt as f64).clamp(0.0, 1.0)
        } else {
            listed_models
                .iter()
                .map(|v| v.kv_cache_hit_rate * v.turns as f64)
                .sum::<f64>()
                / w_sum
        }
    } else {
        0.0
    };
    let median_p50_ms = if let Some(rm) = raw_metrics.filter(|r| !r.durations_ms.is_empty()) {
        let mut sorted = rm.durations_ms.clone();
        sorted.sort_unstable();
        exact_percentile_u64(&sorted, 0.50)
    } else if observed_live {
        (listed_models
            .iter()
            .map(|v| v.p50_ms as f64 * v.turns as f64)
            .sum::<f64>()
            / w_sum)
            .round() as u64
    } else {
        0
    };
    let median_ttft_ms = if let Some(rm) = raw_metrics.filter(|r| !r.ttfts_ms.is_empty()) {
        let mut sorted = rm.ttfts_ms.clone();
        sorted.sort_unstable();
        exact_percentile_u64(&sorted, 0.50)
    } else if observed_live {
        (listed_models
            .iter()
            .map(|v| v.ttft_p50_ms as f64 * v.turns as f64)
            .sum::<f64>()
            / w_sum)
            .round() as u64
    } else {
        0
    };
    let exchange_score = if observed_live {
        let weighted_vel = listed_models
            .iter()
            .map(|v| v.zenith_velocity_score * v.turns as f64)
            .sum::<f64>()
            / w_sum;
        let liquidity_bonus = ((listed_models.len() as f64).min(5.0) / 5.0) * 6.0;
        ((weighted_vel * 0.94 + liquidity_bonus).clamp(0.0, 100.0) * 10.0).round() / 10.0
    } else {
        0.0
    };

    let verified_ship_share_pct = if total_fleet_ships > 0 {
        (verified_shipped_turns as f64 / total_fleet_ships as f64) * 100.0
    } else {
        0.0
    };
    let raw_token_share_pct = if total_raw_token_volume > 0 {
        (raw_token_volume as f64 / total_raw_token_volume as f64) * 100.0
    } else {
        0.0
    };
    let share_illusion_delta_pct = verified_ship_share_pct - raw_token_share_pct;

    let metered_usd_total: f64 = raw_metrics
        .filter(|rm| rm.metered_usd > 0.0)
        .map(|rm| rm.metered_usd)
        .unwrap_or_else(|| listed_models.iter().map(|v| v.metered_usd_total).sum());
    let metered_waste_usd_total: f64 = raw_metrics
        .filter(|rm| rm.metered_usd > 0.0)
        .map(|rm| rm.metered_waste_usd)
        .unwrap_or_else(|| {
            listed_models
                .iter()
                .map(|v| v.metered_waste_usd_total)
                .sum()
        });
    let failure_waste_tax_pct = if metered_usd_total > 0.0 {
        Some(((metered_waste_usd_total / metered_usd_total).clamp(0.0, 1.0)) * 100.0)
    } else if observed_live {
        Some(((1.0 - verified_ship_rate).clamp(0.0, 1.0)) * 100.0)
    } else {
        None
    };

    let sparkline_7d = if real_sparkline_7d.len() >= 2 {
        real_sparkline_7d
    } else if let Some(first) = listed_models.first() {
        first.sparkline_7d.clone()
    } else {
        Vec::new()
    };
    let spark_delta = if sparkline_7d.len() >= 2 {
        sparkline_7d[sparkline_7d.len() - 1] - sparkline_7d[0]
    } else {
        0.0
    };
    let tone = if !observed_live {
        "flat"
    } else {
        sparkline_tone(spark_delta, verified_ship_rate, exchange_score)
    };

    ProviderExchangeEntry {
        id,
        display_name,
        monogram,
        color_hex,
        tier,
        wire_protocol,
        billing_hint,
        is_local,
        observed_live,
        rank_exchange: None,
        exchange_score,
        verified_ship_rate,
        turns,
        completed_turns,
        verified_shipped_turns,
        active_models_count: listed_models.len(),
        catalog_models_count: catalog_model_ids.len(),
        verified_token_cap,
        verified_ship_share_pct,
        raw_token_volume,
        raw_token_share_pct,
        share_illusion_delta_pct,
        avg_kv_cache_hit_rate,
        median_p50_ms,
        median_ttft_ms,
        metered_usd_total,
        metered_waste_usd_total,
        failure_waste_tax_pct,
        sparkline_7d,
        sparkline_tone: tone.to_string(),
        chart_series,
        listed_models,
        catalog_model_ids,
    }
}
