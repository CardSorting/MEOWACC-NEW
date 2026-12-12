// [LAYER: CORE]
//! Curated multi-route rankings view builders (`overview`, `models`, `economics`, `telemetry`, `drift`, `compare`, `providers`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::core::telemetry::kernel::{ratio, TelemetryKernel};
use crate::domain::{
    clamp_window_for_tier, compute_fleet_economics_summary, default_privacy_guarantees,
    default_routing_presets, default_weight_personas, redact_economics_for_public_tape,
    redact_ranking_for_public_tape, redact_trends_for_public_tape, AppliedModelFilters,
    CategoryShareEntry, CuratedCompareResponse, CuratedDriftResponse, CuratedEconomicsResponse,
    CuratedModelsQuery, CuratedModelsResponse, CuratedOverviewResponse, CuratedProvidersResponse,
    CuratedTelemetryResponse, DataTier, DeploymentSplitMetrics, EfficiencyQuadrant,
    EntitlementInfo, FleetPulseMetrics, FleetTokenBreakdown, MarketShareSnapshot,
    ModelRankingEntry, ObservedProviderCatalogEntry, PostureDistribution, ProviderShareEntry,
    RankingSortBy, RankingWindow, RankingsQuery, RankingsRouteCounts, TelemetryDagMechanics,
    TelemetryErgonomicsSnapshot, TelemetryExecutionWaterfall, TelemetrySafetySnapshot,
    TelemetryTrendsResponse, TrendingSpotlight, RANKINGS_COMPARE_SCHEMA_V1,
    RANKINGS_DRIFT_SCHEMA_V1, RANKINGS_ECONOMICS_SCHEMA_V1, RANKINGS_MODELS_SCHEMA_V1,
    RANKINGS_OVERVIEW_SCHEMA_V1, RANKINGS_PROVIDERS_SCHEMA_V1, RANKINGS_TELEMETRY_SCHEMA_V1,
};

impl TelemetryKernel {
    /// Curated Schema 1 (`meowacc.rankings.overview/v1`): Executive pulse, podium, hero race, and route counts.
    pub fn curated_overview(&self, tier: DataTier, enforced: bool) -> CuratedOverviewResponse {
        let schedule = self.schedule_metadata();
        let entitlement =
            EntitlementInfo::for_tier(tier, enforced, RankingWindow::All, RankingWindow::All);
        let summary = self.summary();
        let stories = self.hero_stories();
        let all_rankings = self.rankings();
        let econ = self.org_economics();
        let trends = self.telemetry_trends();
        let pub_count = self.publication_history(64).len();

        let verified_ship_rate = if all_rankings.is_empty() {
            ratio(summary.completed_turns, summary.total_turns)
        } else {
            let total_t: u64 = all_rankings.iter().map(|r| r.turns).sum();
            let weighted: f64 = all_rankings
                .iter()
                .map(|r| r.verified_ship_rate * r.turns as f64)
                .sum();
            if total_t > 0 {
                (weighted / total_t as f64).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };

        let podium: Vec<serde_json::Value> = all_rankings
            .iter()
            .take(3)
            .filter_map(|row| match tier {
                DataTier::ProDesk => serde_json::to_value(row).ok(),
                DataTier::PublicTape => {
                    serde_json::to_value(redact_ranking_for_public_tape(row)).ok()
                }
            })
            .collect();

        let route_counts = RankingsRouteCounts {
            tracked_models: all_rankings.len(),
            efficiency_leaders: econ
                .models
                .iter()
                .filter(|m| m.efficiency_quadrant == EfficiencyQuadrant::EfficiencyLeader)
                .count(),
            spend_traps: econ
                .models
                .iter()
                .filter(|m| m.efficiency_quadrant == EfficiencyQuadrant::SpendTrap)
                .count(),
            active_alerts: trends.alerts.len(),
            tracked_tools: summary.top_tools.len(),
            publication_revisions: pub_count,
        };

        let market_share = self.market_share_snapshot(&all_rankings, &trends);

        let (
            total_prompt_tokens,
            total_cached_prompt_tokens,
            total_completion_tokens,
            total_reasoning_tokens,
            exact_token_turns,
        ) = {
            let r = self.rollups.read();
            (
                r.total_prompt_tokens,
                r.total_cached_prompt_tokens,
                r.total_completion_tokens,
                r.total_reasoning_tokens,
                r.exact_token_turns,
            )
        };
        let fleet_total_tokens = total_prompt_tokens.saturating_add(total_completion_tokens);
        let avg_tokens_per_turn = if summary.total_turns > 0 {
            fleet_total_tokens as f64 / summary.total_turns as f64
        } else {
            0.0
        };
        let exact_token_metering_rate = ratio(exact_token_turns, summary.total_turns);

        CuratedOverviewResponse {
            schema: RANKINGS_OVERVIEW_SCHEMA_V1.to_string(),
            schedule,
            entitlement,
            fleet_pulse: FleetPulseMetrics {
                total_turns: summary.total_turns,
                completed_turns: summary.completed_turns,
                verified_ship_rate,
                median_turn_ms: summary.turn_latency.p50_ms,
                p95_turn_ms: summary.turn_latency.p95_ms,
                median_ttft_ms: summary.ttft_latency.p50_ms,
                kv_cache_hit_rate: summary.kv_cache_hit_rate,
                kv_prefix_stability_rate: summary.kv_prefix_stability_rate,
                total_subprocesses_avoided: summary.total_subprocesses_avoided,
                total_verified_lines_changed: summary.total_verified_lines_changed,
                sandboxed_command_rate: summary.sandboxed_command_rate,
                ci_gate_pass_rate: summary.ci_gate_pass_rate,
                total_prompt_tokens,
                total_cached_prompt_tokens,
                total_completion_tokens,
                total_reasoning_tokens,
                exact_token_metering_rate,
                avg_tokens_per_turn,
            },
            route_counts,
            market_share,
            podium,
            champion_turn: stories.champion_turn,
            token_mill_turn: stories.token_mill_turn,
            take_homes: stories.take_homes,
        }
    }

    /// Computes OpenRouter-superseding Provider Share, Deployment Split, Workflow Categories & Spotlight.
    pub fn market_share_snapshot(
        &self,
        rankings: &[ModelRankingEntry],
        trends: &TelemetryTrendsResponse,
    ) -> MarketShareSnapshot {
        // 1. Provider scoreboard contrasting Verified Shipped Share vs. Raw Token Share
        struct ProvAgg {
            models: usize,
            turns: u64,
            shipped: f64,
            tokens: u64,
            weighted_score: f64,
            weighted_p50: f64,
            weighted_kv: f64,
            local_turns: u64,
            sub_turns: u64,
            metered_turns: u64,
        }
        let mut by_provider: BTreeMap<String, ProvAgg> = BTreeMap::new();
        let mut total_shipped = 0.0f64;
        let mut total_tokens = 0u64;

        let mut split = DeploymentSplitMetrics::default();
        let mut split_ship_metered = 0.0f64;
        let mut split_ship_local = 0.0f64;
        let mut split_ship_sub = 0.0f64;
        let mut split_tok_metered = 0u64;
        let mut split_tok_local = 0u64;
        let mut split_tok_sub = 0u64;

        for r in rankings {
            let model_shipped = r.verified_ship_rate * (r.turns as f64);
            let model_tokens = r
                .total_prompt_tokens
                .saturating_add(r.total_completion_tokens);
            let metered_turns = r
                .turns
                .saturating_sub(r.local_no_bill_turns)
                .saturating_sub(r.subscription_turns)
                .saturating_sub(r.unknown_billing_turns);

            total_shipped += model_shipped;
            total_tokens = total_tokens.saturating_add(model_tokens);

            let agg = by_provider.entry(r.provider.clone()).or_insert(ProvAgg {
                models: 0,
                turns: 0,
                shipped: 0.0,
                tokens: 0,
                weighted_score: 0.0,
                weighted_p50: 0.0,
                weighted_kv: 0.0,
                local_turns: 0,
                sub_turns: 0,
                metered_turns: 0,
            });
            agg.models += 1;
            agg.turns = agg.turns.saturating_add(r.turns);
            agg.shipped += model_shipped;
            agg.tokens = agg.tokens.saturating_add(model_tokens);
            agg.weighted_score += r.zenith_velocity_score * (r.turns as f64);
            agg.weighted_p50 += (r.turn_latency.p50_ms as f64) * (r.turns as f64);
            agg.weighted_kv += r.kv_cache_hit_rate * (r.turns as f64);
            agg.local_turns = agg.local_turns.saturating_add(r.local_no_bill_turns);
            agg.sub_turns = agg.sub_turns.saturating_add(r.subscription_turns);
            agg.metered_turns = agg.metered_turns.saturating_add(metered_turns);

            split.cloud_metered_turns = split.cloud_metered_turns.saturating_add(metered_turns);
            split.local_zero_cost_turns = split
                .local_zero_cost_turns
                .saturating_add(r.local_no_bill_turns);
            split.subscription_turns = split
                .subscription_turns
                .saturating_add(r.subscription_turns);
            split.unknown_turns = split.unknown_turns.saturating_add(r.unknown_billing_turns);

            if r.turns > 0 {
                let f_metered = metered_turns as f64 / r.turns as f64;
                let f_local = r.local_no_bill_turns as f64 / r.turns as f64;
                let f_sub = r.subscription_turns as f64 / r.turns as f64;
                split_ship_metered += model_shipped * f_metered;
                split_ship_local += model_shipped * f_local;
                split_ship_sub += model_shipped * f_sub;
                split_tok_metered = split_tok_metered
                    .saturating_add((model_tokens as f64 * f_metered).round() as u64);
                split_tok_local =
                    split_tok_local.saturating_add((model_tokens as f64 * f_local).round() as u64);
                split_tok_sub =
                    split_tok_sub.saturating_add((model_tokens as f64 * f_sub).round() as u64);
            }
        }

        if total_shipped > 0.0 {
            split.cloud_metered_ship_share = (split_ship_metered / total_shipped).clamp(0.0, 1.0);
            split.local_zero_cost_ship_share = (split_ship_local / total_shipped).clamp(0.0, 1.0);
            split.subscription_ship_share = (split_ship_sub / total_shipped).clamp(0.0, 1.0);
        }
        if total_tokens > 0 {
            split.cloud_metered_token_share =
                (split_tok_metered as f64 / total_tokens as f64).clamp(0.0, 1.0);
            split.local_zero_cost_token_share =
                (split_tok_local as f64 / total_tokens as f64).clamp(0.0, 1.0);
            split.subscription_token_share =
                (split_tok_sub as f64 / total_tokens as f64).clamp(0.0, 1.0);
        }

        let mut providers: Vec<ProviderShareEntry> = by_provider
            .into_iter()
            .map(|(provider, a)| {
                let verified_ship_share = if total_shipped > 0.0 {
                    (a.shipped / total_shipped).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let raw_token_share = if total_tokens > 0 {
                    (a.tokens as f64 / total_tokens as f64).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let deployment_class = if a.local_turns == a.turns && a.turns > 0 {
                    "local_zero_cost"
                } else if a.sub_turns == a.turns && a.turns > 0 {
                    "subscription"
                } else if a.metered_turns == a.turns && a.turns > 0 {
                    "cloud_metered"
                } else {
                    "mixed"
                };
                let denom = a.turns.max(1) as f64;
                let resolved_provider = self.provider_factory().resolve_model(&provider, "");
                ProviderShareEntry {
                    provider,
                    model_count: a.models,
                    turns: a.turns,
                    verified_shipped_turns: a.shipped.round() as u64,
                    total_tokens: a.tokens,
                    verified_ship_share,
                    raw_token_share,
                    share_illusion_delta: verified_ship_share - raw_token_share,
                    weighted_velocity_score: a.weighted_score / denom,
                    verified_ship_rate: (a.shipped / denom).clamp(0.0, 1.0),
                    median_p50_ms: (a.weighted_p50 / denom).round() as u64,
                    kv_cache_hit_rate: (a.weighted_kv / denom).clamp(0.0, 1.0),
                    deployment_class: deployment_class.to_string(),
                    display_name: resolved_provider.provider_display_name,
                    monogram: resolved_provider.provider_monogram,
                    color_hex: resolved_provider.provider_color,
                    tier: resolved_provider.provider_tier.as_str().to_string(),
                }
            })
            .collect();
        providers.sort_by(|a, b| {
            b.verified_ship_share
                .total_cmp(&a.verified_ship_share)
                .then(b.turns.cmp(&a.turns))
        });

        // 2. Per-TurnKind workflow category shares
        let categories: Vec<CategoryShareEntry> = {
            let guard = self.rollups.read();
            let total_cat_turns = guard.total_turns.max(1);
            let mut list: Vec<CategoryShareEntry> = guard
                .per_category
                .iter()
                .map(|(kind, c)| {
                    let top_model = c
                        .model_shipped
                        .iter()
                        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
                        .map(|(m, _)| m.clone());
                    CategoryShareEntry {
                        category: kind.as_str().to_string(),
                        label: kind.label().to_string(),
                        turns: c.turns,
                        share: ratio(c.turns, total_cat_turns),
                        verified_ship_rate: ratio(c.verified_shipped_turns, c.turns),
                        median_p50_ms: c.turn_latency.snapshot().p50_ms,
                        top_model,
                    }
                })
                .collect();
            list.sort_by(|a, b| b.turns.cmp(&a.turns));
            list
        };

        // 3. Directional momentum spotlight
        let top_mover = trends
            .movers
            .iter()
            .filter(|m| m.score_delta > 0.0)
            .max_by(|a, b| a.score_delta.total_cmp(&b.score_delta))
            .cloned();
        let fastest = rankings
            .iter()
            .filter(|r| r.verified_ship_rate >= 0.70 && r.turn_latency.p50_ms > 0)
            .min_by_key(|r| r.turn_latency.p50_ms);
        let best_local = rankings
            .iter()
            .filter(|r| r.local_no_bill_turns > 0)
            .max_by(|a, b| a.zenith_velocity_score.total_cmp(&b.zenith_velocity_score));
        let biggest_inv = rankings
            .iter()
            .filter(|r| r.rank_delta_vs_tokens > 0)
            .max_by_key(|r| r.rank_delta_vs_tokens);

        let spotlight = TrendingSpotlight {
            top_mover,
            fastest_verified_model: fastest.map(|r| r.model.clone()),
            fastest_verified_p50_ms: fastest.map(|r| r.turn_latency.p50_ms),
            best_local_model: best_local.map(|r| r.model.clone()),
            best_local_ship_rate: best_local.map(|r| r.verified_ship_rate),
            biggest_inversion_model: biggest_inv.map(|r| r.model.clone()),
            biggest_inversion_delta: biggest_inv.map(|r| r.rank_delta_vs_tokens).unwrap_or(0),
        };

        MarketShareSnapshot {
            providers,
            deployment_split: split,
            categories,
            spotlight,
        }
    }

    /// Curated Schema 2 (`meowacc.rankings.models/v1`): Dedicated filterable multi-lens leaderboard.
    pub fn curated_models(
        &self,
        q: &CuratedModelsQuery,
        tier: DataTier,
        enforced: bool,
    ) -> CuratedModelsResponse {
        let schedule = self.schedule_metadata();
        let requested_window = q.window;
        let effective_window = clamp_window_for_tier(requested_window, tier);
        let entitlement =
            EntitlementInfo::for_tier(tier, enforced, requested_window, effective_window);

        let base_query = RankingsQuery {
            sort_by: q.sort_by,
            window: effective_window,
            turn_kind: q.turn_kind,
            arch: q.arch.clone(),
            min_turns: q.min_turns,
        };
        let unfiltered = self.rankings_with_query(&base_query);
        let total_unfiltered_models = unfiltered.len();

        let available_providers: Vec<String> = unfiltered
            .iter()
            .map(|r| r.provider.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let available_arches: Vec<String> = {
            let guard = self.rollups.read();
            guard.arches.iter().cloned().collect()
        };

        let provider_filter = q
            .provider
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"))
            .map(|p| self.provider_factory().normalize_provider_id(p));
        let search_filter = q
            .search
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase);

        let filtered: Vec<&ModelRankingEntry> = unfiltered
            .iter()
            .filter(|row| {
                if let Some(ref p) = provider_filter {
                    if row.provider.to_ascii_lowercase() != *p {
                        return false;
                    }
                }
                if let Some(ct) = q.confidence_tier {
                    if row.confidence_tier != ct {
                        return false;
                    }
                }
                if let Some(ref needle) = search_filter {
                    let hay = format!(
                        "{} {} {} {} {} {} {}",
                        row.provider,
                        row.provider_display_name,
                        row.model,
                        row.model_display_name,
                        row.model_role,
                        row.archetype,
                        row.take_home
                    )
                    .to_ascii_lowercase();
                    if !hay.contains(needle) {
                        return false;
                    }
                }
                true
            })
            .collect();

        let rankings: Vec<serde_json::Value> = filtered
            .into_iter()
            .filter_map(|row| match tier {
                DataTier::ProDesk => serde_json::to_value(row).ok(),
                DataTier::PublicTape => {
                    serde_json::to_value(redact_ranking_for_public_tape(row)).ok()
                }
            })
            .collect();

        let sort_label = match q.sort_by {
            RankingSortBy::Zenith => "zenith",
            RankingSortBy::Trending => "trending",
            RankingSortBy::Tokens => "tokens",
            RankingSortBy::ShipRate => "ship_rate",
            RankingSortBy::Latency => "latency",
            RankingSortBy::KvCache => "kv_cache",
            RankingSortBy::Friction => "friction",
            RankingSortBy::Efficiency => "efficiency",
        };
        let trends = self.telemetry_trends();
        let market_share = self.market_share_snapshot(&unfiltered, &trends);

        CuratedModelsResponse {
            schema: RANKINGS_MODELS_SCHEMA_V1.to_string(),
            schedule,
            entitlement,
            pillars: vec![
                "execution_flow_waterfall".to_string(),
                "parallel_tool_execution".to_string(),
                "prompt_cache_economics".to_string(),
                "development_ergonomics".to_string(),
                "verified_shipping".to_string(),
                "measurement_integrity".to_string(),
            ],
            applied_filters: AppliedModelFilters {
                sort_by: sort_label.to_string(),
                window: effective_window,
                provider: provider_filter,
                turn_kind: q.turn_kind,
                arch: q.arch.clone(),
                confidence_tier: q.confidence_tier,
                min_turns: q.min_turns.unwrap_or(1),
                search: search_filter,
            },
            available_providers,
            available_arches,
            total_unfiltered_models,
            market_share,
            rankings,
        }
    }

    /// Curated Schema 3 (`meowacc.rankings.economics/v1`): Cost frontier, Failure Waste Tax, & FinOps presets.
    pub fn curated_economics(&self, tier: DataTier) -> CuratedEconomicsResponse {
        let schedule = self.schedule_metadata();
        let full_econ = self.org_economics();
        let rankings = self.rankings();
        let fleet_economics = compute_fleet_economics_summary(&full_econ.models, &rankings, tier);

        let models: Vec<serde_json::Value> = match tier {
            DataTier::ProDesk => full_econ
                .models
                .iter()
                .filter_map(|m| serde_json::to_value(m).ok())
                .collect(),
            DataTier::PublicTape => {
                let redacted = redact_economics_for_public_tape(&full_econ);
                redacted
                    .models
                    .iter()
                    .filter_map(|m| serde_json::to_value(m).ok())
                    .collect()
            }
        };

        CuratedEconomicsResponse {
            schema: RANKINGS_ECONOMICS_SCHEMA_V1.to_string(),
            schedule,
            tier,
            bulk_export_allowed: false,
            fleet_economics,
            recommended_presets: default_routing_presets(),
            models,
        }
    }

    /// Curated Schema 4 (`meowacc.rankings.telemetry/v1`): 6-pillar `HEAV3NS-MICRO` runtime telemetry.
    pub fn curated_telemetry(&self, tier: DataTier) -> CuratedTelemetryResponse {
        let schedule = self.schedule_metadata();
        let summary = self.summary();
        let (
            total_parallel_tool_rounds,
            avg_max_parallel_tools,
            total_retries,
            approvals_requested,
            approvals_granted,
            approvals_denied,
            total_lane_rejections,
            posture_breakdown,
            token_breakdown,
        ) = {
            let r = self.rollups.read();
            let avg_par = if r.total_turns > 0 {
                r.total_max_parallel_tools as f64 / r.total_turns as f64
            } else {
                0.0
            };
            let cached = r.total_cached_prompt_tokens.min(r.total_prompt_tokens);
            let fresh = r.total_prompt_tokens.saturating_sub(cached);
            let total_tokens = r
                .total_prompt_tokens
                .saturating_add(r.total_completion_tokens);
            let verified_shipped_total: u64 =
                r.per_model.values().map(|m| m.verified_shipped_turns).sum();
            let token_breakdown = FleetTokenBreakdown {
                total_tokens,
                fresh_prompt_tokens: fresh,
                cached_prompt_tokens: cached,
                completion_tokens: r.total_completion_tokens,
                reasoning_tokens: r.total_reasoning_tokens,
                cache_savings_ratio: ratio(cached, r.total_prompt_tokens),
                input_output_ratio: if r.total_completion_tokens > 0 {
                    r.total_prompt_tokens as f64 / r.total_completion_tokens as f64
                } else {
                    0.0
                },
                exact_metering_rate: ratio(r.exact_token_turns, r.total_turns),
                avg_tokens_per_turn: if r.total_turns > 0 {
                    total_tokens as f64 / r.total_turns as f64
                } else {
                    0.0
                },
                tokens_per_verified_ship: (verified_shipped_total > 0)
                    .then(|| total_tokens as f64 / verified_shipped_total as f64),
            };
            (
                r.total_parallel_tool_rounds,
                avg_par,
                r.total_retries,
                r.approvals_requested,
                r.approvals_granted,
                r.approvals_denied,
                r.total_lane_rejections,
                PostureDistribution {
                    ask: r.posture_ask,
                    accept_edits: r.posture_accept_edits,
                    auto: r.posture_auto,
                },
                token_breakdown,
            )
        };

        let approval_grant_rate =
            (approvals_requested > 0).then(|| ratio(approvals_granted, approvals_requested));
        let cas_rollback_rate = ratio(summary.rolled_back_turns, summary.total_turns);
        let sync_diagnostics = self.sync_diagnostics();

        CuratedTelemetryResponse {
            schema: RANKINGS_TELEMETRY_SCHEMA_V1.to_string(),
            schedule,
            tier,
            execution: TelemetryExecutionWaterfall {
                total_turns: summary.total_turns,
                completed_turns: summary.completed_turns,
                cancelled_turns: summary.cancelled_turns,
                failed_turns: summary.failed_turns,
                rolled_back_turns: summary.rolled_back_turns,
                turn_latency: summary.turn_latency,
                ttft_latency: summary.ttft_latency,
                llm_wait_latency: summary.llm_wait_latency,
                tool_exec_latency: summary.tool_exec_latency,
                cas_latency: summary.cas_latency,
            },
            dag: TelemetryDagMechanics {
                total_tools_run: summary.total_tools_run,
                total_parallel_tool_rounds,
                avg_max_parallel_tools,
                total_coalesced_reads: summary.total_coalesced_reads,
                total_retries,
                tool_matrix: summary.top_tools,
            },
            ergonomics: TelemetryErgonomicsSnapshot {
                roundtrip_cache_hit_rate: summary.roundtrip_cache_hit_rate,
                total_subprocesses_avoided: summary.total_subprocesses_avoided,
                total_stale_file_saves: summary.total_stale_file_saves,
                approvals_requested,
                approvals_granted,
                approvals_denied,
                approval_grant_rate,
                total_lane_rejections,
                posture_breakdown,
            },
            safety: TelemetrySafetySnapshot {
                total_verified_files_changed: summary.total_verified_files_changed,
                total_verified_lines_changed: summary.total_verified_lines_changed,
                sandboxed_command_rate: summary.sandboxed_command_rate,
                ci_gate_pass_rate: summary.ci_gate_pass_rate,
                cas_rollback_rate,
            },
            storage: summary.storage,
            token_breakdown,
            sync_diagnostics,
        }
    }

    /// Curated Schema 5 (`meowacc.rankings.drift/v1`): Trajectory, alerts, movers, & publish audit trail.
    pub fn curated_drift(&self, tier: DataTier) -> CuratedDriftResponse {
        let schedule = self.schedule_metadata();
        let full = self.telemetry_trends();
        let publication_history = self.publication_history(12);

        match tier {
            DataTier::ProDesk => CuratedDriftResponse {
                schema: RANKINGS_DRIFT_SCHEMA_V1.to_string(),
                schedule,
                tier,
                points: full.points,
                movers: full.movers,
                alerts: full.alerts,
                locked_alerts_count: 0,
                locked_movers_count: 0,
                publication_history,
            },
            DataTier::PublicTape => {
                let redacted = redact_trends_for_public_tape(&full);
                CuratedDriftResponse {
                    schema: RANKINGS_DRIFT_SCHEMA_V1.to_string(),
                    schedule,
                    tier,
                    points: redacted.points,
                    movers: Vec::new(),
                    alerts: redacted.alerts,
                    locked_alerts_count: redacted.locked_alerts_count,
                    locked_movers_count: redacted.locked_movers_count,
                    publication_history,
                }
            }
        }
    }

    /// Curated Schema 6 (`meowacc.rankings.compare/v1`): Workday translator, weight personas, & privacy proofs.
    pub fn curated_compare(&self, tier: DataTier, enforced: bool) -> CuratedCompareResponse {
        let schedule = self.schedule_metadata();
        let entitlement =
            EntitlementInfo::for_tier(tier, enforced, RankingWindow::All, RankingWindow::All);
        let all_rankings = self.rankings();
        let models: Vec<serde_json::Value> = all_rankings
            .iter()
            .filter_map(|row| match tier {
                DataTier::ProDesk => serde_json::to_value(row).ok(),
                DataTier::PublicTape => {
                    serde_json::to_value(redact_ranking_for_public_tape(row)).ok()
                }
            })
            .collect();

        CuratedCompareResponse {
            schema: RANKINGS_COMPARE_SCHEMA_V1.to_string(),
            schedule,
            entitlement,
            default_turns_per_day: 40,
            personas: default_weight_personas(),
            models,
            privacy_guarantees: default_privacy_guarantees(),
        }
    }

    /// Curated Schema 8 (`meowacc.rankings.providers/v1`): Authoritative `RankingProviderFactory`
    /// directory joined with live observed `HEAV3NS-MICRO` telemetry coverage.
    pub fn curated_providers(&self) -> CuratedProvidersResponse {
        let schedule = self.schedule_metadata();
        let rankings = self.rankings();
        let trends = self.telemetry_trends();
        let market_share = self.market_share_snapshot(&rankings, &trends);

        let share_by_provider: HashMap<&str, &ProviderShareEntry> = market_share
            .providers
            .iter()
            .map(|p| (p.provider.as_str(), p))
            .collect();

        let mut models_by_provider: HashMap<&str, Vec<String>> = HashMap::new();
        for r in &rankings {
            models_by_provider
                .entry(r.provider.as_str())
                .or_default()
                .push(r.model.clone());
        }

        let catalog = self.provider_factory().catalog();
        let mut seen = BTreeSet::new();
        let mut providers = Vec::with_capacity(catalog.len());

        for desc in catalog {
            if desc.id == "custom" {
                continue;
            }
            seen.insert(desc.id.clone());
            let share = share_by_provider.get(desc.id.as_str()).copied();
            let observed_models = models_by_provider
                .get(desc.id.as_str())
                .cloned()
                .unwrap_or_default();
            let observed_turns = share.map(|s| s.turns).unwrap_or(0);
            providers.push(ObservedProviderCatalogEntry {
                descriptor: desc,
                observed_turns,
                observed_models,
                verified_ship_share: share.map(|s| s.verified_ship_share).unwrap_or(0.0),
                raw_token_share: share.map(|s| s.raw_token_share).unwrap_or(0.0),
                active_in_telemetry: observed_turns > 0,
            });
        }

        // Also surface any unknown real custom providers observed in telemetry
        for share in &market_share.providers {
            if seen.contains(&share.provider) {
                continue;
            }
            let resolved = self.provider_factory().resolve_model(&share.provider, "");
            let mut desc = self.provider_factory().create(&share.provider).descriptor();
            desc.id = resolved.provider_id;
            desc.display_name = resolved.provider_display_name;
            desc.monogram = resolved.provider_monogram;
            let observed_models = models_by_provider
                .get(share.provider.as_str())
                .cloned()
                .unwrap_or_default();
            providers.push(ObservedProviderCatalogEntry {
                descriptor: desc,
                observed_turns: share.turns,
                observed_models,
                verified_ship_share: share.verified_ship_share,
                raw_token_share: share.raw_token_share,
                active_in_telemetry: share.turns > 0,
            });
        }

        let active_providers = providers.iter().filter(|p| p.active_in_telemetry).count();
        CuratedProvidersResponse {
            schema: RANKINGS_PROVIDERS_SCHEMA_V1.to_string(),
            schedule,
            registered_providers: self.provider_factory().registered_count(),
            active_providers,
            providers,
        }
    }
}
