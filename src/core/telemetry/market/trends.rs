// [LAYER: CORE]
//! Server-side Pareto frontier computation & live capture-source aggregation for
//! `/api/market/v1/harnesses/trends` and `/api/market/v1/harnesses/trends/:trend`.

use chrono::Utc;

use crate::core::telemetry::kernel::TelemetryKernel;
use crate::core::telemetry::market::harnesses::detect_event_telemetry_channel;
use crate::domain::{
    HarnessProviderModelPair, HarnessTrendSummary, HarnessTrendTelemetrySources,
    MarketHarnessSummary, MarketHarnessTrendsResponse, RankingWindow,
    MARKET_HARNESS_TRENDS_SCHEMA_V1,
};

#[derive(Clone, Copy)]
struct TrendDefinition {
    slug: &'static str,
    default_y: &'static str,
    default_x: &'static str,
    x_lower_is_better: bool,
    y_higher_is_better: bool,
    default_x_scale: &'static str,
    require_positive_x_for_frontier: bool,
}

const TREND_DEFS: &[TrendDefinition] = &[
    TrendDefinition {
        slug: "frontier",
        default_y: "velocity_score",
        default_x: "cost_per_turn_usd",
        x_lower_is_better: true,
        y_higher_is_better: true,
        default_x_scale: "log",
        require_positive_x_for_frontier: true,
    },
    TrendDefinition {
        slug: "latency",
        default_y: "verified_ship_rate_pct",
        default_x: "median_p50_ms",
        x_lower_is_better: true,
        y_higher_is_better: true,
        default_x_scale: "log",
        require_positive_x_for_frontier: true,
    },
    TrendDefinition {
        slug: "cache",
        default_y: "kv_cache_pct",
        default_x: "tokens_per_turn",
        x_lower_is_better: true,
        y_higher_is_better: true,
        default_x_scale: "log",
        require_positive_x_for_frontier: true,
    },
    TrendDefinition {
        slug: "volume",
        default_y: "verified_token_cap",
        default_x: "raw_token_volume",
        x_lower_is_better: false,
        y_higher_is_better: true,
        default_x_scale: "log",
        require_positive_x_for_frontier: true,
    },
    TrendDefinition {
        slug: "ecosystem",
        default_y: "velocity_score",
        default_x: "unique_models_count",
        x_lower_is_better: false,
        y_higher_is_better: true,
        default_x_scale: "linear",
        require_positive_x_for_frontier: false,
    },
    TrendDefinition {
        slug: "plumbing",
        default_y: "qat_verified_ships_per_active_hour",
        default_x: "orchestration_p50_ms",
        x_lower_is_better: true,
        y_higher_is_better: true,
        default_x_scale: "log",
        require_positive_x_for_frontier: true,
    },
    TrendDefinition {
        slug: "throughput",
        default_y: "qat_verified_ships_per_active_hour",
        default_x: "provider_wait_p50_ms",
        x_lower_is_better: true,
        y_higher_is_better: true,
        default_x_scale: "log",
        require_positive_x_for_frontier: true,
    },
];

pub fn is_valid_harness_trend_slug(slug: &str) -> bool {
    TREND_DEFS
        .iter()
        .any(|d| d.slug.eq_ignore_ascii_case(slug.trim()))
}

fn harness_metric_value(h: &MarketHarnessSummary, key: &str) -> Option<f64> {
    match key {
        "velocity_score" => Some(h.velocity_score),
        "verified_ship_rate_pct" => Some((h.verified_ship_rate * 100.0).clamp(0.0, 100.0)),
        "kv_cache_pct" => Some((h.avg_kv_cache_hit_rate * 100.0).clamp(0.0, 100.0)),
        "cost_per_turn_usd" => h.cost_per_turn_usd,
        "median_p50_ms" => (h.median_p50_ms > 0).then_some(h.median_p50_ms as f64),
        "p95_ms" => (h.p95_ms > 0).then_some(h.p95_ms as f64),
        "tokens_per_turn" => (h.tokens_per_turn > 0).then_some(h.tokens_per_turn as f64),
        "verified_token_cap" => (h.verified_token_cap > 0).then_some(h.verified_token_cap as f64),
        "raw_token_volume" => (h.raw_token_volume > 0).then_some(h.raw_token_volume as f64),
        "turns" => (h.turns > 0).then_some(h.turns as f64),
        "unique_models_count" => Some(h.unique_models_count as f64),
        "failure_waste_tax_pct" => h.failure_waste_tax_pct,
        "plumbing_score" => {
            (h.attribution.plumbing_score > 0.0).then_some(h.attribution.plumbing_score)
        }
        "orchestration_p50_ms" => h
            .attribution
            .orchestration_p50_ms
            .filter(|&v| v > 0)
            .map(|v| v as f64),
        "dispatch_p50_ms" => h
            .attribution
            .dispatch_p50_ms
            .filter(|&v| v > 0)
            .map(|v| v as f64),
        "provider_wait_p50_ms" => h
            .attribution
            .provider_wait_p50_ms
            .filter(|&v| v > 0)
            .map(|v| v as f64),
        "qat_verified_ships_per_active_hour" => (h.attribution.qat_verified_ships_per_active_hour
            > 0.0)
            .then_some(h.attribution.qat_verified_ships_per_active_hour),
        "turns_per_active_hour" => (h.attribution.turns_per_active_hour > 0.0)
            .then_some(h.attribution.turns_per_active_hour),
        "plumbing_speedup_vs_fleet" => h.attribution.plumbing_speedup_vs_fleet,
        _ => None,
    }
    .filter(|v| v.is_finite())
}

fn pair_metric_value(p: &HarnessProviderModelPair, key: &str) -> Option<f64> {
    match key {
        "velocity_score" => Some(p.velocity_score),
        "verified_ship_rate_pct" => Some((p.verified_ship_rate * 100.0).clamp(0.0, 100.0)),
        "kv_cache_pct" => Some((p.avg_kv_cache_hit_rate * 100.0).clamp(0.0, 100.0)),
        "cost_per_turn_usd" => p.cost_per_turn_usd,
        "median_p50_ms" => (p.median_p50_ms > 0).then_some(p.median_p50_ms as f64),
        "p95_ms" => (p.p95_ms > 0).then_some(p.p95_ms as f64),
        "tokens_per_turn" => (p.tokens_per_turn > 0).then_some(p.tokens_per_turn as f64),
        "verified_token_cap" => (p.verified_token_cap > 0).then_some(p.verified_token_cap as f64),
        "raw_token_volume" => (p.raw_token_volume > 0).then_some(p.raw_token_volume as f64),
        "turns" => (p.turns > 0).then_some(p.turns as f64),
        "unique_models_count" => Some(1.0),
        "failure_waste_tax_pct" => p.failure_waste_tax_pct,
        "plumbing_score" => {
            (p.attribution.plumbing_score > 0.0).then_some(p.attribution.plumbing_score)
        }
        "orchestration_p50_ms" => p
            .attribution
            .orchestration_p50_ms
            .filter(|&v| v > 0)
            .map(|v| v as f64),
        "dispatch_p50_ms" => p
            .attribution
            .dispatch_p50_ms
            .filter(|&v| v > 0)
            .map(|v| v as f64),
        "provider_wait_p50_ms" => p
            .attribution
            .provider_wait_p50_ms
            .filter(|&v| v > 0)
            .map(|v| v as f64),
        "qat_verified_ships_per_active_hour" => (p.attribution.qat_verified_ships_per_active_hour
            > 0.0)
            .then_some(p.attribution.qat_verified_ships_per_active_hour),
        "turns_per_active_hour" => (p.attribution.turns_per_active_hour > 0.0)
            .then_some(p.attribution.turns_per_active_hour),
        "plumbing_speedup_vs_fleet" => p.attribution.plumbing_speedup_vs_fleet,
        _ => None,
    }
    .filter(|v| v.is_finite())
}

/// Exact O(n log n) Pareto frontier solver returning IDs ordered left-to-right by ascending X.
pub(crate) fn compute_pareto_frontier_ids(
    candidates: &[(String, f64, f64)],
    x_lower_is_better: bool,
    y_higher_is_better: bool,
) -> Vec<String> {
    let mut valid: Vec<(String, f64, f64)> = candidates
        .iter()
        .filter(|(_, x, y)| x.is_finite() && y.is_finite())
        .cloned()
        .collect();
    if valid.len() <= 1 {
        return valid.into_iter().map(|(id, _, _)| id).collect();
    }

    valid.sort_by(|a, b| {
        let x_ord = if x_lower_is_better {
            a.1.total_cmp(&b.1)
        } else {
            b.1.total_cmp(&a.1)
        };
        if x_ord != std::cmp::Ordering::Equal {
            return x_ord;
        }
        if y_higher_is_better {
            b.2.total_cmp(&a.2)
        } else {
            a.2.total_cmp(&b.2)
        }
    });

    let mut frontier: Vec<(String, f64, f64)> = Vec::new();
    let mut best_y = if y_higher_is_better {
        f64::NEG_INFINITY
    } else {
        f64::INFINITY
    };

    for item in valid {
        let improves = if y_higher_is_better {
            item.2 > best_y + 1e-12
        } else {
            item.2 < best_y - 1e-12
        };
        if improves {
            best_y = item.2;
            frontier.push(item);
        }
    }

    frontier.sort_by(|a, b| a.1.total_cmp(&b.1));
    frontier.into_iter().map(|(id, _, _)| id).collect()
}

fn summarize_trend(
    def: &TrendDefinition,
    observed_harnesses: &[&MarketHarnessSummary],
) -> HarnessTrendSummary {
    let mut harness_pts: Vec<(String, f64, f64)> = Vec::new();
    let mut pair_pts: Vec<(String, f64, f64)> = Vec::new();

    for h in observed_harnesses {
        if let (Some(xv), Some(yv)) = (
            harness_metric_value(h, def.default_x),
            harness_metric_value(h, def.default_y),
        ) {
            if !def.require_positive_x_for_frontier || xv > 0.0 {
                harness_pts.push((h.id.clone(), xv, yv));
            }
        }
        for pair in &h.provider_model_matrix {
            if pair.turns == 0 {
                continue;
            }
            if let (Some(xv), Some(yv)) = (
                pair_metric_value(pair, def.default_x),
                pair_metric_value(pair, def.default_y),
            ) {
                if !def.require_positive_x_for_frontier || xv > 0.0 {
                    pair_pts.push((format!("{}::{}", h.id, pair.key), xv, yv));
                }
            }
        }
    }

    let pareto_frontier_harness_ids =
        compute_pareto_frontier_ids(&harness_pts, def.x_lower_is_better, def.y_higher_is_better);
    let pareto_frontier_pair_keys =
        compute_pareto_frontier_ids(&pair_pts, def.x_lower_is_better, def.y_higher_is_better);

    HarnessTrendSummary {
        slug: def.slug.to_string(),
        default_y: def.default_y.to_string(),
        default_x: def.default_x.to_string(),
        x_better: if def.x_lower_is_better {
            "lower".to_string()
        } else {
            "higher".to_string()
        },
        y_better: if def.y_higher_is_better {
            "higher".to_string()
        } else {
            "lower".to_string()
        },
        default_x_scale: def.default_x_scale.to_string(),
        plotted_harnesses: harness_pts.len(),
        plotted_pairs: pair_pts.len(),
        pareto_frontier_harness_ids,
        pareto_frontier_pair_keys,
    }
}

impl TelemetryKernel {
    /// Returns live captured harness telemetry & server-computed Pareto frontiers across all
    /// dedicated trend URLs (`/api/market/v1/harnesses/trends` & `/api/market/v1/harnesses/trends/:trend`).
    pub fn market_harness_trends(
        &self,
        window: RankingWindow,
        active_trend: Option<&str>,
    ) -> MarketHarnessTrendsResponse {
        let harnesses_resp = self.market_harnesses(window);
        let now_ms = Utc::now().timestamp_millis().max(0) as u64;
        let from_ms = match window {
            RankingWindow::Last24h => Some(now_ms.saturating_sub(24 * 3_600_000)),
            RankingWindow::Last7d => Some(now_ms.saturating_sub(7 * 24 * 3_600_000)),
            RankingWindow::Last30d => Some(now_ms.saturating_sub(30 * 24 * 3_600_000)),
            RankingWindow::All => None,
        };
        let events = self.merged_events_since(from_ms).unwrap_or_default();

        let mut sources = HarnessTrendTelemetrySources {
            total_turns: events.len() as u64,
            ..Default::default()
        };
        for ev in &events {
            match detect_event_telemetry_channel(ev) {
                "mcp_streamable_http" => sources.mcp_turns += 1,
                "native_glxb" => sources.native_glxb_turns += 1,
                _ => sources.http_ingest_turns += 1,
            }
        }

        let observed_harnesses: Vec<&MarketHarnessSummary> = harnesses_resp
            .harnesses
            .iter()
            .filter(|h| h.observed_live && h.turns > 0)
            .collect();
        sources.observed_harnesses = observed_harnesses.len();
        sources.observed_pairs = observed_harnesses
            .iter()
            .map(|h| h.provider_model_matrix.len())
            .sum();
        sources.metered_harnesses = observed_harnesses
            .iter()
            .filter(|h| h.metered_turns > 0 && h.metered_usd_total > 0.0)
            .count();
        sources.local_free_harnesses = observed_harnesses
            .iter()
            .filter(|h| (h.local_turns > 0 || h.subscription_turns > 0) && h.metered_turns == 0)
            .count();

        let normalized_active = active_trend
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| is_valid_harness_trend_slug(s));

        let trends: Vec<HarnessTrendSummary> = TREND_DEFS
            .iter()
            .filter(|def| {
                normalized_active
                    .as_deref()
                    .map(|active| active == def.slug)
                    .unwrap_or(true)
            })
            .map(|def| summarize_trend(def, &observed_harnesses))
            .collect();

        MarketHarnessTrendsResponse {
            schema: MARKET_HARNESS_TRENDS_SCHEMA_V1.to_string(),
            window: harnesses_resp.window,
            schedule: harnesses_resp.schedule,
            active_trend: normalized_active,
            telemetry_sources: sources,
            trends,
            harnesses: harnesses_resp.harnesses,
        }
    }
}
