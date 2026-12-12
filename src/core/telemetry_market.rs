// [LAYER: CORE]
//! Authoritative CoinMarketCap-style AI Model Tokenomics & Provider Exchange engine
//! (`meowacc.market/v1`).
//!
//! Computes unclamped, bucketed 24h & 7d per-asset and per-provider sparklines directly from
//! `HEAV3NS-MICRO` turn timestamps, consolidates multi-provider models into canonical assets with
//! cross-provider arbitrage spreads, and ranks all 65+ Factory providers as exchanges.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::Utc;

use crate::core::telemetry_kernel::{CachedMarketSnapshot, TelemetryKernel};
use crate::domain::{
    canonical_model_display_name, canonical_model_slug, derive_model_ticker,
    global_ranking_harness_factory, global_ranking_provider_factory, normalize_canonical_model_key,
    CanonicalModelAsset, CategoryTopAsset, ConfidenceTier, DataTier, EfficiencyQuadrant,
    HarnessProviderModelPair, HarnessProviderShare, HarnessTopModel, MarketCategorySummary,
    MarketChartPoint, MarketDominanceSlice, MarketGlobalPulse, MarketHarnessSummary,
    MarketHarnessesResponse, MarketMoversSummary, MarketProtocolSummary, MarketSignalEntry,
    MarketSnapshotResponse, MeowBenchmarkIndex, MeowIndexConstituent, ModelRankingEntry,
    ModelRunEconomics, ModelTrendSummary, ModelVenueMarket, ProviderExchangeEntry,
    RankingProviderTier, RankingWindow, RankingsQuery, ScoreBreakdown, SeasonIndex, TelemetryEvent,
    TurnOutcome, VelocitySentimentIndex, VenueArbitrageSummary, WorkdayProjection,
    MARKET_SNAPSHOT_SCHEMA_V1,
};

#[derive(Default)]
struct BucketAccum {
    turns: u64,
    verified_ships: u64,
    prompt_tokens: u64,
    cached_tokens: u64,
    completion_tokens: u64,
    total_duration_ms: u64,
    durations_ms: Vec<u64>,
}

impl BucketAccum {
    fn record(&mut self, ev: &TelemetryEvent) {
        self.turns += 1;
        let shipped = ev.execution.outcome == TurnOutcome::Completed
            && !ev.safety.cas_undo_invoked
            && (!ev.safety.ci_gate_ran || ev.safety.ci_gate_passed);
        if shipped {
            self.verified_ships += 1;
        }
        self.prompt_tokens = self.prompt_tokens.saturating_add(ev.tokens.prompt_tokens);
        self.cached_tokens = self
            .cached_tokens
            .saturating_add(ev.tokens.cached_prompt_tokens);
        self.completion_tokens = self
            .completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
        self.total_duration_ms = self
            .total_duration_ms
            .saturating_add(ev.execution.duration_ms);
        self.durations_ms.push(ev.execution.duration_ms);
    }

    fn velocity_proxy(&self) -> f64 {
        if self.turns == 0 {
            return 50.0;
        }
        let ship_rate = self.verified_ships as f64 / self.turns as f64;
        let cache_rate = if self.prompt_tokens > 0 {
            (self.cached_tokens as f64 / self.prompt_tokens as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let avg_ms = self.total_duration_ms as f64 / self.turns as f64;
        let speed_score = (1.0 - (avg_ms / 24_000.0)).clamp(0.0, 1.0);
        let raw = ship_rate * 55.0 + cache_rate * 25.0 + speed_score * 20.0;
        (raw.clamp(0.0, 100.0) * 10.0).round() / 10.0
    }

    fn to_chart_point(&self, ts_ms: u64) -> MarketChartPoint {
        let ship_rate = if self.turns > 0 {
            (self.verified_ships as f64 / self.turns as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let kv_cache_hit_rate = if self.prompt_tokens > 0 {
            (self.cached_tokens as f64 / self.prompt_tokens as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let velocity = self.velocity_proxy();
        let raw_token_volume = self.prompt_tokens.saturating_add(self.completion_tokens);
        let velocity_mult = 0.5 + 0.5 * (velocity / 100.0).clamp(0.0, 1.0);
        let verified_token_cap = ((raw_token_volume as f64) * ship_rate * velocity_mult)
            .round()
            .max(0.0) as u64;
        let p50_ms = if self.durations_ms.is_empty() {
            0
        } else {
            let mut sorted = self.durations_ms.clone();
            sorted.sort_unstable();
            sorted[sorted.len() / 2]
        };
        MarketChartPoint {
            ts_ms,
            turns: self.turns,
            verified_ships: self.verified_ships,
            ship_rate,
            velocity,
            verified_token_cap,
            raw_token_volume,
            kv_cache_hit_rate,
            p50_ms,
        }
    }
}

fn bucket_series_to_chart_points(
    buckets: &BTreeMap<u64, BucketAccum>,
    max_points: usize,
) -> Vec<MarketChartPoint> {
    if buckets.is_empty() {
        return Vec::new();
    }
    let pts: Vec<MarketChartPoint> = buckets
        .iter()
        .map(|(ts, acc)| acc.to_chart_point(*ts))
        .collect();
    if pts.len() <= max_points {
        return pts;
    }
    pts[pts.len().saturating_sub(max_points)..].to_vec()
}

fn select_adaptive_chart_series(
    day_map: Option<&BTreeMap<u64, BucketAccum>>,
    hour_map: Option<&BTreeMap<u64, BucketAccum>>,
    fine_map: Option<&BTreeMap<u64, BucketAccum>>,
) -> Vec<MarketChartPoint> {
    if let Some(d) = day_map {
        if d.len() >= 3 {
            return bucket_series_to_chart_points(d, 30);
        }
    }
    if let Some(h) = hour_map {
        if h.len() >= 2 {
            return bucket_series_to_chart_points(h, 48);
        }
    }
    if let Some(f) = fine_map {
        if !f.is_empty() {
            return bucket_series_to_chart_points(f, 48);
        }
    }
    if let Some(d) = day_map {
        return bucket_series_to_chart_points(d, 30);
    }
    Vec::new()
}

fn bucket_series_to_sparkline(buckets: &BTreeMap<u64, BucketAccum>, max_points: usize) -> Vec<f64> {
    if buckets.is_empty() {
        return Vec::new();
    }
    let vals: Vec<f64> = buckets.values().map(BucketAccum::velocity_proxy).collect();
    if vals.len() <= max_points {
        return vals;
    }
    vals[vals.len().saturating_sub(max_points)..].to_vec()
}

fn classify_billing(
    entry: &ModelRankingEntry,
    econ: Option<&ModelRunEconomics>,
) -> (&'static str, &'static str) {
    if econ.is_some_and(|e| e.billing_mode == "local_no_bill")
        || (entry.turns > 0 && entry.local_no_bill_turns == entry.turns)
    {
        return ("local_no_bill", "Local $0");
    }
    if econ.is_some_and(|e| e.billing_mode == "subscription")
        || (entry.turns > 0 && entry.subscription_turns == entry.turns)
    {
        return ("subscription", "Sub Seat");
    }
    if econ.is_some_and(|e| e.billing_mode == "metered") || entry.metered_usd_total > 0.0 {
        return ("metered", "Metered");
    }
    ("unknown", "Unpriced")
}

fn infer_quadrant(
    entry: &ModelRankingEntry,
    econ: Option<&ModelRunEconomics>,
) -> EfficiencyQuadrant {
    if let Some(e) = econ {
        return e.efficiency_quadrant;
    }
    if entry.turns > 0 && entry.local_no_bill_turns == entry.turns {
        return EfficiencyQuadrant::LocalValue;
    }
    if entry.verified_ship_rate >= 0.78 && entry.zenith_velocity_score >= 65.0 {
        return EfficiencyQuadrant::EfficiencyLeader;
    }
    if entry.verified_ship_rate < 0.55 || entry.ergonomic_friction_per_100_turns > 30.0 {
        return EfficiencyQuadrant::SpendTrap;
    }
    EfficiencyQuadrant::PremiumPerformer
}

fn fallback_pillar_sparkline(entry: &ModelRankingEntry) -> Vec<f64> {
    let sb = &entry.score_breakdown;
    vec![
        ((sb.verified_ship_pts / 35.0) * 100.0).clamp(0.0, 100.0),
        ((sb.cache_discipline_pts / 20.0) * 100.0).clamp(0.0, 100.0),
        ((sb.responsiveness_pts / 20.0) * 100.0).clamp(0.0, 100.0),
        ((sb.dag_parallelism_pts / 15.0) * 100.0).clamp(0.0, 100.0),
        ((sb.low_friction_pts / 10.0) * 100.0).clamp(0.0, 100.0),
        entry.zenith_velocity_score.clamp(0.0, 100.0),
    ]
    .into_iter()
    .map(|v| (v * 10.0).round() / 10.0)
    .collect()
}

fn sparkline_tone(delta: f64, ship_rate: f64, velocity: f64) -> &'static str {
    if delta > 0.75 {
        "up"
    } else if delta < -0.75 {
        "down"
    } else if ship_rate >= 0.75 && velocity >= 60.0 {
        "up"
    } else if ship_rate < 0.50 {
        "down"
    } else {
        "flat"
    }
}

fn compute_sentiment(
    ship_rate: f64,
    cache_rate: f64,
    median_turn_ms: u64,
    rankings: &[ModelRankingEntry],
) -> VelocitySentimentIndex {
    let ship_component = (ship_rate.clamp(0.0, 1.0) * 45.0).round() as u8;
    let cache_component = (cache_rate.clamp(0.0, 1.0) * 25.0).round() as u8;
    let speed_ratio = if median_turn_ms > 0 {
        (1.0 - (median_turn_ms as f64 / 24_000.0)).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let speed_component = (speed_ratio * 15.0).round() as u8;
    let avg_friction = if rankings.is_empty() {
        0.0
    } else {
        rankings
            .iter()
            .map(|r| r.ergonomic_friction_per_100_turns)
            .sum::<f64>()
            / rankings.len() as f64
    };
    let hygiene_component = ((1.0 - (avg_friction / 50.0).clamp(0.0, 1.0)) * 15.0).round() as u8;
    let score = ship_component
        .saturating_add(cache_component)
        .saturating_add(speed_component)
        .saturating_add(hygiene_component)
        .min(100);

    let (label, tone) = if score >= 80 {
        ("Peak Velocity", "emerald")
    } else if score >= 60 {
        ("High Efficiency", "lime")
    } else if score >= 40 {
        ("Balanced", "amber")
    } else if score >= 20 {
        ("Cache Friction", "coral")
    } else {
        ("Token Thrashing", "crimson")
    };

    VelocitySentimentIndex {
        score,
        label: label.to_string(),
        tone: tone.to_string(),
        ship_component,
        cache_component,
        speed_component,
        hygiene_component,
    }
}

impl TelemetryKernel {
    /// Builds the authoritative CoinMarketCap-style `meowacc.market/v1` snapshot uniting
    /// canonical model assets, cross-provider execution venues, arbitrage spreads, real bucketed
    /// sparklines, and all 65+ Factory provider exchanges.
    pub fn market_snapshot(&self, window: RankingWindow) -> MarketSnapshotResponse {
        let now_ms = Utc::now().timestamp_millis().max(0) as u64;
        let schedule = self.schedule_metadata();
        {
            let cache = self.market_cache.read();
            if let Some(hit) = cache.get(&window) {
                let state_unchanged = hit.revision == schedule.revision
                    && hit.observed_turns == schedule.observed_turns
                    && hit.last_ingest_at_ms == schedule.last_ingest_at_ms;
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
        let overview = self.curated_overview(DataTier::ProDesk, false);
        let economics = self.curated_economics(DataTier::ProDesk);
        let org_econ = self.org_economics();
        let trends = self.telemetry_trends();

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

        for ev in &all_events {
            let norm_p = factory.normalize_provider_id(&ev.provider);
            let norm_m = factory.resolve_model(&norm_p, &ev.model).model_id;
            let vkey = (norm_p.to_ascii_lowercase(), norm_m.to_ascii_lowercase());
            let cslug = canonical_model_slug(&norm_m);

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
                if entry.metered_usd_total > 0.0 && entry.completed_turns > 0 {
                    Some(entry.metered_usd_total / entry.completed_turns as f64)
                } else if entry.metered_usd_total > 0.0 && entry.turns > 0 {
                    Some(entry.metered_usd_total / entry.turns as f64)
                } else {
                    None
                }
            });
            let cost_per_run_usd = econ.and_then(|e| e.cost_per_run_usd).or_else(|| {
                if entry.metered_usd_total > 0.0 && entry.turns > 0 {
                    Some(entry.metered_usd_total / entry.turns as f64)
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
                verified_token_cap,
                verified_cap_share_pct: 0.0,
                raw_token_volume,
                raw_cap_share_pct: 0.0,
                fresh_prompt_tokens,
                cached_prompt_tokens,
                completion_tokens,
                reasoning_tokens,
                kv_cache_hit_rate: entry.kv_cache_hit_rate,
                kv_prefix_stability_rate: entry.kv_prefix_stability_rate,
                exact_token_metering_rate: entry.exact_token_metering_rate,
                unit_ship_cost_usd,
                cost_per_run_usd,
                effective_cost_per_1m_tok_usd,
                failure_waste_tax_pct: econ.map(|e| e.failure_waste_tax_pct),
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
            let verified_token_cap: u64 = group.iter().map(|v| v.verified_token_cap).sum();
            let raw_token_volume: u64 = group.iter().map(|v| v.raw_token_volume).sum();
            let fresh_prompt_tokens: u64 = group.iter().map(|v| v.fresh_prompt_tokens).sum();
            let cached_prompt_tokens: u64 = group.iter().map(|v| v.cached_prompt_tokens).sum();
            let completion_tokens: u64 = group.iter().map(|v| v.completion_tokens).sum();
            let reasoning_tokens: u64 = group.iter().map(|v| v.reasoning_tokens).sum();
            let verified_lines_changed: u64 = group.iter().map(|v| v.verified_lines_changed).sum();

            let total_prompt = fresh_prompt_tokens.saturating_add(cached_prompt_tokens);
            let kv_cache_hit_rate = if total_prompt > 0 {
                (cached_prompt_tokens as f64 / total_prompt as f64).clamp(0.0, 1.0)
            } else {
                lead.kv_cache_hit_rate
            };
            let w_sum = turns.max(1) as f64;
            let zenith_velocity_score = group
                .iter()
                .map(|v| v.zenith_velocity_score * (v.turns as f64))
                .sum::<f64>()
                / w_sum;
            let verified_ship_rate = group
                .iter()
                .map(|v| v.verified_ship_rate * (v.turns as f64))
                .sum::<f64>()
                / w_sum;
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
            let p50_ms = (group
                .iter()
                .map(|v| (v.p50_ms as f64) * (v.turns as f64))
                .sum::<f64>()
                / w_sum)
                .round() as u64;
            let p95_ms = group.iter().map(|v| v.p95_ms).max().unwrap_or(lead.p95_ms);
            let ttft_p50_ms = (group
                .iter()
                .map(|v| (v.ttft_p50_ms as f64) * (v.turns as f64))
                .sum::<f64>()
                / w_sum)
                .round() as u64;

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
                kv_prefix_stability_rate,
                exact_token_metering_rate,
                best_unit_ship_cost_usd: arbitrage.cheapest_ship_cost_usd,
                effective_cost_per_1m_tok_usd: lead.effective_cost_per_1m_tok_usd,
                failure_waste_tax_pct: lead.failure_waste_tax_pct,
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

        let total_fleet_ships: u64 = venues.iter().map(|v| v.completed_turns).sum();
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

        let split = &overview.market_share.deployment_split;
        let global_sparkline: Vec<f64> = if trends.points.len() >= 2 {
            trends
                .points
                .iter()
                .map(|p| p.zenith_velocity_score)
                .collect()
        } else if !assets.is_empty() {
            assets
                .iter()
                .take(6)
                .map(|a| a.zenith_velocity_score)
                .collect()
        } else {
            vec![50.0, 50.0]
        };
        let global_sparkline_delta = if global_sparkline.len() >= 2 {
            global_sparkline[global_sparkline.len() - 1] - global_sparkline[0]
        } else {
            0.0
        };

        let pulse = &overview.fleet_pulse;
        let sentiment = compute_sentiment(
            pulse.verified_ship_rate,
            pulse.kv_cache_hit_rate,
            pulse.median_turn_ms,
            &rankings,
        );

        let cloud_ship_share_pct = split.cloud_metered_ship_share * 100.0;
        let subscription_ship_share_pct = split.subscription_ship_share * 100.0;
        let local_ship_share_pct = split.local_zero_cost_ship_share * 100.0;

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
            total_verified_token_cap,
            total_raw_token_volume: if total_raw_token_volume > 0 {
                total_raw_token_volume
            } else {
                pulse
                    .total_prompt_tokens
                    .saturating_add(pulse.total_completion_tokens)
            },
            total_turns: pulse.total_turns,
            total_completed_turns: pulse.completed_turns,
            total_verified_lines: pulse.total_verified_lines_changed,
            blended_ship_rate_pct: pulse.verified_ship_rate * 100.0,
            blended_cache_hit_pct: pulse.kv_cache_hit_rate * 100.0,
            median_turn_ms: pulse.median_turn_ms,
            p95_turn_ms: pulse.p95_turn_ms,
            total_metered_usd: economics
                .fleet_economics
                .total_metered_usd
                .unwrap_or_else(|| rankings.iter().map(|r| r.metered_usd_total).sum()),
            estimated_waste_usd: economics
                .fleet_economics
                .estimated_failure_waste_usd
                .unwrap_or(0.0),
            top_dominance,
            cloud_ship_share_pct,
            subscription_ship_share_pct,
            local_ship_share_pct,
            sentiment,
            season_index,
            meow_composite_index,
            global_sparkline,
            global_sparkline_delta,
            chart_series: select_adaptive_chart_series(
                Some(&global_day),
                Some(&global_hour),
                Some(&global_fine),
            ),
            efficiency_leaders_count: venues
                .iter()
                .filter(|v| v.efficiency_quadrant == EfficiencyQuadrant::EfficiencyLeader)
                .count(),
            spend_traps_count: venues
                .iter()
                .filter(|v| v.efficiency_quadrant == EfficiencyQuadrant::SpendTrap)
                .count(),
        };

        let categories = build_market_categories(
            &assets,
            &exchanges,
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
                computed_at_ms: now_ms,
                snapshot: snapshot.clone(),
            },
        );

        snapshot
    }

    pub fn market_categories(&self, window: RankingWindow) -> Vec<MarketCategorySummary> {
        self.market_snapshot(window).categories
    }

    /// Returns the dedicated `/api/market/v1/harnesses` ecosystem leaderboard powered by `RankingHarnessFactory`.
    pub fn market_harnesses(&self, window: RankingWindow) -> MarketHarnessesResponse {
        let snap = self.market_snapshot(window);
        let observed_harnesses = snap.harnesses.iter().filter(|h| h.observed_live).count();
        let catalog_harnesses = global_ranking_harness_factory().len();
        let total_raw_tokens: u64 = snap.harnesses.iter().map(|h| h.raw_token_volume).sum();
        let total_verified_cap: u64 = snap.harnesses.iter().map(|h| h.verified_token_cap).sum();
        let total_turns: u64 = snap.harnesses.iter().map(|h| h.turns).sum();
        let external_raw_tokens: u64 = snap
            .harnesses
            .iter()
            .filter(|h| h.id != "heav3ns-code")
            .map(|h| h.raw_token_volume)
            .sum();
        let external_mcp_share_pct = if total_raw_tokens > 0 {
            ((external_raw_tokens as f64 / total_raw_tokens as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };

        MarketHarnessesResponse {
            schema: snap.schema,
            window: snap.window,
            schedule: snap.schedule,
            observed_harnesses,
            catalog_harnesses,
            total_raw_tokens,
            total_verified_cap,
            total_turns,
            external_mcp_share_pct,
            harnesses: snap.harnesses,
        }
    }

    pub fn market_movers(&self, window: RankingWindow) -> MarketMoversSummary {
        let snap = self.market_snapshot(window);
        let assets = snap.assets;

        let mut gainers = assets.clone();
        gainers.sort_by(|a, b| {
            b.momentum_delta
                .total_cmp(&a.momentum_delta)
                .then(b.zenith_velocity_score.total_cmp(&a.zenith_velocity_score))
        });

        let mut laggards = assets.clone();
        laggards.sort_by(|a, b| {
            a.momentum_delta
                .total_cmp(&b.momentum_delta)
                .then(a.verified_ship_rate.total_cmp(&b.verified_ship_rate))
        });

        let mut inversions = assets.clone();
        inversions.sort_by(|a, b| {
            b.cap_inversion_delta
                .abs()
                .cmp(&a.cap_inversion_delta.abs())
                .then(b.cap_inversion_delta.cmp(&a.cap_inversion_delta))
                .then(b.verified_token_cap.cmp(&a.verified_token_cap))
        });

        let mut fastest: Vec<CanonicalModelAsset> =
            assets.iter().filter(|a| a.p50_ms > 0).cloned().collect();
        fastest.sort_by_key(|a| (a.p50_ms, a.ttft_p50_ms));

        let mut cache_leaders = assets;
        cache_leaders.sort_by(|a, b| {
            b.kv_cache_hit_rate
                .total_cmp(&a.kv_cache_hit_rate)
                .then(b.cached_prompt_tokens.cmp(&a.cached_prompt_tokens))
        });

        MarketMoversSummary {
            gainers: gainers.into_iter().take(10).collect(),
            laggards: laggards.into_iter().take(10).collect(),
            inversions: inversions.into_iter().take(10).collect(),
            fastest: fastest.into_iter().take(10).collect(),
            cache_leaders: cache_leaders.into_iter().take(10).collect(),
        }
    }

    pub fn market_signals(&self, window: RankingWindow) -> Vec<MarketSignalEntry> {
        let snap = self.market_snapshot(window);
        let mut signals = Vec::new();

        for asset in &snap.assets {
            if asset.arbitrage.venue_count >= 2 {
                let spread = asset
                    .arbitrage
                    .latency_spread_ratio
                    .map(|r| format!("{r:.1}x latency spread"))
                    .or_else(|| {
                        asset
                            .arbitrage
                            .cost_spread_pct
                            .map(|p| format!("{p:.0}% cost spread"))
                    })
                    .unwrap_or_else(|| format!("{} active venues", asset.arbitrage.venue_count));
                signals.push(MarketSignalEntry {
                    id: format!("arb:{}", asset.slug),
                    kind: "ARBITRAGE_SPREAD".to_string(),
                    severity: "positive".to_string(),
                    title: format!("{} multi-venue arbitrage active", asset.display_name),
                    detail: format!(
                        "Observed across {} exchanges ({}). Fastest venue: {} ({}ms p50).",
                        asset.arbitrage.venue_count,
                        spread,
                        asset
                            .arbitrage
                            .fastest_provider
                            .as_deref()
                            .unwrap_or(&asset.primary_provider_display_name),
                        asset.arbitrage.fastest_p50_ms
                    ),
                    model_slug: asset.slug.clone(),
                    ticker: asset.ticker.clone(),
                    provider_id: asset.primary_provider.clone(),
                    metric_label: spread,
                });
            }

            if asset.cap_inversion_delta != 0 {
                let rising = asset.cap_inversion_delta > 0;
                signals.push(MarketSignalEntry {
                    id: format!("inv:{}", asset.slug),
                    kind: "CAP_INVERSION".to_string(),
                    severity: if rising { "positive" } else { "warning" }.to_string(),
                    title: format!(
                        "{} {} {} rank{} under Verified Token Cap",
                        asset.display_name,
                        if rising { "rises" } else { "drops" },
                        asset.cap_inversion_delta.abs(),
                        if asset.cap_inversion_delta.abs() == 1 {
                            ""
                        } else {
                            "s"
                        }
                    ),
                    detail: format!(
                        "Ranked #{} by Verified Cap vs #{} by Raw Token Volume ({:.1}% verified ship rate).",
                        asset.rank_verified_cap,
                        asset.rank_raw_cap,
                        asset.verified_ship_rate * 100.0
                    ),
                    model_slug: asset.slug.clone(),
                    ticker: asset.ticker.clone(),
                    provider_id: asset.primary_provider.clone(),
                    metric_label: format!("{:+} rank shift", asset.cap_inversion_delta),
                });
            }

            if asset.kv_cache_hit_rate >= 0.50 {
                signals.push(MarketSignalEntry {
                    id: format!("cache:{}", asset.slug),
                    kind: "CACHE_CHAMPION".to_string(),
                    severity: "positive".to_string(),
                    title: format!("{} sustaining high KV-cache prefix reuse", asset.display_name),
                    detail: format!(
                        "{:.0}% of prompt tokens served from warm KV cache ({:.0}% prefix stability).",
                        asset.kv_cache_hit_rate * 100.0,
                        asset.kv_prefix_stability_rate * 100.0
                    ),
                    model_slug: asset.slug.clone(),
                    ticker: asset.ticker.clone(),
                    provider_id: asset.primary_provider.clone(),
                    metric_label: format!("{:.0}% KV-cache", asset.kv_cache_hit_rate * 100.0),
                });
            }

            if asset.p50_ms > 0 && asset.p50_ms <= 6_000 {
                signals.push(MarketSignalEntry {
                    id: format!("speed:{}", asset.slug),
                    kind: "SPEED_BREAKOUT".to_string(),
                    severity: "info".to_string(),
                    title: format!("{} delivering low-latency execution", asset.display_name),
                    detail: format!(
                        "Median turnaround {:.1}s across {} turns with {:.1}% verified ship rate.",
                        asset.p50_ms as f64 / 1000.0,
                        asset.turns,
                        asset.verified_ship_rate * 100.0
                    ),
                    model_slug: asset.slug.clone(),
                    ticker: asset.ticker.clone(),
                    provider_id: asset.primary_provider.clone(),
                    metric_label: format!("{:.1}s p50", asset.p50_ms as f64 / 1000.0),
                });
            }

            if asset.efficiency_quadrant == EfficiencyQuadrant::SpendTrap
                || asset.verified_ship_rate < 0.55
            {
                signals.push(MarketSignalEntry {
                    id: format!("risk:{}", asset.slug),
                    kind: "SPEND_TRAP_RISK".to_string(),
                    severity: "warning".to_string(),
                    title: format!("{} flagged for high failure waste risk", asset.display_name),
                    detail: format!(
                        "Verified ship rate is {:.1}% across {} turns; audit CAS rollbacks and CI gate friction before routing heavy workloads.",
                        asset.verified_ship_rate * 100.0,
                        asset.turns
                    ),
                    model_slug: asset.slug.clone(),
                    ticker: asset.ticker.clone(),
                    provider_id: asset.primary_provider.clone(),
                    metric_label: format!("{:.1}% ship", asset.verified_ship_rate * 100.0),
                });
            }
        }

        signals
    }

    /// Aggregates all 65+ Factory provider exchanges & live venues by underlying Wire Protocol / Runtime
    /// (CoinMarketCap "Chain Rankings" equivalent).
    pub fn market_protocols(&self, window: RankingWindow) -> Vec<MarketProtocolSummary> {
        let snap = self.market_snapshot(window);
        let total_cap = snap.global.total_verified_token_cap;
        let mut grouped: BTreeMap<String, Vec<&ProviderExchangeEntry>> = BTreeMap::new();
        for ex in &snap.exchanges {
            let key = ex.wire_protocol.trim().to_ascii_lowercase();
            grouped.entry(key).or_default().push(ex);
        }

        let mut out = Vec::with_capacity(grouped.len());
        for (proto, list) in grouped {
            let verified_token_cap: u64 = list.iter().map(|e| e.verified_token_cap).sum();
            let raw_token_volume: u64 = list.iter().map(|e| e.raw_token_volume).sum();
            let turns: u64 = list.iter().map(|e| e.turns).sum();
            let w_sum = turns.max(1) as f64;
            let verified_ship_rate = if turns > 0 {
                list.iter()
                    .map(|e| e.verified_ship_rate * e.turns as f64)
                    .sum::<f64>()
                    / w_sum
            } else {
                0.0
            };
            let avg_kv_cache_hit_rate = if turns > 0 {
                list.iter()
                    .map(|e| e.avg_kv_cache_hit_rate * e.turns as f64)
                    .sum::<f64>()
                    / w_sum
            } else {
                0.0
            };
            let median_p50_ms = if turns > 0 {
                (list
                    .iter()
                    .map(|e| e.median_p50_ms as f64 * e.turns as f64)
                    .sum::<f64>()
                    / w_sum)
                    .round() as u64
            } else {
                0
            };
            let live_exchanges_count = list.iter().filter(|e| e.observed_live).count();
            let active_models_count: usize = list.iter().map(|e| e.active_models_count).sum();
            let mut sorted_ex = list.clone();
            sorted_ex.sort_by(|a, b| {
                b.observed_live
                    .cmp(&a.observed_live)
                    .then(b.verified_token_cap.cmp(&a.verified_token_cap))
                    .then(a.display_name.cmp(&b.display_name))
            });
            let top_exchanges: Vec<String> = sorted_ex
                .iter()
                .take(4)
                .map(|e| e.display_name.clone())
                .collect();

            let display_name = match proto.as_str() {
                "openai_responses" => "OpenAI Responses API".to_string(),
                "openai_chat" | "openai_compatible" => "OpenAI-Compatible Chat".to_string(),
                "anthropic_messages" => "Anthropic Messages API".to_string(),
                "gemini_generate" | "google_gemini" => "Google Gemini GenerateContent".to_string(),
                "ollama_native" | "ollama" => "Ollama Native Local Runtime".to_string(),
                "aws_bedrock" => "AWS Bedrock Converse".to_string(),
                other => other
                    .split('_')
                    .map(|w| {
                        let mut c = w.chars();
                        match c.next() {
                            None => String::new(),
                            Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
            };

            out.push(MarketProtocolSummary {
                protocol: proto,
                display_name,
                verified_token_cap,
                verified_cap_share_pct: if total_cap > 0 {
                    (verified_token_cap as f64 / total_cap as f64) * 100.0
                } else {
                    0.0
                },
                raw_token_volume,
                turns,
                verified_ship_rate,
                avg_kv_cache_hit_rate,
                median_p50_ms,
                live_exchanges_count,
                catalog_exchanges_count: list.len(),
                active_models_count,
                top_exchanges,
            });
        }

        out.sort_by(|a, b| {
            b.verified_token_cap
                .cmp(&a.verified_token_cap)
                .then(b.live_exchanges_count.cmp(&a.live_exchanges_count))
                .then(b.catalog_exchanges_count.cmp(&a.catalog_exchanges_count))
                .then(a.display_name.cmp(&b.display_name))
        });
        out
    }

    /// Computes the MEOW-10 Verified Token Cap Weighted Benchmark Index (CMC100 / CMC20 equivalent).
    pub fn meow_benchmark_index(&self, window: RankingWindow) -> MeowBenchmarkIndex {
        let snap = self.market_snapshot(window);
        let top10: Vec<&CanonicalModelAsset> = snap.assets.iter().take(10).collect();
        let total_cap: u64 = top10.iter().map(|a| a.verified_token_cap).sum();

        let mut constituents = Vec::with_capacity(top10.len());
        let mut composite = 0.0;
        for (idx, a) in top10.iter().enumerate() {
            let weight_frac = if total_cap > 0 {
                a.verified_token_cap as f64 / total_cap as f64
            } else if !top10.is_empty() {
                1.0 / top10.len() as f64
            } else {
                0.0
            };
            let contrib = a.zenith_velocity_score * weight_frac;
            composite += contrib;
            constituents.push(MeowIndexConstituent {
                rank: idx + 1,
                slug: a.slug.clone(),
                display_name: a.display_name.clone(),
                ticker: a.ticker.clone(),
                provider_monogram: a.primary_provider_monogram.clone(),
                provider_color: a.primary_provider_color.clone(),
                weight_pct: weight_frac * 100.0,
                zenith_velocity_score: a.zenith_velocity_score,
                verified_ship_rate: a.verified_ship_rate,
                verified_token_cap: a.verified_token_cap,
                velocity_contribution: (contrib * 100.0).round() / 100.0,
            });
        }

        MeowBenchmarkIndex {
            name: "MEOW-10 Verified Tokenomics Index".to_string(),
            symbol: "MEOW10".to_string(),
            value: (composite * 10.0).round() / 10.0,
            constituent_count: constituents.len(),
            total_verified_token_cap: total_cap,
            rebalance_cadence_seconds: snap.schedule.cadence_seconds,
            constituents,
        }
    }

    pub fn market_asset_by_slug(
        &self,
        slug: &str,
        window: RankingWindow,
    ) -> Option<CanonicalModelAsset> {
        let needle = canonical_model_slug(slug);
        let snap = self.market_snapshot(window);
        snap.assets
            .into_iter()
            .find(|a| a.slug == needle || a.canonical_model_id == needle)
    }

    pub fn market_provider_by_id(
        &self,
        id: &str,
        window: RankingWindow,
    ) -> Option<ProviderExchangeEntry> {
        let norm = global_ranking_provider_factory().normalize_provider_id(id);
        let snap = self.market_snapshot(window);
        snap.exchanges
            .into_iter()
            .find(|e| e.id.eq_ignore_ascii_case(&norm) || e.id.eq_ignore_ascii_case(id.trim()))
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
    real_sparkline_7d: Vec<f64>,
    chart_series: Vec<MarketChartPoint>,
    total_fleet_ships: u64,
    total_raw_token_volume: u64,
) -> ProviderExchangeEntry {
    listed_models.sort_by_key(|v| v.rank_verified_cap);
    let turns: u64 = listed_models.iter().map(|v| v.turns).sum();
    let completed_turns: u64 = listed_models.iter().map(|v| v.completed_turns).sum();
    let observed_live = turns > 0;
    let verified_token_cap: u64 = listed_models.iter().map(|v| v.verified_token_cap).sum();
    let raw_token_volume: u64 = listed_models.iter().map(|v| v.raw_token_volume).sum();

    let w_sum = turns.max(1) as f64;
    let verified_ship_rate = if observed_live {
        listed_models
            .iter()
            .map(|v| v.verified_ship_rate * v.turns as f64)
            .sum::<f64>()
            / w_sum
    } else {
        0.0
    };
    let avg_kv_cache_hit_rate = if observed_live {
        listed_models
            .iter()
            .map(|v| v.kv_cache_hit_rate * v.turns as f64)
            .sum::<f64>()
            / w_sum
    } else {
        0.0
    };
    let median_p50_ms = if observed_live {
        (listed_models
            .iter()
            .map(|v| v.p50_ms as f64 * v.turns as f64)
            .sum::<f64>()
            / w_sum)
            .round() as u64
    } else {
        0
    };
    let median_ttft_ms = if observed_live {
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
        (completed_turns as f64 / total_fleet_ships as f64) * 100.0
    } else {
        0.0
    };
    let raw_token_share_pct = if total_raw_token_volume > 0 {
        (raw_token_volume as f64 / total_raw_token_volume as f64) * 100.0
    } else {
        0.0
    };
    let share_illusion_delta_pct = verified_ship_share_pct - raw_token_share_pct;

    let metered_usd_total: f64 = listed_models
        .iter()
        .filter_map(|v| v.cost_per_run_usd.map(|c| c * v.turns as f64))
        .sum();
    let waste_vals: Vec<f64> = listed_models
        .iter()
        .filter_map(|v| v.failure_waste_tax_pct)
        .collect();
    let failure_waste_tax_pct = if waste_vals.is_empty() {
        None
    } else {
        Some(waste_vals.iter().sum::<f64>() / waste_vals.len() as f64)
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
        failure_waste_tax_pct,
        sparkline_7d,
        sparkline_tone: tone.to_string(),
        chart_series,
        listed_models,
        catalog_model_ids,
    }
}

fn build_market_categories(
    assets: &[CanonicalModelAsset],
    exchanges: &[ProviderExchangeEntry],
    total_verified_token_cap: u64,
    global_sparkline: &[f64],
) -> Vec<MarketCategorySummary> {
    struct CategorySpec<'a> {
        slug: &'a str,
        name: &'a str,
        tagline: &'a str,
        kind: &'a str,
        asset_pred: Box<dyn Fn(&CanonicalModelAsset) -> bool + 'a>,
        exchange_pred: Box<dyn Fn(&ProviderExchangeEntry) -> bool + 'a>,
    }

    let specs: Vec<CategorySpec<'_>> = vec![
        CategorySpec {
            slug: "frontier-labs",
            name: "Frontier Direct Labs",
            tagline: "First-party model providers serving flagship coding and reasoning endpoints directly.",
            kind: "tier",
            asset_pred: Box::new(|a| {
                a.primary_provider_tier == RankingProviderTier::Flagship
                    || a.venues
                        .iter()
                        .any(|v| v.provider_tier == RankingProviderTier::Flagship)
            }),
            exchange_pred: Box::new(|e| e.tier == RankingProviderTier::Flagship),
        },
        CategorySpec {
            slug: "subscription-transports",
            name: "Subscription Transports",
            tagline: "Seat-billed IDE and CLI coding agents (Codex, Claude Code, Copilot, Cursor).",
            kind: "tier",
            asset_pred: Box::new(|a| {
                a.billing_mode == "subscription"
                    || a.primary_provider_tier == RankingProviderTier::SubscriptionHub
                    || a.venues.iter().any(|v| {
                        v.billing_mode == "subscription"
                            || v.provider_tier == RankingProviderTier::SubscriptionHub
                    })
            }),
            exchange_pred: Box::new(|e| e.tier == RankingProviderTier::SubscriptionHub),
        },
        CategorySpec {
            slug: "fast-routers",
            name: "Multi-Model Fast Routers",
            tagline: "Low-latency inference clouds and multi-provider routing layers (OpenRouter, Groq, Cerebras, Together).",
            kind: "tier",
            asset_pred: Box::new(|a| {
                a.primary_provider_tier == RankingProviderTier::FastRouter
                    || a.venues
                        .iter()
                        .any(|v| v.provider_tier == RankingProviderTier::FastRouter)
            }),
            exchange_pred: Box::new(|e| e.tier == RankingProviderTier::FastRouter),
        },
        CategorySpec {
            slug: "local-sovereign",
            name: "Local & Sovereign ($0)",
            tagline: "Zero-marginal-cost local weights running on Ollama, LM Studio, vLLM, and Apple Silicon.",
            kind: "tier",
            asset_pred: Box::new(|a| a.is_local || a.venues.iter().any(|v| v.is_local)),
            exchange_pred: Box::new(|e| e.is_local || e.tier == RankingProviderTier::LocalCustom),
        },
        CategorySpec {
            slug: "efficiency-leaders",
            name: "Efficiency Leaders",
            tagline: "Models combining >=78% verified ship rates with disciplined token budgets and fast turnaround.",
            kind: "efficiency",
            asset_pred: Box::new(|a| {
                a.efficiency_quadrant == EfficiencyQuadrant::EfficiencyLeader
                    || a.efficiency_quadrant == EfficiencyQuadrant::LocalValue
            }),
            exchange_pred: Box::new(|e| e.observed_live && e.verified_ship_rate >= 0.78),
        },
        CategorySpec {
            slug: "kv-cache-champions",
            name: "KV-Cache Prefix Champions",
            tagline: "High-reuse coding models sustaining >=50% prompt-cache hit rates to slash fresh input spend.",
            kind: "economics",
            asset_pred: Box::new(|a| a.kv_cache_hit_rate >= 0.50),
            exchange_pred: Box::new(|e| e.observed_live && e.avg_kv_cache_hit_rate >= 0.50),
        },
        CategorySpec {
            slug: "multi-venue-arbitrage",
            name: "Multi-Venue Arbitrage",
            tagline: "Canonical models actively traded across 2+ inference exchanges with observable cost/latency spreads.",
            kind: "arbitrage",
            asset_pred: Box::new(|a| a.venue_count >= 2),
            exchange_pred: Box::new(|e| e.observed_live && e.active_models_count >= 1),
        },
    ];

    let mut out = Vec::with_capacity(specs.len());
    for spec in specs {
        let matched_assets: Vec<&CanonicalModelAsset> =
            assets.iter().filter(|a| (spec.asset_pred)(a)).collect();
        let matched_exchanges: Vec<&ProviderExchangeEntry> = exchanges
            .iter()
            .filter(|e| (spec.exchange_pred)(e))
            .collect();

        let verified_token_cap: u64 = matched_assets.iter().map(|a| a.verified_token_cap).sum();
        let raw_token_volume: u64 = matched_assets.iter().map(|a| a.raw_token_volume).sum();
        let turns: u64 = matched_assets.iter().map(|a| a.turns).sum();
        let w_sum = turns.max(1) as f64;
        let verified_ship_rate = if turns > 0 {
            matched_assets
                .iter()
                .map(|a| a.verified_ship_rate * a.turns as f64)
                .sum::<f64>()
                / w_sum
        } else {
            0.0
        };
        let avg_kv_cache_hit_rate = if turns > 0 {
            matched_assets
                .iter()
                .map(|a| a.kv_cache_hit_rate * a.turns as f64)
                .sum::<f64>()
                / w_sum
        } else {
            0.0
        };
        let median_p50_ms = if turns > 0 {
            (matched_assets
                .iter()
                .map(|a| a.p50_ms as f64 * a.turns as f64)
                .sum::<f64>()
                / w_sum)
                .round() as u64
        } else {
            0
        };
        let verified_cap_share_pct = if total_verified_token_cap > 0 {
            (verified_token_cap as f64 / total_verified_token_cap as f64) * 100.0
        } else {
            0.0
        };

        let mut top_sorted = matched_assets.clone();
        top_sorted.sort_by(|a, b| b.verified_token_cap.cmp(&a.verified_token_cap));
        let top_assets: Vec<CategoryTopAsset> = top_sorted
            .iter()
            .take(3)
            .map(|a| CategoryTopAsset {
                slug: a.slug.clone(),
                display_name: a.display_name.clone(),
                ticker: a.ticker.clone(),
                provider_monogram: a.primary_provider_monogram.clone(),
                provider_color: a.primary_provider_color.clone(),
                verified_token_cap: a.verified_token_cap,
            })
            .collect();

        let sparkline_7d = top_sorted
            .first()
            .map(|a| a.sparkline_7d.clone())
            .filter(|s| s.len() >= 2)
            .unwrap_or_else(|| global_sparkline.to_vec());
        let spark_delta = if sparkline_7d.len() >= 2 {
            sparkline_7d[sparkline_7d.len() - 1] - sparkline_7d[0]
        } else {
            0.0
        };
        let tone = if turns == 0 {
            "flat"
        } else {
            sparkline_tone(spark_delta, verified_ship_rate, verified_ship_rate * 100.0)
        };

        out.push(MarketCategorySummary {
            slug: spec.slug.to_string(),
            name: spec.name.to_string(),
            tagline: spec.tagline.to_string(),
            kind: spec.kind.to_string(),
            verified_token_cap,
            verified_cap_share_pct,
            raw_token_volume,
            turns,
            verified_ship_rate,
            avg_kv_cache_hit_rate,
            median_p50_ms,
            asset_count: matched_assets.len(),
            live_providers_count: matched_exchanges.iter().filter(|e| e.observed_live).count(),
            catalog_providers_count: matched_exchanges.len(),
            top_assets,
            sparkline_7d,
            sparkline_tone: tone.to_string(),
        });
    }

    out.sort_by(|a, b| {
        b.verified_token_cap
            .cmp(&a.verified_token_cap)
            .then(b.turns.cmp(&a.turns))
            .then(b.catalog_providers_count.cmp(&a.catalog_providers_count))
            .then(a.name.cmp(&b.name))
    });
    out
}

#[derive(Default)]
struct HarnessProviderAccum {
    display_name: String,
    monogram: String,
    color_hex: String,
    wire_protocol: String,
    turns: u64,
    completed_turns: u64,
    prompt_tokens: u64,
    cached_tokens: u64,
    completion_tokens: u64,
    durations_ms: Vec<u64>,
    model_slugs: BTreeSet<String>,
}

#[derive(Default)]
struct HarnessPairAccum {
    provider: String,
    provider_display_name: String,
    provider_monogram: String,
    provider_color: String,
    model_slug: String,
    model_display_name: String,
    model_ticker: String,
    turns: u64,
    completed_turns: u64,
    prompt_tokens: u64,
    cached_tokens: u64,
    completion_tokens: u64,
    verified_lines_changed: u64,
    durations_ms: Vec<u64>,
}

#[derive(Default)]
struct HarnessAccum {
    turns: u64,
    completed_turns: u64,
    failed_or_undone: u64,
    fresh_prompt_tokens: u64,
    cached_prompt_tokens: u64,
    completion_tokens: u64,
    reasoning_tokens: u64,
    verified_lines_changed: u64,
    metered_usd_total: f64,
    durations_ms: Vec<u64>,
    providers: HashMap<String, HarnessProviderAccum>,
    pairs: HashMap<(String, String), HarnessPairAccum>,
    day_buckets: BTreeMap<u64, BucketAccum>,
    hour_buckets: BTreeMap<u64, BucketAccum>,
    fine_buckets: BTreeMap<u64, BucketAccum>,
    first_seen_at_ms: Option<u64>,
    last_seen_at_ms: Option<u64>,
}

fn percentile_u64(sorted: &[u64], pct: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len().saturating_sub(1) as f64) * pct.clamp(0.0, 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn build_market_harnesses(
    events: &[TelemetryEvent],
    provider_factory: &crate::domain::RankingProviderFactory,
) -> Vec<MarketHarnessSummary> {
    let harness_factory = global_ranking_harness_factory();
    let mut grouped: HashMap<String, HarnessAccum> = HashMap::new();

    for ev in events {
        let h_id = harness_factory.normalize_harness_id(&ev.harness);
        let acc = grouped.entry(h_id).or_default();
        acc.turns += 1;

        let shipped = ev.execution.outcome == TurnOutcome::Completed
            && !ev.safety.cas_undo_invoked
            && (!ev.safety.ci_gate_ran || ev.safety.ci_gate_passed);
        let ev_lines = if shipped {
            (ev.safety.lines_added + ev.safety.lines_removed) as u64
        } else {
            0
        };
        if shipped {
            acc.completed_turns += 1;
            acc.verified_lines_changed = acc.verified_lines_changed.saturating_add(ev_lines);
        } else {
            acc.failed_or_undone += 1;
        }

        let cached = ev.tokens.cached_prompt_tokens.min(ev.tokens.prompt_tokens);
        let fresh = ev.tokens.prompt_tokens.saturating_sub(cached);

        acc.fresh_prompt_tokens = acc.fresh_prompt_tokens.saturating_add(fresh);
        acc.cached_prompt_tokens = acc.cached_prompt_tokens.saturating_add(cached);
        acc.completion_tokens = acc
            .completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
        acc.reasoning_tokens = acc
            .reasoning_tokens
            .saturating_add(ev.tokens.reasoning_tokens);
        if let Some(usd) = ev.tokens.estimated_usd {
            if usd.is_finite() && usd >= 0.0 {
                acc.metered_usd_total += usd;
            }
        }
        if ev.execution.duration_ms > 0 {
            acc.durations_ms.push(ev.execution.duration_ms);
        }

        let norm_p = provider_factory.normalize_provider_id(&ev.provider);
        let resolved_m = provider_factory.resolve_model(&norm_p, &ev.model);
        let slug = canonical_model_slug(&resolved_m.model_id);
        let display_name = canonical_model_display_name(&resolved_m.model_display_name);
        let ticker = derive_model_ticker(&norm_p, &resolved_m.model_id);

        let prov_acc =
            acc.providers
                .entry(norm_p.clone())
                .or_insert_with(|| HarnessProviderAccum {
                    display_name: resolved_m.provider_display_name.clone(),
                    monogram: resolved_m.provider_monogram.clone(),
                    color_hex: resolved_m.provider_color.clone(),
                    wire_protocol: resolved_m.wire_protocol.as_str().to_string(),
                    ..Default::default()
                });
        prov_acc.turns += 1;
        if shipped {
            prov_acc.completed_turns += 1;
        }
        prov_acc.prompt_tokens = prov_acc
            .prompt_tokens
            .saturating_add(ev.tokens.prompt_tokens);
        prov_acc.cached_tokens = prov_acc.cached_tokens.saturating_add(cached);
        prov_acc.completion_tokens = prov_acc
            .completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
        if ev.execution.duration_ms > 0 {
            prov_acc.durations_ms.push(ev.execution.duration_ms);
        }
        prov_acc.model_slugs.insert(slug.clone());

        let pair_acc = acc
            .pairs
            .entry((norm_p.clone(), slug.clone()))
            .or_insert_with(|| HarnessPairAccum {
                provider: norm_p.clone(),
                provider_display_name: resolved_m.provider_display_name.clone(),
                provider_monogram: resolved_m.provider_monogram.clone(),
                provider_color: resolved_m.provider_color.clone(),
                model_slug: slug.clone(),
                model_display_name: display_name.clone(),
                model_ticker: ticker.clone(),
                ..Default::default()
            });
        pair_acc.turns += 1;
        if shipped {
            pair_acc.completed_turns += 1;
            pair_acc.verified_lines_changed =
                pair_acc.verified_lines_changed.saturating_add(ev_lines);
        }
        pair_acc.prompt_tokens = pair_acc
            .prompt_tokens
            .saturating_add(ev.tokens.prompt_tokens);
        pair_acc.cached_tokens = pair_acc.cached_tokens.saturating_add(cached);
        pair_acc.completion_tokens = pair_acc
            .completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
        if ev.execution.duration_ms > 0 {
            pair_acc.durations_ms.push(ev.execution.duration_ms);
        }

        let day_bucket = (ev.timestamp_ms / (24 * 3_600_000)) * (24 * 3_600_000);
        let hour_bucket = (ev.timestamp_ms / 3_600_000) * 3_600_000;
        let fine_bucket = (ev.timestamp_ms / 600_000) * 600_000;
        acc.day_buckets.entry(day_bucket).or_default().record(ev);
        acc.hour_buckets.entry(hour_bucket).or_default().record(ev);
        acc.fine_buckets.entry(fine_bucket).or_default().record(ev);

        acc.first_seen_at_ms = Some(match acc.first_seen_at_ms {
            Some(prev) => prev.min(ev.timestamp_ms),
            None => ev.timestamp_ms,
        });
        acc.last_seen_at_ms = Some(match acc.last_seen_at_ms {
            Some(prev) => prev.max(ev.timestamp_ms),
            None => ev.timestamp_ms,
        });
    }

    let mut total_raw_all: u64 = 0;
    let mut total_cap_all: u64 = 0;
    let mut raw_entries: Vec<MarketHarnessSummary> = Vec::new();
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();

    for desc in harness_factory.catalog() {
        seen_ids.insert(desc.id.clone());
        let entry = materialize_harness_summary(
            desc.id.clone(),
            desc.display_name,
            desc.monogram,
            desc.color_hex,
            desc.category,
            desc.category_slug,
            desc.sync_transport,
            desc.provider_strategy,
            desc.provider_strategy_label,
            desc.native_providers,
            desc.supports_byok,
            desc.supports_local_models,
            desc.config_path,
            desc.summary,
            grouped.remove(&desc.id),
        );
        total_raw_all = total_raw_all.saturating_add(entry.raw_token_volume);
        total_cap_all = total_cap_all.saturating_add(entry.verified_token_cap);
        raw_entries.push(entry);
    }

    for (custom_id, acc) in grouped {
        if seen_ids.contains(&custom_id) {
            continue;
        }
        let meta = harness_factory.resolve(&custom_id);
        let entry = materialize_harness_summary(
            meta.id,
            meta.display_name,
            meta.monogram,
            meta.color_hex,
            meta.category,
            meta.category_slug,
            meta.sync_transport,
            meta.provider_strategy,
            meta.provider_strategy_label,
            meta.native_providers,
            meta.supports_byok,
            meta.supports_local_models,
            meta.config_path,
            meta.summary,
            Some(acc),
        );
        total_raw_all = total_raw_all.saturating_add(entry.raw_token_volume);
        total_cap_all = total_cap_all.saturating_add(entry.verified_token_cap);
        raw_entries.push(entry);
    }

    for entry in &mut raw_entries {
        entry.raw_token_share_pct = if total_raw_all > 0 {
            ((entry.raw_token_volume as f64 / total_raw_all as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        entry.verified_cap_share_pct = if total_cap_all > 0 {
            ((entry.verified_token_cap as f64 / total_cap_all as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };
    }

    raw_entries.sort_by(|a, b| {
        b.observed_live
            .cmp(&a.observed_live)
            .then(b.raw_token_volume.cmp(&a.raw_token_volume))
            .then(b.verified_token_cap.cmp(&a.verified_token_cap))
            .then(b.turns.cmp(&a.turns))
            .then(a.display_name.cmp(&b.display_name))
    });

    let mut live_rank = 0usize;
    for entry in &mut raw_entries {
        if entry.observed_live {
            live_rank += 1;
            entry.rank_harness = Some(live_rank);
        } else {
            entry.rank_harness = None;
        }
    }

    raw_entries
}

#[allow(clippy::too_many_arguments)]
fn materialize_harness_summary(
    id: String,
    display_name: String,
    monogram: String,
    color_hex: String,
    category: String,
    category_slug: String,
    sync_transport: String,
    provider_strategy: String,
    provider_strategy_label: String,
    native_providers: Vec<String>,
    supports_byok: bool,
    supports_local_models: bool,
    config_path: String,
    summary: String,
    acc_opt: Option<HarnessAccum>,
) -> MarketHarnessSummary {
    let Some(mut acc) = acc_opt else {
        return MarketHarnessSummary {
            id,
            display_name,
            monogram,
            color_hex,
            category,
            category_slug,
            sync_transport,
            provider_strategy,
            provider_strategy_label,
            native_providers,
            supports_byok,
            supports_local_models,
            config_path,
            summary,
            observed_live: false,
            rank_harness: None,
            turns: 0,
            completed_turns: 0,
            verified_ship_rate: 0.0,
            verified_token_cap: 0,
            verified_cap_share_pct: 0.0,
            raw_token_volume: 0,
            raw_token_share_pct: 0.0,
            fresh_prompt_tokens: 0,
            cached_prompt_tokens: 0,
            completion_tokens: 0,
            reasoning_tokens: 0,
            avg_kv_cache_hit_rate: 0.0,
            median_p50_ms: 0,
            p95_ms: 0,
            verified_lines_changed: 0,
            tokens_per_turn: 0,
            velocity_score: 0.0,
            failure_waste_tax_pct: None,
            metered_usd_total: 0.0,
            unique_models_count: 0,
            unique_providers_count: 0,
            top_models: Vec::new(),
            top_providers: Vec::new(),
            provider_breakdown: Vec::new(),
            provider_model_matrix: Vec::new(),
            chart_series: Vec::new(),
            first_seen_at_ms: None,
            last_seen_at_ms: None,
        };
    };

    let observed_live = acc.turns > 0;
    let prompt_total = acc
        .fresh_prompt_tokens
        .saturating_add(acc.cached_prompt_tokens);
    let raw_token_volume = prompt_total.saturating_add(acc.completion_tokens);
    let verified_ship_rate = if observed_live {
        acc.completed_turns as f64 / acc.turns as f64
    } else {
        0.0
    };
    let avg_kv_cache_hit_rate = if prompt_total > 0 {
        acc.cached_prompt_tokens as f64 / prompt_total as f64
    } else {
        0.0
    };

    acc.durations_ms.sort_unstable();
    let median_p50_ms = percentile_u64(&acc.durations_ms, 0.50);
    let p95_ms = percentile_u64(&acc.durations_ms, 0.95);
    let tokens_per_turn = if observed_live {
        raw_token_volume / acc.turns
    } else {
        0
    };

    let failure_waste_tax_pct = if observed_live {
        Some(((acc.failed_or_undone as f64 / acc.turns as f64) * 1000.0).round() / 10.0)
    } else {
        None
    };

    let speed_factor = if median_p50_ms == 0 {
        0.5
    } else {
        (1.0 - ((median_p50_ms as f64).min(60_000.0) / 60_000.0)).clamp(0.05, 1.0)
    };
    let velocity_score = if observed_live {
        (((verified_ship_rate * 55.0 + avg_kv_cache_hit_rate * 25.0 + speed_factor * 20.0)
            .clamp(0.0, 100.0))
            * 10.0)
            .round()
            / 10.0
    } else {
        0.0
    };
    let vel_mult = 0.5 + 0.5 * (velocity_score / 100.0);
    let verified_token_cap =
        ((raw_token_volume as f64) * verified_ship_rate * vel_mult).round() as u64;

    let mut provider_breakdown: Vec<HarnessProviderShare> = acc
        .providers
        .into_iter()
        .map(|(prov_id, mut p)| {
            let p_raw = p.prompt_tokens.saturating_add(p.completion_tokens);
            let p_ship = if p.turns > 0 {
                p.completed_turns as f64 / p.turns as f64
            } else {
                0.0
            };
            let p_cache = if p.prompt_tokens > 0 {
                p.cached_tokens as f64 / p.prompt_tokens as f64
            } else {
                0.0
            };
            p.durations_ms.sort_unstable();
            let p_p50 = percentile_u64(&p.durations_ms, 0.50);
            let p_speed = if p_p50 == 0 {
                0.5
            } else {
                (1.0 - ((p_p50 as f64).min(60_000.0) / 60_000.0)).clamp(0.05, 1.0)
            };
            let p_vel = (p_ship * 55.0 + p_cache * 25.0 + p_speed * 20.0).clamp(0.0, 100.0);
            let p_cap = ((p_raw as f64) * p_ship * (0.5 + 0.5 * (p_vel / 100.0))).round() as u64;
            let p_share = if raw_token_volume > 0 {
                ((p_raw as f64 / raw_token_volume as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            HarnessProviderShare {
                provider: prov_id,
                provider_display_name: p.display_name,
                provider_monogram: p.monogram,
                provider_color: p.color_hex,
                wire_protocol: p.wire_protocol,
                turns: p.turns,
                completed_turns: p.completed_turns,
                verified_ship_rate: p_ship,
                raw_token_volume: p_raw,
                raw_token_share_pct: p_share,
                verified_token_cap: p_cap,
                avg_kv_cache_hit_rate: p_cache,
                median_p50_ms: p_p50,
                unique_models_count: p.model_slugs.len(),
            }
        })
        .collect();
    provider_breakdown.sort_by(|a, b| {
        b.raw_token_volume
            .cmp(&a.raw_token_volume)
            .then(b.turns.cmp(&a.turns))
            .then(a.provider.cmp(&b.provider))
    });
    let unique_providers_count = provider_breakdown.len();
    let top_providers: Vec<String> = provider_breakdown
        .iter()
        .take(3)
        .map(|p| p.provider.clone())
        .collect();

    let mut distinct_models = BTreeSet::new();
    let mut provider_model_matrix: Vec<HarnessProviderModelPair> = acc
        .pairs
        .into_values()
        .map(|mut pair| {
            distinct_models.insert(pair.model_slug.clone());
            let m_raw = pair.prompt_tokens.saturating_add(pair.completion_tokens);
            let m_ship = if pair.turns > 0 {
                pair.completed_turns as f64 / pair.turns as f64
            } else {
                0.0
            };
            let m_cache = if pair.prompt_tokens > 0 {
                pair.cached_tokens as f64 / pair.prompt_tokens as f64
            } else {
                0.0
            };
            pair.durations_ms.sort_unstable();
            let m_p50 = percentile_u64(&pair.durations_ms, 0.50);
            let m_speed = if m_p50 == 0 {
                0.5
            } else {
                (1.0 - ((m_p50 as f64).min(60_000.0) / 60_000.0)).clamp(0.05, 1.0)
            };
            let m_vel = (m_ship * 55.0 + m_cache * 25.0 + m_speed * 20.0).clamp(0.0, 100.0);
            let m_cap = ((m_raw as f64) * m_ship * (0.5 + 0.5 * (m_vel / 100.0))).round() as u64;
            let m_share = if raw_token_volume > 0 {
                ((m_raw as f64 / raw_token_volume as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            HarnessProviderModelPair {
                key: format!("{}:{}", pair.provider, pair.model_slug),
                provider: pair.provider,
                provider_display_name: pair.provider_display_name,
                provider_monogram: pair.provider_monogram,
                provider_color: pair.provider_color,
                model_slug: pair.model_slug,
                model_display_name: pair.model_display_name,
                model_ticker: pair.model_ticker,
                turns: pair.turns,
                completed_turns: pair.completed_turns,
                verified_ship_rate: m_ship,
                raw_token_volume: m_raw,
                raw_token_share_pct: m_share,
                verified_token_cap: m_cap,
                avg_kv_cache_hit_rate: m_cache,
                median_p50_ms: m_p50,
                verified_lines_changed: pair.verified_lines_changed,
            }
        })
        .collect();
    provider_model_matrix.sort_by(|a, b| {
        b.raw_token_volume
            .cmp(&a.raw_token_volume)
            .then(b.turns.cmp(&a.turns))
            .then(a.key.cmp(&b.key))
    });
    let unique_models_count = distinct_models.len();

    let top_models: Vec<HarnessTopModel> = provider_model_matrix
        .iter()
        .take(4)
        .map(|pm| HarnessTopModel {
            slug: pm.model_slug.clone(),
            display_name: pm.model_display_name.clone(),
            ticker: pm.model_ticker.clone(),
            provider: pm.provider.clone(),
            provider_display_name: pm.provider_display_name.clone(),
            raw_token_volume: pm.raw_token_volume,
            raw_token_share_pct: pm.raw_token_share_pct,
            turns: pm.turns,
        })
        .collect();

    let chart_series = select_adaptive_chart_series(
        Some(&acc.day_buckets),
        Some(&acc.hour_buckets),
        Some(&acc.fine_buckets),
    );

    MarketHarnessSummary {
        id,
        display_name,
        monogram,
        color_hex,
        category,
        category_slug,
        sync_transport,
        provider_strategy,
        provider_strategy_label,
        native_providers,
        supports_byok,
        supports_local_models,
        config_path,
        summary,
        observed_live,
        rank_harness: None,
        turns: acc.turns,
        completed_turns: acc.completed_turns,
        verified_ship_rate,
        verified_token_cap,
        verified_cap_share_pct: 0.0,
        raw_token_volume,
        raw_token_share_pct: 0.0,
        fresh_prompt_tokens: acc.fresh_prompt_tokens,
        cached_prompt_tokens: acc.cached_prompt_tokens,
        completion_tokens: acc.completion_tokens,
        reasoning_tokens: acc.reasoning_tokens,
        avg_kv_cache_hit_rate,
        median_p50_ms,
        p95_ms,
        verified_lines_changed: acc.verified_lines_changed,
        tokens_per_turn,
        velocity_score,
        failure_waste_tax_pct,
        metered_usd_total: (acc.metered_usd_total * 10_000.0).round() / 10_000.0,
        unique_models_count,
        unique_providers_count,
        top_models,
        top_providers,
        provider_breakdown,
        provider_model_matrix,
        chart_series,
        first_seen_at_ms: acc.first_seen_at_ms,
        last_seen_at_ms: acc.last_seen_at_ms,
    }
}
