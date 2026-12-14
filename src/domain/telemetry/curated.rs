// [LAYER: DOMAIN]
//! Pure 0%-I/O curated ranking schemas, scheduled publication metadata, and per-route contracts.
//!
//! Each dedicated `/rankings/*` route owns a distinct versioned schema derived from live
//! `HEAV3NS-MICRO` (`heav3ns.telemetry/v2`) structural telemetry and materialized on a deterministic
//! scheduled cadence.

use serde::{Deserialize, Serialize};

use super::entitlement::{DataTier, EntitlementInfo};
use super::types::{
    ConfidenceTier, ModelRankingEntry, ModelRunEconomics, ModelTrendSummary, PedagogicalTakeHome,
    RankingSortBy, RankingWindow, StorageCodecTelemetry, ToolRollupEntry, TrendAlert, TrendPoint,
    TurnKind, TurnStorySnapshot,
};
use crate::plumbing::LatencyPercentiles;

pub const RANKINGS_SCHEDULE_SCHEMA_V1: &str = "meowacc.rankings.schedule/v1";
pub const RANKINGS_OVERVIEW_SCHEMA_V1: &str = "meowacc.rankings.overview/v1";
pub const RANKINGS_MODELS_SCHEMA_V1: &str = "meowacc.rankings.models/v1";
pub const RANKINGS_ECONOMICS_SCHEMA_V1: &str = "meowacc.rankings.economics/v1";
pub const RANKINGS_TELEMETRY_SCHEMA_V1: &str = "meowacc.rankings.telemetry/v1";
pub const RANKINGS_DRIFT_SCHEMA_V1: &str = "meowacc.rankings.drift/v1";
pub const RANKINGS_COMPARE_SCHEMA_V1: &str = "meowacc.rankings.compare/v1";
pub const RANKINGS_PROVIDERS_SCHEMA_V1: &str = "meowacc.rankings.providers/v1";

pub const DEFAULT_RANKINGS_CADENCE_SECS: u64 = 900; // 15 minutes
pub const DEFAULT_RANKINGS_CRON: &str = "*/15 * * * *";

/// Honest provenance classification for every curated rankings payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataProvenance {
    /// Materialized by a scheduled publication pass over real `HEAV3NS-MICRO` turns.
    LiveScheduled,
    /// Real `HEAV3NS-MICRO` turns have arrived since the last scheduled publication pass.
    LiveStreaming,
    /// Telemetry kernel is healthy and scheduled, awaiting first real `HEAV3NS-MICRO` turns.
    AwaitingTelemetry,
}

impl DataProvenance {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::LiveScheduled => "live_scheduled",
            Self::LiveStreaming => "live_streaming",
            Self::AwaitingTelemetry => "awaiting_telemetry",
        }
    }
}

/// Freshness state of the latest published snapshot against the configured refresh cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FreshnessStatus {
    Fresh,
    Stale,
    PendingFirstPublish,
}

/// Immutable audit record persisted to D1 and R2 whenever a scheduled or operator publish runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuratedPublicationRecord {
    pub revision: u64,
    pub published_at_ms: u64,
    pub next_refresh_at_ms: u64,
    pub cadence_seconds: u64,
    pub trigger_source: String,
    pub observed_turns: u64,
    pub observed_models: usize,
    pub sealed_shards: usize,
    pub newly_sealed_shards: usize,
    pub shards_compacted: usize,
    pub snapshot_sha256: String,
}

/// Incremental `HEAV3NS-MICRO` sync pipeline diagnostics surfaced on `/api/rankings/schedule` & `/api/rankings/telemetry`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Heav3nsSyncDiagnostics {
    pub last_sync_at_ms: u64,
    pub sync_duration_ms: u64,
    pub incremental_mode: bool,
    pub receipt_files_scanned: usize,
    pub files_unchanged_skipped: usize,
    pub receipts_parsed: usize,
    pub spool_events_ingested: usize,
    pub skipped_placeholders: usize,
    pub skipped_test_artifacts: usize,
    pub accepted_last_sync: usize,
    pub deduplicated_last_sync: usize,
    #[serde(default)]
    pub glxb_shards_verified: usize,
    #[serde(default)]
    pub corrupt_shards_skipped: usize,
    #[serde(default)]
    pub canonical_dedup_coalesced: usize,
    #[serde(default)]
    pub cursor_checkpoint_persisted: bool,
}

/// Fleet-wide token usage & KV prompt cache composition breakdown.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FleetTokenBreakdown {
    pub total_tokens: u64,
    pub fresh_prompt_tokens: u64,
    pub cached_prompt_tokens: u64,
    pub completion_tokens: u64,
    pub reasoning_tokens: u64,
    pub cache_savings_ratio: f64,
    pub input_output_ratio: f64,
    pub exact_metering_rate: f64,
    pub avg_tokens_per_turn: f64,
    pub tokens_per_verified_ship: Option<f64>,
}

/// Public schedule and freshness metadata attached to every curated `/api/rankings/*` response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuratedScheduleMetadata {
    pub schema: String,
    pub source_telemetry_schema: String,
    pub source_runtime: String,
    pub cadence_seconds: u64,
    pub cron_expression: String,
    pub revision: u64,
    pub published_at_ms: Option<u64>,
    pub next_refresh_at_ms: u64,
    pub freshness: FreshnessStatus,
    pub provenance: DataProvenance,
    pub observed_turns: u64,
    pub observed_models: usize,
    pub sealed_shards: usize,
    pub hot_unsealed_turns: usize,
    pub last_ingest_at_ms: Option<u64>,
    pub trigger_source: String,
    pub snapshot_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_diagnostics: Option<Heav3nsSyncDiagnostics>,
}

/// High-level fleet pulse summary for `/rankings` overview.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FleetPulseMetrics {
    pub total_turns: u64,
    pub completed_turns: u64,
    pub verified_ship_rate: f64,
    pub median_turn_ms: u64,
    pub p95_turn_ms: u64,
    pub median_ttft_ms: u64,
    pub kv_cache_hit_rate: f64,
    pub kv_prefix_stability_rate: f64,
    pub total_subprocesses_avoided: u64,
    pub total_verified_lines_changed: u64,
    pub sandboxed_command_rate: f64,
    pub ci_gate_pass_rate: Option<f64>,
    #[serde(default)]
    pub total_prompt_tokens: u64,
    #[serde(default)]
    pub total_cached_prompt_tokens: u64,
    #[serde(default)]
    pub total_completion_tokens: u64,
    #[serde(default)]
    pub total_reasoning_tokens: u64,
    #[serde(default)]
    pub exact_token_metering_rate: f64,
    #[serde(default)]
    pub avg_tokens_per_turn: f64,
}

/// Live counts displayed as badges in the shared `/rankings` sub-navigation bar.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RankingsRouteCounts {
    pub tracked_models: usize,
    pub efficiency_leaders: usize,
    pub spend_traps: usize,
    pub active_alerts: usize,
    pub tracked_tools: usize,
    pub publication_revisions: usize,
}

/// Provider-level market share entry contrasting Verified Shipped Share vs. Raw Token Share.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderShareEntry {
    pub provider: String,
    pub model_count: usize,
    pub turns: u64,
    pub verified_shipped_turns: u64,
    pub total_tokens: u64,
    pub verified_ship_share: f64,
    pub raw_token_share: f64,
    pub share_illusion_delta: f64,
    pub weighted_velocity_score: f64,
    pub verified_ship_rate: f64,
    pub median_p50_ms: u64,
    pub kv_cache_hit_rate: f64,
    pub deployment_class: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub display_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub monogram: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub color_hex: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tier: String,
}

/// Ecosystem deployment split (Cloud Metered vs. Local Zero-Cost vs. Subscription) —
/// MEOW/ACC's honest evolution of OpenRouter's Closed vs. Open-Weight split.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeploymentSplitMetrics {
    pub cloud_metered_turns: u64,
    pub local_zero_cost_turns: u64,
    pub subscription_turns: u64,
    pub unknown_turns: u64,
    pub cloud_metered_ship_share: f64,
    pub local_zero_cost_ship_share: f64,
    pub subscription_ship_share: f64,
    pub cloud_metered_token_share: f64,
    pub local_zero_cost_token_share: f64,
    pub subscription_token_share: f64,
}

/// Coding workflow category rollup mapped directly to `HEAV3NS-MICRO` `TurnKind`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryShareEntry {
    pub category: String,
    pub label: String,
    pub turns: u64,
    pub share: f64,
    pub verified_ship_rate: f64,
    pub median_p50_ms: u64,
    pub top_model: Option<String>,
}

/// Instant directional momentum spotlight for the rankings feedback loop.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrendingSpotlight {
    pub top_mover: Option<ModelTrendSummary>,
    pub fastest_verified_model: Option<String>,
    pub fastest_verified_p50_ms: Option<u64>,
    pub best_local_model: Option<String>,
    pub best_local_ship_rate: Option<f64>,
    pub biggest_inversion_model: Option<String>,
    pub biggest_inversion_delta: i32,
}

/// Complete OpenRouter-superseding Market Share & Momentum snapshot.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MarketShareSnapshot {
    pub providers: Vec<ProviderShareEntry>,
    pub deployment_split: DeploymentSplitMetrics,
    pub categories: Vec<CategoryShareEntry>,
    pub spotlight: TrendingSpotlight,
}

/// Schema 1: `meowacc.rankings.overview/v1` — Executive pulse, podium, hero race, and route directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuratedOverviewResponse {
    pub schema: String,
    pub schedule: CuratedScheduleMetadata,
    pub entitlement: EntitlementInfo,
    pub fleet_pulse: FleetPulseMetrics,
    pub route_counts: RankingsRouteCounts,
    pub market_share: MarketShareSnapshot,
    pub podium: Vec<serde_json::Value>,
    pub champion_turn: Option<TurnStorySnapshot>,
    pub token_mill_turn: Option<TurnStorySnapshot>,
    pub take_homes: Vec<PedagogicalTakeHome>,
}

/// Extended query parameters for `GET /api/rankings/models`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CuratedModelsQuery {
    #[serde(default)]
    pub sort_by: RankingSortBy,
    #[serde(default)]
    pub window: RankingWindow,
    pub provider: Option<String>,
    pub turn_kind: Option<TurnKind>,
    pub arch: Option<String>,
    pub confidence_tier: Option<ConfidenceTier>,
    pub min_turns: Option<u64>,
    pub search: Option<String>,
    pub tier: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppliedModelFilters {
    pub sort_by: String,
    pub window: RankingWindow,
    pub provider: Option<String>,
    pub turn_kind: Option<TurnKind>,
    pub arch: Option<String>,
    pub confidence_tier: Option<ConfidenceTier>,
    pub min_turns: u64,
    pub search: Option<String>,
}

/// Schema 2: `meowacc.rankings.models/v1` — Filterable multi-lens leaderboard.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuratedModelsResponse {
    pub schema: String,
    pub schedule: CuratedScheduleMetadata,
    pub entitlement: EntitlementInfo,
    pub pillars: Vec<String>,
    pub applied_filters: AppliedModelFilters,
    pub available_providers: Vec<String>,
    pub available_arches: Vec<String>,
    pub total_unfiltered_models: usize,
    pub market_share: MarketShareSnapshot,
    pub rankings: Vec<serde_json::Value>,
}

/// Fleet-level billing & waste rollups for `/rankings/economics`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FleetEconomicsSummary {
    pub total_turns: u64,
    pub metered_turns: u64,
    pub local_no_bill_turns: u64,
    pub subscription_turns: u64,
    pub unknown_billing_turns: u64,
    pub total_metered_usd: Option<f64>,
    pub estimated_failure_waste_usd: Option<f64>,
    pub blended_verified_ship_rate: f64,
    pub efficiency_leaders_count: usize,
    pub premium_performers_count: usize,
    pub local_value_count: usize,
    pub spend_traps_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingPresetSpec {
    pub id: String,
    pub label: String,
    pub local_offload_pct: u8,
    pub description: String,
}

/// Schema 3: `meowacc.rankings.economics/v1` — Cost frontier, Failure Waste Tax & FinOps routing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuratedEconomicsResponse {
    pub schema: String,
    pub schedule: CuratedScheduleMetadata,
    pub tier: DataTier,
    pub bulk_export_allowed: bool,
    pub fleet_economics: FleetEconomicsSummary,
    pub recommended_presets: Vec<RoutingPresetSpec>,
    pub models: Vec<serde_json::Value>,
}

/// Execution flow waterfall breakdown from `HEAV3NS-MICRO` `TurnReceipt`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryExecutionWaterfall {
    pub total_turns: u64,
    pub completed_turns: u64,
    pub cancelled_turns: u64,
    pub failed_turns: u64,
    pub rolled_back_turns: u64,
    pub turn_latency: LatencyPercentiles,
    pub ttft_latency: LatencyPercentiles,
    pub llm_wait_latency: LatencyPercentiles,
    pub tool_exec_latency: LatencyPercentiles,
    pub cas_latency: LatencyPercentiles,
}

/// MEOW DAG concurrency & canonical tool execution matrix.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryDagMechanics {
    pub total_tools_run: u64,
    pub total_parallel_tool_rounds: u64,
    pub avg_max_parallel_tools: f64,
    pub total_coalesced_reads: u64,
    pub total_retries: u64,
    pub tool_matrix: Vec<ToolRollupEntry>,
}

/// Posture distribution across `HEAV3NS-MICRO` interactive turns.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PostureDistribution {
    pub ask: u64,
    pub accept_edits: u64,
    pub auto: u64,
}

/// Zero-warm roundtrip reduction & ergonomic friction metrics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryErgonomicsSnapshot {
    pub roundtrip_cache_hit_rate: f64,
    pub total_subprocesses_avoided: u64,
    pub total_stale_file_saves: u64,
    pub approvals_requested: u64,
    pub approvals_granted: u64,
    pub approvals_denied: u64,
    pub approval_grant_rate: Option<f64>,
    pub total_lane_rejections: u64,
    pub posture_breakdown: PostureDistribution,
}

/// Transactional CAS + Sandbox + CI Gate safety verification metrics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySafetySnapshot {
    pub total_verified_files_changed: u64,
    pub total_verified_lines_changed: u64,
    pub sandboxed_command_rate: f64,
    pub ci_gate_pass_rate: Option<f64>,
    pub cas_rollback_rate: f64,
}

/// Schema 4: `meowacc.rankings.telemetry/v1` — Direct 6-pillar `HEAV3NS-MICRO` runtime telemetry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuratedTelemetryResponse {
    pub schema: String,
    pub schedule: CuratedScheduleMetadata,
    pub tier: DataTier,
    pub execution: TelemetryExecutionWaterfall,
    pub dag: TelemetryDagMechanics,
    pub ergonomics: TelemetryErgonomicsSnapshot,
    pub safety: TelemetrySafetySnapshot,
    pub storage: StorageCodecTelemetry,
    #[serde(default)]
    pub token_breakdown: FleetTokenBreakdown,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_diagnostics: Option<Heav3nsSyncDiagnostics>,
}

/// Schema 5: `meowacc.rankings.drift/v1` — Chronological trajectory, alerts, movers, & publish log.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuratedDriftResponse {
    pub schema: String,
    pub schedule: CuratedScheduleMetadata,
    pub tier: DataTier,
    pub points: Vec<TrendPoint>,
    pub movers: Vec<ModelTrendSummary>,
    pub alerts: Vec<TrendAlert>,
    pub locked_alerts_count: usize,
    pub locked_movers_count: usize,
    pub publication_history: Vec<CuratedPublicationRecord>,
}

/// Transparent scoring weight preset exposed by `/rankings/compare`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeightPersonaSpec {
    pub id: String,
    pub label: String,
    pub summary: String,
    pub ship_weight: u8,
    pub cache_weight: u8,
    pub speed_weight: u8,
    pub parallel_weight: u8,
    pub friction_weight: u8,
    pub is_token_mill: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacyGuaranteeSpec {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub enforcement_layer: String,
}

/// Schema 6: `meowacc.rankings.compare/v1` — Workday translator, weight personas, & privacy proofs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuratedCompareResponse {
    pub schema: String,
    pub schedule: CuratedScheduleMetadata,
    pub entitlement: EntitlementInfo,
    pub default_turns_per_day: u32,
    pub personas: Vec<WeightPersonaSpec>,
    pub models: Vec<serde_json::Value>,
    pub privacy_guarantees: Vec<PrivacyGuaranteeSpec>,
}

pub fn default_routing_presets() -> Vec<RoutingPresetSpec> {
    vec![
        RoutingPresetSpec {
            id: "blended_60_40".to_string(),
            label: "60/40 Blended".to_string(),
            local_offload_pct: 40,
            description: "Route routine edits & tests to local zero-cost models; reserve frontier models for complex diffs.".to_string(),
        },
        RoutingPresetSpec {
            id: "frontier_100".to_string(),
            label: "100% Frontier Speed".to_string(),
            local_offload_pct: 0,
            description: "Maximum verified ship rate and lowest median latency across every turn.".to_string(),
        },
        RoutingPresetSpec {
            id: "local_first_75".to_string(),
            label: "25/75 Local-First".to_string(),
            local_offload_pct: 75,
            description: "Aggressive cost discipline with local models handling 3 of every 4 daily turns.".to_string(),
        },
    ]
}

pub fn default_weight_personas() -> Vec<WeightPersonaSpec> {
    vec![
        WeightPersonaSpec {
            id: "flow".to_string(),
            label: "Daily Flow (MEOW/ACC)".to_string(),
            summary: "Balances verified shipping, fast median turns, cache reuse, and low interruption.".to_string(),
            ship_weight: 30,
            cache_weight: 20,
            speed_weight: 20,
            parallel_weight: 15,
            friction_weight: 15,
            is_token_mill: false,
        },
        WeightPersonaSpec {
            id: "strict_ci".to_string(),
            label: "Production CI First".to_string(),
            summary: "Heavily rewards verified diffs that pass checks on the first try with zero rollbacks.".to_string(),
            ship_weight: 50,
            cache_weight: 10,
            speed_weight: 10,
            parallel_weight: 10,
            friction_weight: 20,
            is_token_mill: false,
        },
        WeightPersonaSpec {
            id: "local_first".to_string(),
            label: "Fast Local & Low Cost".to_string(),
            summary: "Prioritizes fast median response, prompt cache discipline, and predictable ergonomics.".to_string(),
            ship_weight: 20,
            cache_weight: 30,
            speed_weight: 30,
            parallel_weight: 10,
            friction_weight: 10,
            is_token_mill: false,
        },
        WeightPersonaSpec {
            id: "token_mill".to_string(),
            label: "Raw Token Volume".to_string(),
            summary: "Ignores outcomes, speed, and friction—crowns whichever model burns the most tokens.".to_string(),
            ship_weight: 0,
            cache_weight: 0,
            speed_weight: 0,
            parallel_weight: 0,
            friction_weight: 0,
            is_token_mill: true,
        },
    ]
}

pub fn default_privacy_guarantees() -> Vec<PrivacyGuaranteeSpec> {
    vec![
        PrivacyGuaranteeSpec {
            id: "source-projection".to_string(),
            title: "Zero source code. Zero prompts.".to_string(),
            detail: "HEAV3NS-MICRO projects only structural turn timings, token counts, diff line counts, and pass/fail outcomes. File paths, prompts, commands, and secrets never leave the workstation.".to_string(),
            enforcement_layer: "HEAV3NS-MICRO/src/domain/telemetry_projection.rs".to_string(),
        },
        PrivacyGuaranteeSpec {
            id: "privacy-firewall".to_string(),
            title: "Fail-closed Privacy Firewall (HTTP 422).".to_string(),
            detail: "MEOW/ACC rejects any telemetry frame containing secret prefixes, absolute filesystem paths, emails, multiline prose, or dishonest non-metered USD figures before ingestion.".to_string(),
            enforcement_layer: "MEOWACC/src/domain/telemetry/privacy.rs".to_string(),
        },
        PrivacyGuaranteeSpec {
            id: "empirical-bayes".to_string(),
            title: "Empirical Bayes confidence weighting.".to_string(),
            detail: "Small sample cohorts are shrunk toward a neutral prior (k=10) so a single lucky turn cannot outrank an established workhorse model.".to_string(),
            enforcement_layer: "MEOWACC/src/core/telemetry_rankings.rs".to_string(),
        },
    ]
}

pub fn compute_fleet_economics_summary(
    models: &[ModelRunEconomics],
    rankings: &[ModelRankingEntry],
    tier: DataTier,
) -> FleetEconomicsSummary {
    let mut summary = FleetEconomicsSummary::default();
    let mut weighted_ship = 0.0f64;
    let mut metered_usd = 0.0f64;
    let mut waste_usd = 0.0f64;

    for r in rankings {
        let metered_turns = if r.metered_turns > 0 {
            r.metered_turns
        } else {
            r.turns
                .saturating_sub(r.local_no_bill_turns)
                .saturating_sub(r.subscription_turns)
                .saturating_sub(r.unknown_billing_turns)
        };
        summary.total_turns = summary.total_turns.saturating_add(r.turns);
        summary.metered_turns = summary.metered_turns.saturating_add(metered_turns);
        summary.local_no_bill_turns = summary
            .local_no_bill_turns
            .saturating_add(r.local_no_bill_turns);
        summary.subscription_turns = summary
            .subscription_turns
            .saturating_add(r.subscription_turns);
        summary.unknown_billing_turns = summary
            .unknown_billing_turns
            .saturating_add(r.unknown_billing_turns);
        let shipped_turns = if r.verified_shipped_turns > 0 || r.verified_ship_rate == 0.0 {
            r.verified_shipped_turns as f64
        } else {
            r.verified_ship_rate * (r.turns as f64)
        };
        weighted_ship += shipped_turns;
        metered_usd += r.metered_usd_total;
        // Exact observed USD burned on non-shipped metered turns (never assume 0-token pre-inference
        // failures burned the same USD as full shipped turns).
        waste_usd += r
            .metered_waste_usd_total
            .clamp(0.0, r.metered_usd_total.max(0.0));
    }

    if summary.total_turns > 0 {
        summary.blended_verified_ship_rate =
            (weighted_ship / summary.total_turns as f64).clamp(0.0, 1.0);
    }

    for m in models {
        match m.efficiency_quadrant {
            super::types::EfficiencyQuadrant::EfficiencyLeader => {
                summary.efficiency_leaders_count += 1;
            }
            super::types::EfficiencyQuadrant::PremiumPerformer => {
                summary.premium_performers_count += 1;
            }
            super::types::EfficiencyQuadrant::LocalValue => {
                summary.local_value_count += 1;
            }
            super::types::EfficiencyQuadrant::SpendTrap => {
                summary.spend_traps_count += 1;
            }
        }
    }

    if tier == DataTier::ProDesk {
        summary.total_metered_usd = Some(metered_usd);
        summary.estimated_failure_waste_usd = Some(waste_usd);
    }

    summary
}

/// Live provider factory directory entry joined with observed `HEAV3NS-MICRO` telemetry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservedProviderCatalogEntry {
    pub descriptor: super::providers::RankingProviderDescriptor,
    pub observed_turns: u64,
    pub observed_models: Vec<String>,
    pub verified_ship_share: f64,
    pub raw_token_share: f64,
    pub active_in_telemetry: bool,
}

/// Schema 8: `meowacc.rankings.providers/v1` — Canonical `RankingProviderFactory` directory
/// joined with live observed telemetry coverage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuratedProvidersResponse {
    pub schema: String,
    pub schedule: CuratedScheduleMetadata,
    pub registered_providers: usize,
    pub active_providers: usize,
    pub providers: Vec<ObservedProviderCatalogEntry>,
}
