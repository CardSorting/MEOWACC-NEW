// [LAYER: DOMAIN]
//! Pure brokered-data tiering & server-side redaction contracts (0% I/O).
//! Separates the open Public Tape from authenticated Pro Desk Terminal analytics
//! while enforcing a terminal-only policy (no bulk CSV/JSON dataset exports).

use serde::{Deserialize, Serialize};

use super::types::{
    ConfidenceTier, EfficiencyQuadrant, ModelRankingEntry, ModelRunEconomics, OrgEconomicsResponse,
    RankingWindow, TelemetryTrendsResponse, TrendAlert, TrendDirection, TrendPoint,
    WorkdayProjection,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataTier {
    PublicTape,
    ProDesk,
}

impl DataTier {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PublicTape => "public_tape",
            Self::ProDesk => "pro_desk",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntitlementInfo {
    pub tier: DataTier,
    pub enforced: bool,
    pub window_clamped: bool,
    pub effective_window: RankingWindow,
    /// Bulk raw CSV/JSON downloads are intentionally prohibited to preserve terminal lock-in.
    pub bulk_export_allowed: bool,
    pub data_delivery_policy: String,
    pub terminal_analytics_allowed: bool,
    pub watchlist_allowed: bool,
    pub stream_allowed: bool,
    pub redacted_fields: Vec<String>,
}

impl EntitlementInfo {
    pub fn for_tier(
        tier: DataTier,
        enforced: bool,
        requested_window: RankingWindow,
        effective_window: RankingWindow,
    ) -> Self {
        match tier {
            DataTier::ProDesk => Self {
                tier,
                enforced,
                window_clamped: false,
                effective_window,
                bulk_export_allowed: false,
                data_delivery_policy: "terminal_only".to_string(),
                terminal_analytics_allowed: true,
                watchlist_allowed: true,
                stream_allowed: true,
                redacted_fields: Vec::new(),
            },
            DataTier::PublicTape => Self {
                tier,
                enforced,
                window_clamped: requested_window != effective_window,
                effective_window,
                bulk_export_allowed: false,
                data_delivery_policy: "terminal_only".to_string(),
                terminal_analytics_allowed: false,
                watchlist_allowed: false,
                stream_allowed: false,
                redacted_fields: vec![
                    "intraday_windows".to_string(),
                    "score_breakdown".to_string(),
                    "tail_percentiles".to_string(),
                    "tokens_per_verified_line".to_string(),
                    "ergonomic_friction_per_100_turns".to_string(),
                    "metered_usd_total".to_string(),
                    "run_unit_economics".to_string(),
                ],
            },
        }
    }
}

/// Public-tape latency view exposing only median (`p50`) and mean; tail risk (`p90`/`p95`/`p99`)
/// is reserved for Pro Desk callers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicLatencySummary {
    pub count: u64,
    pub p50_ms: u64,
    pub mean_ms: f64,
}

/// Redacted public-tape ranking row: preserves full pedagogical & illusion-flip value while
/// withholding granular 5-pillar attribution, tail jitter, exact cost, and friction ratios.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicModelRankingEntry {
    pub provider: String,
    pub model: String,
    pub rank_zenith: usize,
    pub rank_tokens: usize,
    pub rank_delta_vs_tokens: i32,
    pub turns: u64,
    pub completed_turns: u64,
    pub sample_confidence: f64,
    pub confidence_tier: ConfidenceTier,
    pub verified_ship_rate: f64,
    pub turn_latency: PublicLatencySummary,
    pub total_prompt_tokens: u64,
    pub total_completion_tokens: u64,
    pub kv_cache_hit_rate: f64,
    pub zenith_velocity_score: f64,
    pub workday_40_turns: WorkdayProjection,
    pub archetype: String,
    pub take_home: String,
    #[serde(default)]
    pub verified_ship_share: f64,
    #[serde(default)]
    pub raw_token_share: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trend_score_delta: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub provider_display_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub provider_monogram: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub provider_color: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub provider_tier: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model_display_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model_role: String,
    #[serde(default)]
    pub is_catalog_model: bool,
    #[serde(default)]
    pub total_cached_prompt_tokens: u64,
    #[serde(default)]
    pub total_uncached_prompt_tokens: u64,
    #[serde(default)]
    pub total_reasoning_tokens: u64,
    #[serde(default)]
    pub avg_total_tokens_per_turn: f64,
    #[serde(default)]
    pub input_output_token_ratio: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens_per_verified_ship: Option<f64>,
    #[serde(default)]
    pub exact_token_metering_rate: f64,
    pub pro_fields_redacted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicTelemetryTrendsResponse {
    pub schema: String,
    pub source: String,
    pub tier: DataTier,
    pub points: Vec<TrendPoint>,
    pub movers: Vec<serde_json::Value>,
    pub alerts: Vec<TrendAlert>,
    pub locked_alerts_count: usize,
    pub locked_movers_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicModelRunEconomics {
    pub provider: String,
    pub model: String,
    pub archetype: String,
    pub billing_mode: String,
    pub turns: u64,
    pub zenith_velocity_score: f64,
    pub verified_ship_rate: f64,
    pub p50_ms: u64,
    pub kv_cache_hit_rate: f64,
    pub trend_direction: TrendDirection,
    pub efficiency_quadrant: EfficiencyQuadrant,
    pub recommended_role: String,
    pub pro_fields_redacted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicOrgEconomicsResponse {
    pub schema: String,
    pub source: String,
    pub tier: DataTier,
    pub bulk_export_allowed: bool,
    pub models: Vec<PublicModelRunEconomics>,
}

pub fn clamp_window_for_tier(window: RankingWindow, tier: DataTier) -> RankingWindow {
    match tier {
        DataTier::ProDesk => window,
        DataTier::PublicTape => match window {
            RankingWindow::Last24h | RankingWindow::Last7d => RankingWindow::Last30d,
            RankingWindow::Last30d | RankingWindow::All => window,
        },
    }
}

pub fn redact_ranking_for_public_tape(row: &ModelRankingEntry) -> PublicModelRankingEntry {
    PublicModelRankingEntry {
        provider: row.provider.clone(),
        model: row.model.clone(),
        rank_zenith: row.rank_zenith,
        rank_tokens: row.rank_tokens,
        rank_delta_vs_tokens: row.rank_delta_vs_tokens,
        turns: row.turns,
        completed_turns: row.completed_turns,
        sample_confidence: row.sample_confidence,
        confidence_tier: row.confidence_tier,
        verified_ship_rate: row.verified_ship_rate,
        turn_latency: PublicLatencySummary {
            count: row.turn_latency.count,
            p50_ms: row.turn_latency.p50_ms,
            mean_ms: row.turn_latency.mean_ms,
        },
        total_prompt_tokens: row.total_prompt_tokens,
        total_completion_tokens: row.total_completion_tokens,
        kv_cache_hit_rate: row.kv_cache_hit_rate,
        zenith_velocity_score: row.zenith_velocity_score,
        workday_40_turns: WorkdayProjection {
            turns_per_day: row.workday_40_turns.turns_per_day,
            total_wait_minutes: row.workday_40_turns.total_wait_minutes,
            expected_shipped_turns: row.workday_40_turns.expected_shipped_turns,
            expected_interruptions: row.workday_40_turns.expected_interruptions,
            estimated_daily_usd: None,
        },
        archetype: row.archetype.clone(),
        take_home: row.take_home.clone(),
        verified_ship_share: row.verified_ship_share,
        raw_token_share: row.raw_token_share,
        trend_score_delta: row.trend_score_delta,
        provider_display_name: row.provider_display_name.clone(),
        provider_monogram: row.provider_monogram.clone(),
        provider_color: row.provider_color.clone(),
        provider_tier: row.provider_tier.clone(),
        model_display_name: row.model_display_name.clone(),
        model_role: row.model_role.clone(),
        is_catalog_model: row.is_catalog_model,
        total_cached_prompt_tokens: row.total_cached_prompt_tokens,
        total_uncached_prompt_tokens: row.total_uncached_prompt_tokens,
        total_reasoning_tokens: row.total_reasoning_tokens,
        avg_total_tokens_per_turn: row.avg_total_tokens_per_turn,
        input_output_token_ratio: row.input_output_token_ratio,
        tokens_per_verified_ship: row.tokens_per_verified_ship,
        exact_token_metering_rate: row.exact_token_metering_rate,
        pro_fields_redacted: true,
    }
}

pub fn redact_trends_for_public_tape(
    trends: &TelemetryTrendsResponse,
) -> PublicTelemetryTrendsResponse {
    let public_alerts: Vec<TrendAlert> = trends.alerts.iter().take(1).cloned().collect();
    let locked_alerts_count = trends.alerts.len().saturating_sub(public_alerts.len());
    let locked_movers_count = trends.movers.len();
    PublicTelemetryTrendsResponse {
        schema: trends.schema.clone(),
        source: trends.source.clone(),
        tier: DataTier::PublicTape,
        points: trends.points.clone(),
        movers: Vec::new(),
        alerts: public_alerts,
        locked_alerts_count,
        locked_movers_count,
    }
}

pub fn redact_economics_for_public_tape(econ: &OrgEconomicsResponse) -> PublicOrgEconomicsResponse {
    let models = econ
        .models
        .iter()
        .map(|m: &ModelRunEconomics| PublicModelRunEconomics {
            provider: m.provider.clone(),
            model: m.model.clone(),
            archetype: m.archetype.clone(),
            billing_mode: m.billing_mode.clone(),
            turns: m.turns,
            zenith_velocity_score: m.zenith_velocity_score,
            verified_ship_rate: m.verified_ship_rate,
            p50_ms: m.p50_ms,
            kv_cache_hit_rate: m.kv_cache_hit_rate,
            trend_direction: m.trend_direction,
            efficiency_quadrant: m.efficiency_quadrant,
            recommended_role: m.recommended_role.clone(),
            pro_fields_redacted: true,
        })
        .collect();
    PublicOrgEconomicsResponse {
        schema: econ.schema.clone(),
        source: econ.source.clone(),
        tier: DataTier::PublicTape,
        bulk_export_allowed: false,
        models,
    }
}
