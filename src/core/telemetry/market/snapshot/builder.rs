// [LAYER: CORE]
//! Top-level `TelemetryKernel::market_snapshot` orchestrator with revision-keyed caching.

use std::collections::HashMap;

use chrono::Utc;

use crate::core::telemetry::kernel::{CachedMarketSnapshot, TelemetryKernel};
use crate::core::telemetry::market::categories::build_market_categories;
use crate::core::telemetry::market::harnesses::build_market_harnesses;
use crate::core::telemetry::market::snapshot::aggregation::rollup_snapshot_events;
use crate::core::telemetry::market::snapshot::exchanges::build_provider_exchanges;
use crate::core::telemetry::market::snapshot::pulse::build_global_pulse;
use crate::core::telemetry::market::snapshot::venues_assets::{
    build_canonical_assets, build_venue_markets,
};
use crate::domain::{
    global_ranking_provider_factory, MarketSnapshotResponse, ModelRunEconomics, ModelTrendSummary,
    RankingWindow, RankingsQuery, MARKET_SNAPSHOT_SCHEMA_V1,
};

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

        let from_ms = window.duration_ms().map(|d| now_ms.saturating_sub(d));
        let all_events = self.merged_events_since(from_ms).unwrap_or_default();
        let mut rollup = rollup_snapshot_events(&all_events, window, now_ms);

        // Phase A: Build every ModelVenueMarket row
        let (venues, total_verified_token_cap, total_raw_token_volume) =
            build_venue_markets(&rankings, &econ_map, &mover_map, &rollup);

        // Phase B: Consolidate venues into Canonical Model Assets (CMC Currencies) with Cross-Provider Arbitrage
        let assets = build_canonical_assets(
            &venues,
            &rollup,
            total_verified_token_cap,
            total_raw_token_volume,
        );

        // Phase C: Build Provider Exchanges Hub across ALL 65+ Factory providers
        let exchanges = build_provider_exchanges(&venues, &rollup, total_raw_token_volume);

        // Phase D: Global Market Pulse
        let global = build_global_pulse(
            self,
            window,
            schedule.last_ingest_at_ms,
            &rankings,
            &trends,
            &assets,
            &venues,
            &exchanges,
            total_verified_token_cap,
            &mut rollup,
        );

        let asset_durations: HashMap<String, Vec<u64>> = rollup
            .asset_raw_metrics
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
