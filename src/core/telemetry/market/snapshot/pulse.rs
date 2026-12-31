// [LAYER: CORE]
//! Phase D of `market_snapshot`: Global Market Pulse, dominance slices, sentiment index,
//! season index, composite index, and global chronological sparkline.

use crate::core::telemetry::kernel::TelemetryKernel;
use crate::core::telemetry::market::helpers::{compute_sentiment, select_adaptive_chart_series};
use crate::core::telemetry::market::snapshot::aggregation::{
    exact_percentile_u64, SnapshotEventRollup,
};
use crate::domain::{
    global_ranking_provider_factory, CanonicalModelAsset, EfficiencyQuadrant, MarketDominanceSlice,
    MarketGlobalPulse, ModelRankingEntry, ModelVenueMarket, ProviderExchangeEntry, RankingWindow,
    SeasonIndex, TelemetryTrendsResponse, VelocitySentimentIndex,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn build_global_pulse(
    kernel: &TelemetryKernel,
    window: RankingWindow,
    schedule_last_ingest_at_ms: Option<u64>,
    rankings: &[ModelRankingEntry],
    trends: &TelemetryTrendsResponse,
    assets: &[CanonicalModelAsset],
    venues: &[ModelVenueMarket],
    exchanges: &[ProviderExchangeEntry],
    total_verified_token_cap: u64,
    rollup: &mut SnapshotEventRollup,
) -> MarketGlobalPulse {
    let factory = global_ranking_provider_factory();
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

    // Global Market Pulse — computed directly from exact single-pass window events
    // (eliminating all-time leakage into windowed queries and 8.8x waste USD overstatement).
    let win_metrics = &mut rollup.win_metrics;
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
            (win_metrics.verified_shipped_turns as f64 / win_metrics.turns as f64).clamp(0.0, 1.0)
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
        let sum = kernel.summary();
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

    let global_chart_series = select_adaptive_chart_series(
        Some(&rollup.global_day),
        Some(&rollup.global_hour),
        Some(&rollup.global_fine),
    );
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
            rankings,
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

    MarketGlobalPulse {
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
        last_event_at_ms: rollup
            .win_metrics
            .last_event_at_ms
            .or(schedule_last_ingest_at_ms),
        observed_harnesses_count: rollup.win_metrics.observed_harnesses.len(),
        native_heav3ns_turns: rollup.win_metrics.native_heav3ns_turns,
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
    }
}
