// [LAYER: CORE]
//! Market movers, anomaly signals, wire protocol rankings, MEOW-10 composite index & lookups.

use std::collections::{BTreeMap, HashMap};

use chrono::Utc;

use crate::core::telemetry::kernel::TelemetryKernel;
use crate::domain::{
    canonical_model_slug, global_ranking_provider_factory, CanonicalModelAsset, EfficiencyQuadrant,
    MarketMoversSummary, MarketProtocolSummary, MarketSignalEntry, MeowBenchmarkIndex,
    MeowIndexConstituent, ProviderExchangeEntry, RankingWindow,
};

impl TelemetryKernel {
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
        let factory = global_ranking_provider_factory();
        let now_ms = Utc::now().timestamp_millis().max(0) as u64;
        let from_ms = window.duration_ms().map(|d| now_ms.saturating_sub(d));
        let mut proto_durations: HashMap<String, Vec<u64>> = HashMap::new();
        if let Ok(events) = self.merged_events_since(from_ms) {
            for ev in events {
                let norm_p = factory.normalize_provider_id(&ev.provider);
                let resolved = factory.resolve_model(&norm_p, &ev.model);
                let pkey = resolved.wire_protocol.as_str().trim().to_ascii_lowercase();
                proto_durations
                    .entry(pkey)
                    .or_default()
                    .push(ev.execution.duration_ms);
            }
        }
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
            let shipped_turns: u64 = list.iter().map(|e| e.verified_shipped_turns).sum();
            let verified_ship_rate = if turns > 0 {
                (shipped_turns as f64 / turns as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let total_cached: u64 = list
                .iter()
                .flat_map(|e| &e.listed_models)
                .map(|v| v.cached_prompt_tokens)
                .sum();
            let total_prompt: u64 = list
                .iter()
                .flat_map(|e| &e.listed_models)
                .map(|v| v.fresh_prompt_tokens.saturating_add(v.cached_prompt_tokens))
                .sum();
            let avg_kv_cache_hit_rate = if total_prompt > 0 {
                (total_cached.min(total_prompt) as f64 / total_prompt as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let median_p50_ms = if let Some(durs) = proto_durations.get_mut(&proto) {
                if durs.is_empty() {
                    0
                } else {
                    durs.sort_unstable();
                    let idx = (((durs.len().saturating_sub(1)) as f64) * 0.50).round() as usize;
                    durs[idx.min(durs.len() - 1)]
                }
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
