// [LAYER: CORE]
//! CoinMarketCap-style AI Model Tokenomics, Exchanges, Categories, Harnesses & Methods Engine.
//!
//! Broken down into focused submodules:
//! - `snapshot`: unified `market_snapshot` builder, venue/asset ranking & exchanges hub
//! - `harnesses`: `market_harnesses` & bidirectional Harness x Provider x Model matrix
//! - `methods`: `market_methods` attribution/category/transport rollups & striped pool stats
//! - `categories`: `market_categories` taxonomy builder
//! - `analytics`: movers, signals, protocols, MEOW-10 index & asset/provider lookups

mod analytics;
mod categories;
mod harnesses;
mod methods;
mod snapshot;
mod trends;

pub use self::trends::is_valid_harness_trend_slug;

use std::collections::BTreeMap;

use crate::domain::{
    EfficiencyQuadrant, MarketChartPoint, ModelRankingEntry, ModelRunEconomics, TelemetryEvent,
    TurnOutcome, VelocitySentimentIndex,
};

#[derive(Default)]
pub(super) struct BucketAccum {
    turns: u64,
    verified_ships: u64,
    prompt_tokens: u64,
    cached_tokens: u64,
    completion_tokens: u64,
    total_duration_ms: u64,
    durations_ms: Vec<u64>,
}

impl BucketAccum {
    pub(super) fn record(&mut self, ev: &TelemetryEvent) {
        self.turns += 1;
        let shipped = ev.execution.outcome == TurnOutcome::Completed
            && !ev.safety.cas_undo_invoked
            && (!ev.safety.ci_gate_ran || ev.safety.ci_gate_passed);
        if shipped {
            self.verified_ships += 1;
        }
        let cached_clamped = ev.tokens.cached_prompt_tokens.min(ev.tokens.prompt_tokens);
        self.prompt_tokens = self.prompt_tokens.saturating_add(ev.tokens.prompt_tokens);
        self.cached_tokens = self.cached_tokens.saturating_add(cached_clamped);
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

pub(super) fn select_adaptive_chart_series(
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

pub(super) fn bucket_series_to_sparkline(
    buckets: &BTreeMap<u64, BucketAccum>,
    max_points: usize,
) -> Vec<f64> {
    if buckets.is_empty() {
        return Vec::new();
    }
    let vals: Vec<f64> = buckets.values().map(BucketAccum::velocity_proxy).collect();
    if vals.len() <= max_points {
        return vals;
    }
    vals[vals.len().saturating_sub(max_points)..].to_vec()
}

pub(super) fn classify_billing(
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

pub(super) fn infer_quadrant(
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

pub(super) fn fallback_pillar_sparkline(entry: &ModelRankingEntry) -> Vec<f64> {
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

pub(super) fn sparkline_tone(delta: f64, ship_rate: f64, velocity: f64) -> &'static str {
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

pub(super) fn compute_sentiment(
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
