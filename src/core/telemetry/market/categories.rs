// [LAYER: CORE]
//! Market category taxonomy & sector aggregation (`market_categories`).

use std::collections::HashMap;

use crate::core::telemetry::kernel::TelemetryKernel;
use crate::core::telemetry::market::helpers::sparkline_tone;
use crate::domain::{
    CanonicalModelAsset, CategoryTopAsset, EfficiencyQuadrant, MarketCategorySummary,
    ProviderExchangeEntry, RankingProviderTier, RankingWindow,
};

fn exact_median_u64(values: &mut [u64]) -> u64 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    let idx = (((values.len().saturating_sub(1)) as f64) * 0.50).round() as usize;
    values[idx.min(values.len() - 1)]
}

impl TelemetryKernel {
    pub fn market_categories(&self, window: RankingWindow) -> Vec<MarketCategorySummary> {
        self.market_snapshot(window).categories
    }
}

pub(super) fn build_market_categories(
    assets: &[CanonicalModelAsset],
    exchanges: &[ProviderExchangeEntry],
    asset_durations: &HashMap<String, Vec<u64>>,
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
        let shipped_turns: u64 = matched_assets
            .iter()
            .map(|a| a.verified_shipped_turns)
            .sum();
        let total_cached: u64 = matched_assets.iter().map(|a| a.cached_prompt_tokens).sum();
        let total_prompt: u64 = matched_assets
            .iter()
            .map(|a| a.fresh_prompt_tokens.saturating_add(a.cached_prompt_tokens))
            .sum();
        let verified_ship_rate = if turns > 0 {
            (shipped_turns as f64 / turns as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let avg_kv_cache_hit_rate = if total_prompt > 0 {
            (total_cached.min(total_prompt) as f64 / total_prompt as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut pooled_durations: Vec<u64> = matched_assets
            .iter()
            .filter_map(|a| asset_durations.get(&a.slug))
            .flat_map(|v| v.iter().copied())
            .collect();
        let median_p50_ms = if !pooled_durations.is_empty() {
            exact_median_u64(&mut pooled_durations)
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
