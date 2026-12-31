// [LAYER: CORE]
//! Phase C of `market_snapshot`: Provider Exchanges Hub builder across all Factory providers.

use std::collections::{BTreeSet, HashMap};

use crate::core::telemetry::market::helpers::{
    bucket_series_to_sparkline, select_adaptive_chart_series, sparkline_tone,
};
use crate::core::telemetry::market::snapshot::aggregation::{
    exact_percentile_u64, ProviderEventMetrics, SnapshotEventRollup,
};
use crate::domain::{
    global_ranking_provider_factory, MarketChartPoint, ModelVenueMarket, ProviderExchangeEntry,
    RankingProviderTier,
};

pub(super) fn build_provider_exchanges(
    venues: &[ModelVenueMarket],
    rollup: &SnapshotEventRollup,
    total_raw_token_volume: u64,
) -> Vec<ProviderExchangeEntry> {
    let factory = global_ranking_provider_factory();
    let mut venues_by_provider: HashMap<String, Vec<ModelVenueMarket>> = HashMap::new();
    for v in venues {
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
        let p_spark = rollup
            .prov_7d
            .get(&desc.id)
            .map(|b| bucket_series_to_sparkline(b, 14))
            .unwrap_or_default();
        let p_chart = select_adaptive_chart_series(
            rollup.prov_7d.get(&desc.id),
            rollup.prov_24h.get(&desc.id),
            rollup.prov_fine.get(&desc.id),
        );
        let pm = rollup.prov_raw_metrics.get(&desc.id);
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
        let p_spark = rollup
            .prov_7d
            .get(&prov_id)
            .map(|b| bucket_series_to_sparkline(b, 14))
            .unwrap_or_default();
        let p_chart = select_adaptive_chart_series(
            rollup.prov_7d.get(&prov_id),
            rollup.prov_24h.get(&prov_id),
            rollup.prov_fine.get(&prov_id),
        );
        let pm = rollup.prov_raw_metrics.get(&prov_id);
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

    exchanges
}

#[allow(clippy::too_many_arguments)]
fn build_exchange_entry(
    id: String,
    display_name: String,
    monogram: String,
    color_hex: String,
    tier: RankingProviderTier,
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
