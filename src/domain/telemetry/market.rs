// [LAYER: DOMAIN]
//! Pure 0%-I/O CoinMarketCap-style AI Model Tokenomics & Provider Exchange contracts
//! (`meowacc.market/v1`).
//!
//! Unifies canonical model assets (Tokens/Currencies), cross-provider execution venues
//! (Markets/Pairs), and all 65+ Factory providers (Exchanges) into one authoritative schema.

use serde::{Deserialize, Serialize};

use super::curated::CuratedScheduleMetadata;
use super::providers::RankingProviderTier;
use super::types::{
    BottleneckKind, ConfidenceTier, EfficiencyQuadrant, ScoreBreakdown, WorkdayProjection,
};

pub const MARKET_SNAPSHOT_SCHEMA_V1: &str = "meowacc.market/v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketChartPoint {
    pub ts_ms: u64,
    pub turns: u64,
    pub verified_ships: u64,
    pub ship_rate: f64,
    pub velocity: f64,
    pub verified_token_cap: u64,
    pub raw_token_volume: u64,
    pub kv_cache_hit_rate: f64,
    pub p50_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryTopAsset {
    pub slug: String,
    pub display_name: String,
    pub ticker: String,
    pub provider_monogram: String,
    pub provider_color: String,
    pub verified_token_cap: u64,
}

/// CoinMarketCap-style AI Tokenomics Category / Sector rollup (e.g. Frontier Labs,
/// Subscription Transports, Local Sovereign $0, Efficiency Leaders, High-Cache Prefix Champions).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketCategorySummary {
    pub slug: String,
    pub name: String,
    pub tagline: String,
    pub kind: String,
    pub verified_token_cap: u64,
    pub verified_cap_share_pct: f64,
    pub raw_token_volume: u64,
    pub turns: u64,
    pub verified_ship_rate: f64,
    pub avg_kv_cache_hit_rate: f64,
    pub median_p50_ms: u64,
    pub asset_count: usize,
    pub live_providers_count: usize,
    pub catalog_providers_count: usize,
    pub top_assets: Vec<CategoryTopAsset>,
    pub sparkline_7d: Vec<f64>,
    pub sparkline_tone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VelocitySentimentIndex {
    pub score: u8,
    pub label: String,
    pub tone: String,
    pub ship_component: u8,
    pub cache_component: u8,
    pub speed_component: u8,
    pub hygiene_component: u8,
}

/// CoinMarketCap "Altcoin Season Index" equivalent for AI Model Tokenomics:
/// `0 = Frontier Cloud Season`, `50 = Hybrid Routing`, `100 = Sovereign Local Season`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeasonIndex {
    pub score: u8,
    pub label: String,
    pub local_share_pct: f64,
    pub subscription_share_pct: f64,
    pub cloud_metered_share_pct: f64,
    pub local_outperforming_count: usize,
    pub evaluated_models_count: usize,
}

/// CoinMarketCap-style Gainers, Laggards, Cap Inversions, Fastest, and KV-Cache Leaders feed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketMoversSummary {
    pub gainers: Vec<CanonicalModelAsset>,
    pub laggards: Vec<CanonicalModelAsset>,
    pub inversions: Vec<CanonicalModelAsset>,
    pub fastest: Vec<CanonicalModelAsset>,
    pub cache_leaders: Vec<CanonicalModelAsset>,
}

/// Quantitative market signal / anomaly alert emitted by `GET /api/market/v1/signals`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketSignalEntry {
    pub id: String,
    pub kind: String,
    pub severity: String,
    pub title: String,
    pub detail: String,
    pub model_slug: String,
    pub ticker: String,
    pub provider_id: String,
    pub metric_label: String,
}

/// CoinMarketCap "Chain Rankings" equivalent: aggregates providers & models by wire protocol / runtime.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketProtocolSummary {
    pub protocol: String,
    pub display_name: String,
    pub verified_token_cap: u64,
    pub verified_cap_share_pct: f64,
    pub raw_token_volume: u64,
    pub turns: u64,
    pub verified_ship_rate: f64,
    pub avg_kv_cache_hit_rate: f64,
    pub median_p50_ms: u64,
    pub live_exchanges_count: usize,
    pub catalog_exchanges_count: usize,
    pub active_models_count: usize,
    pub top_exchanges: Vec<String>,
}

/// Single constituent inside the MEOW-10 Benchmark Index (CMC100 / CMC20 equivalent).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeowIndexConstituent {
    pub rank: usize,
    pub slug: String,
    pub display_name: String,
    pub ticker: String,
    pub provider_monogram: String,
    pub provider_color: String,
    pub weight_pct: f64,
    pub zenith_velocity_score: f64,
    pub verified_ship_rate: f64,
    pub verified_token_cap: u64,
    pub velocity_contribution: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeowBenchmarkIndex {
    pub name: String,
    pub symbol: String,
    pub value: f64,
    pub constituent_count: usize,
    pub total_verified_token_cap: u64,
    pub rebalance_cadence_seconds: u64,
    pub constituents: Vec<MeowIndexConstituent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketDominanceSlice {
    pub provider: String,
    pub display_name: String,
    pub monogram: String,
    pub color_hex: String,
    pub verified_share_pct: f64,
    pub raw_token_share_pct: f64,
    pub turns: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketGlobalPulse {
    pub observed_models: usize,
    pub observed_venues: usize,
    pub observed_providers: usize,
    pub factory_providers_count: usize,
    pub total_verified_token_cap: u64,
    pub total_raw_token_volume: u64,
    pub total_turns: u64,
    pub total_completed_turns: u64,
    pub total_verified_lines: u64,
    pub blended_ship_rate_pct: f64,
    pub blended_cache_hit_pct: f64,
    pub median_turn_ms: u64,
    pub p95_turn_ms: u64,
    pub total_metered_usd: f64,
    pub estimated_waste_usd: f64,
    pub top_dominance: Vec<MarketDominanceSlice>,
    pub cloud_ship_share_pct: f64,
    pub subscription_ship_share_pct: f64,
    pub local_ship_share_pct: f64,
    pub sentiment: VelocitySentimentIndex,
    #[serde(default)]
    pub season_index: Option<SeasonIndex>,
    #[serde(default)]
    pub meow_composite_index: f64,
    pub global_sparkline: Vec<f64>,
    pub global_sparkline_delta: f64,
    #[serde(default)]
    pub chart_series: Vec<MarketChartPoint>,
    pub efficiency_leaders_count: usize,
    pub spend_traps_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VenueArbitrageSummary {
    pub venue_count: usize,
    pub cheapest_provider: Option<String>,
    pub cheapest_ship_cost_usd: Option<f64>,
    pub fastest_provider: Option<String>,
    pub fastest_p50_ms: u64,
    pub best_cache_provider: Option<String>,
    pub best_cache_hit_rate: f64,
    pub cost_spread_pct: Option<f64>,
    pub latency_spread_ratio: Option<f64>,
}

/// A single `(provider, model)` execution venue — equivalent to a CoinMarketCap Market Pair
/// (e.g., `GPT-5.6 Terra @ OpenAI Direct` vs `GPT-5.6 Terra @ OpenAI Codex`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelVenueMarket {
    pub key: String,
    pub canonical_slug: String,
    pub provider: String,
    pub provider_display_name: String,
    pub provider_monogram: String,
    pub provider_color: String,
    pub provider_tier: RankingProviderTier,
    pub wire_protocol: String,
    pub model: String,
    pub display_name: String,
    pub ticker: String,
    pub model_role: String,
    pub context_window_tokens: u64,
    pub is_local: bool,

    pub rank_verified_cap: usize,
    pub rank_raw_cap: usize,
    pub cap_inversion_delta: i32,

    pub zenith_velocity_score: f64,
    pub verified_ship_rate: f64,
    pub confidence_tier: ConfidenceTier,
    pub sample_confidence: f64,
    pub turns: u64,
    pub completed_turns: u64,

    pub verified_token_cap: u64,
    pub verified_cap_share_pct: f64,
    pub raw_token_volume: u64,
    pub raw_cap_share_pct: f64,

    pub fresh_prompt_tokens: u64,
    pub cached_prompt_tokens: u64,
    pub completion_tokens: u64,
    pub reasoning_tokens: u64,
    pub kv_cache_hit_rate: f64,
    pub kv_prefix_stability_rate: f64,
    pub exact_token_metering_rate: f64,

    pub unit_ship_cost_usd: Option<f64>,
    pub cost_per_run_usd: Option<f64>,
    pub effective_cost_per_1m_tok_usd: Option<f64>,
    pub failure_waste_tax_pct: Option<f64>,
    pub billing_mode: String,
    pub billing_badge: String,
    pub efficiency_quadrant: EfficiencyQuadrant,

    pub p50_ms: u64,
    pub p95_ms: u64,
    pub ttft_p50_ms: u64,
    pub tokens_per_verified_line: Option<f64>,
    pub verified_lines_changed: u64,

    pub momentum_delta: f64,
    pub latency_delta_pct: Option<f64>,
    pub sparkline_7d: Vec<f64>,
    pub sparkline_24h: Vec<f64>,
    pub sparkline_tone: String,
    pub sparkline_source: String,
    #[serde(default)]
    pub chart_series: Vec<MarketChartPoint>,

    pub score_breakdown: ScoreBreakdown,
    pub workday_40_turns: WorkdayProjection,
    pub archetype: String,
    pub dominant_bottleneck: BottleneckKind,
    pub take_home: String,
}

/// Consolidated canonical AI Model Asset — equivalent to a CoinMarketCap Currency (`/models/[slug]`),
/// aggregating all provider venues serving that model plus cross-provider arbitrage spreads.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonicalModelAsset {
    pub slug: String,
    pub canonical_model_id: String,
    pub display_name: String,
    pub ticker: String,
    pub model_role: String,
    pub context_window_tokens: u64,

    pub primary_provider: String,
    pub primary_provider_display_name: String,
    pub primary_provider_monogram: String,
    pub primary_provider_color: String,
    pub primary_provider_tier: RankingProviderTier,
    pub is_local: bool,

    pub rank_verified_cap: usize,
    pub rank_raw_cap: usize,
    pub cap_inversion_delta: i32,
    pub venue_count: usize,

    pub zenith_velocity_score: f64,
    pub verified_ship_rate: f64,
    pub confidence_tier: ConfidenceTier,
    pub sample_confidence: f64,
    pub turns: u64,
    pub completed_turns: u64,

    pub verified_token_cap: u64,
    pub verified_cap_share_pct: f64,
    pub raw_token_volume: u64,
    pub raw_cap_share_pct: f64,

    pub fresh_prompt_tokens: u64,
    pub cached_prompt_tokens: u64,
    pub completion_tokens: u64,
    pub reasoning_tokens: u64,
    pub kv_cache_hit_rate: f64,
    pub kv_prefix_stability_rate: f64,
    pub exact_token_metering_rate: f64,

    pub best_unit_ship_cost_usd: Option<f64>,
    pub effective_cost_per_1m_tok_usd: Option<f64>,
    pub failure_waste_tax_pct: Option<f64>,
    pub billing_mode: String,
    pub billing_badge: String,
    pub efficiency_quadrant: EfficiencyQuadrant,

    pub p50_ms: u64,
    pub p95_ms: u64,
    pub ttft_p50_ms: u64,
    pub tokens_per_verified_line: Option<f64>,
    pub verified_lines_changed: u64,

    pub momentum_delta: f64,
    pub sparkline_7d: Vec<f64>,
    pub sparkline_24h: Vec<f64>,
    pub sparkline_tone: String,
    pub sparkline_source: String,
    #[serde(default)]
    pub chart_series: Vec<MarketChartPoint>,
    #[serde(default)]
    pub first_seen_at_ms: Option<u64>,
    #[serde(default)]
    pub last_seen_at_ms: Option<u64>,

    pub score_breakdown: ScoreBreakdown,
    pub workday_40_turns: WorkdayProjection,
    pub archetype: String,
    pub dominant_bottleneck: BottleneckKind,
    pub take_home: String,

    pub arbitrage: VenueArbitrageSummary,
    pub venues: Vec<ModelVenueMarket>,
}

/// AI Provider / Inference Venue — equivalent to a CoinMarketCap Spot Exchange (`/providers/[id]`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderExchangeEntry {
    pub id: String,
    pub display_name: String,
    pub monogram: String,
    pub color_hex: String,
    pub tier: RankingProviderTier,
    pub wire_protocol: String,
    pub billing_hint: String,
    pub is_local: bool,
    pub observed_live: bool,

    pub rank_exchange: Option<usize>,
    pub exchange_score: f64,
    pub verified_ship_rate: f64,
    pub turns: u64,
    pub completed_turns: u64,
    pub active_models_count: usize,
    pub catalog_models_count: usize,

    pub verified_token_cap: u64,
    pub verified_ship_share_pct: f64,
    pub raw_token_volume: u64,
    pub raw_token_share_pct: f64,
    pub share_illusion_delta_pct: f64,

    pub avg_kv_cache_hit_rate: f64,
    pub median_p50_ms: u64,
    pub median_ttft_ms: u64,
    pub metered_usd_total: f64,
    pub failure_waste_tax_pct: Option<f64>,

    pub sparkline_7d: Vec<f64>,
    pub sparkline_tone: String,
    #[serde(default)]
    pub chart_series: Vec<MarketChartPoint>,
    pub listed_models: Vec<ModelVenueMarket>,
    pub catalog_model_ids: Vec<String>,
}

/// Top canonical model observed within a specific AI coding harness.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarnessTopModel {
    pub slug: String,
    pub display_name: String,
    pub ticker: String,
    pub provider: String,
    pub provider_display_name: String,
    pub raw_token_volume: u64,
    pub raw_token_share_pct: f64,
    pub turns: u64,
}

/// Per-provider routing breakdown inside a specific AI coding harness.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarnessProviderShare {
    pub provider: String,
    pub provider_display_name: String,
    pub provider_monogram: String,
    pub provider_color: String,
    pub wire_protocol: String,
    pub turns: u64,
    pub completed_turns: u64,
    pub verified_ship_rate: f64,
    pub raw_token_volume: u64,
    pub raw_token_share_pct: f64,
    pub verified_token_cap: u64,
    pub avg_kv_cache_hit_rate: f64,
    pub median_p50_ms: u64,
    pub unique_models_count: usize,
}

/// Granular `(Provider, Model)` pairing observed inside a specific AI coding harness.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarnessProviderModelPair {
    pub key: String,
    pub provider: String,
    pub provider_display_name: String,
    pub provider_monogram: String,
    pub provider_color: String,
    pub model_slug: String,
    pub model_display_name: String,
    pub model_ticker: String,
    pub turns: u64,
    pub completed_turns: u64,
    pub verified_ship_rate: f64,
    pub raw_token_volume: u64,
    pub raw_token_share_pct: f64,
    pub verified_token_cap: u64,
    pub avg_kv_cache_hit_rate: f64,
    pub median_p50_ms: u64,
    pub verified_lines_changed: u64,
}

/// AI Coding Harness ecosystem leaderboard entry (e.g. HEAV3NS-CODE, Claude Code, Cursor, Codex CLI).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketHarnessSummary {
    pub id: String,
    pub display_name: String,
    pub monogram: String,
    pub color_hex: String,
    pub category: String,
    pub category_slug: String,
    pub sync_transport: String,
    #[serde(default)]
    pub provider_strategy: String,
    #[serde(default)]
    pub provider_strategy_label: String,
    #[serde(default)]
    pub native_providers: Vec<String>,
    #[serde(default)]
    pub supports_byok: bool,
    #[serde(default)]
    pub supports_local_models: bool,
    pub config_path: String,
    pub summary: String,
    pub observed_live: bool,
    pub rank_harness: Option<usize>,

    pub turns: u64,
    pub completed_turns: u64,
    pub verified_ship_rate: f64,
    pub verified_token_cap: u64,
    pub verified_cap_share_pct: f64,
    pub raw_token_volume: u64,
    pub raw_token_share_pct: f64,
    pub fresh_prompt_tokens: u64,
    pub cached_prompt_tokens: u64,
    pub completion_tokens: u64,
    pub reasoning_tokens: u64,

    pub avg_kv_cache_hit_rate: f64,
    pub median_p50_ms: u64,
    pub p95_ms: u64,
    pub verified_lines_changed: u64,
    pub tokens_per_turn: u64,
    pub velocity_score: f64,
    pub failure_waste_tax_pct: Option<f64>,
    pub metered_usd_total: f64,

    pub unique_models_count: usize,
    pub unique_providers_count: usize,
    pub top_models: Vec<HarnessTopModel>,
    pub top_providers: Vec<String>,
    #[serde(default)]
    pub provider_breakdown: Vec<HarnessProviderShare>,
    #[serde(default)]
    pub provider_model_matrix: Vec<HarnessProviderModelPair>,
    #[serde(default)]
    pub chart_series: Vec<MarketChartPoint>,
    #[serde(default)]
    pub first_seen_at_ms: Option<u64>,
    #[serde(default)]
    pub last_seen_at_ms: Option<u64>,
}

/// Dedicated `/api/market/v1/harnesses` response with ecosystem totals.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketHarnessesResponse {
    pub schema: String,
    pub window: String,
    pub schedule: CuratedScheduleMetadata,
    pub observed_harnesses: usize,
    pub catalog_harnesses: usize,
    pub total_raw_tokens: u64,
    pub total_verified_cap: u64,
    pub total_turns: u64,
    pub external_mcp_share_pct: f64,
    pub harnesses: Vec<MarketHarnessSummary>,
}

/// Unified authoritative CoinMarketCap-grade snapshot (`meowacc.market/v1`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketSnapshotResponse {
    pub schema: String,
    pub window: String,
    pub schedule: CuratedScheduleMetadata,
    pub global: MarketGlobalPulse,
    pub assets: Vec<CanonicalModelAsset>,
    pub venues: Vec<ModelVenueMarket>,
    pub exchanges: Vec<ProviderExchangeEntry>,
    #[serde(default)]
    pub categories: Vec<MarketCategorySummary>,
    #[serde(default)]
    pub harnesses: Vec<MarketHarnessSummary>,
}

/// Strips transport/routing suffixes (e.g., `(Codex)`, `-codex`, provider prefixes like `openai/`)
/// to produce a clean canonical model key for cross-provider market consolidation.
pub fn normalize_canonical_model_key(raw_model: &str) -> String {
    let trimmed = raw_model.trim();
    let without_vendor = trimmed
        .rsplit_once('/')
        .map(|(_, tail)| tail)
        .unwrap_or(trimmed);
    let lower = without_vendor.to_ascii_lowercase();
    let stripped = lower
        .replace("(codex)", "")
        .replace(" codex", "")
        .trim_end_matches("-codex")
        .trim_end_matches("_codex")
        .trim()
        .to_string();
    let mut slug = String::with_capacity(stripped.len());
    let mut prev_dash = false;
    for ch in stripped.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            prev_dash = false;
        } else if (ch == '-' || ch == '_' || ch == '.' || ch == ' ')
            && !prev_dash
            && !slug.is_empty()
        {
            slug.push('-');
            prev_dash = true;
        }
    }
    let cleaned = slug.trim_matches('-').to_string();
    if cleaned.is_empty() {
        "unknown-model".to_string()
    } else {
        cleaned
    }
}

/// Produces a clean URL-safe slug for `/models/[slug]`.
pub fn canonical_model_slug(raw_model: &str) -> String {
    normalize_canonical_model_key(raw_model)
}

/// Strips parenthetical venue tags like ` (Codex)` from a model display label for the canonical asset name.
pub fn canonical_model_display_name(display_name: &str) -> String {
    let trimmed = display_name.trim();
    if let Some(idx) = trimmed.find(" (") {
        if trimmed.ends_with(')') {
            let head = trimmed[..idx].trim();
            if !head.is_empty() {
                return head.to_string();
            }
        }
    }
    trimmed.to_string()
}

/// Deterministic exchange ticker symbol (matches frontend `deriveModelTicker`).
pub fn derive_model_ticker(provider: &str, model: &str) -> String {
    let lower = model.trim().to_ascii_lowercase();
    let is_codex = provider.to_ascii_lowercase().contains("codex") || lower.contains("codex");

    // Extract first numeric version token like "6.3" -> "63" or "4.5" -> "45"
    let mut ver_digits = String::new();
    let mut seen_digit = false;
    for ch in lower.chars() {
        if ch.is_ascii_digit() {
            seen_digit = true;
            if ver_digits.len() < 3 {
                ver_digits.push(ch);
            }
        } else if seen_digit && ch == '.' {
            continue;
        } else if seen_digit {
            break;
        }
    }

    let suffix = if lower.contains("pro") {
        "P"
    } else if lower.contains("luna") {
        "L"
    } else if lower.contains("astra") {
        "A"
    } else if lower.contains("terra") {
        "T"
    } else if lower.contains("mini") {
        "M"
    } else if lower.contains("flash") {
        "F"
    } else {
        ""
    };

    if lower.contains("claude") {
        let fam = if lower.contains("opus") {
            "CLD-O"
        } else if lower.contains("haiku") {
            "CLD-H"
        } else {
            "CLD-S"
        };
        let v = if ver_digits.is_empty() {
            "4"
        } else {
            ver_digits.as_str()
        };
        return format!("{fam}{v}");
    }
    if lower.contains("gpt") || lower.contains("codex") {
        let prefix = if is_codex { "CDX" } else { "GPT" };
        let code = format!("{ver_digits}{suffix}");
        return if code.is_empty() {
            prefix.to_string()
        } else {
            format!("{prefix}-{code}")
        };
    }
    if lower.starts_with('o') && lower.chars().nth(1).is_some_and(|c| c.is_ascii_digit()) {
        let num = lower.chars().nth(1).unwrap_or('3');
        let tag = if lower.contains("mini") {
            "M"
        } else if lower.contains("pro") {
            "P"
        } else {
            ""
        };
        return format!("O{num}{tag}");
    }
    if lower.contains("gemini") {
        let code = format!(
            "{}{}",
            if ver_digits.is_empty() {
                "25"
            } else {
                ver_digits.as_str()
            },
            suffix
        );
        return format!("GEM-{code}");
    }
    if lower.contains("deepseek") {
        let sub = if lower.contains("r1") {
            "R1"
        } else if lower.contains("v3") {
            "V3"
        } else if !ver_digits.is_empty() {
            ver_digits.as_str()
        } else {
            "1"
        };
        return format!("DSK-{sub}");
    }
    if lower.contains("qwen") {
        let code = format!("{ver_digits}{suffix}");
        return if code.is_empty() {
            "QWN".to_string()
        } else {
            format!("QWN-{code}")
        };
    }
    if lower.contains("glm") {
        return if ver_digits.is_empty() {
            "GLM".to_string()
        } else {
            format!("GLM-{ver_digits}")
        };
    }
    if lower.contains("grok") {
        return if ver_digits.is_empty() {
            "GRK".to_string()
        } else {
            format!("GRK-{ver_digits}")
        };
    }
    if lower.contains("mistral") || lower.contains("codestral") || lower.contains("devstral") {
        let code = format!("{ver_digits}{suffix}");
        return if code.is_empty() {
            "MST".to_string()
        } else {
            format!("MST-{code}")
        };
    }
    if lower.contains("llama") {
        return if ver_digits.is_empty() {
            "LLM".to_string()
        } else {
            format!("LLM-{ver_digits}")
        };
    }
    if lower.contains("kimi") {
        return if ver_digits.is_empty() {
            "KMI".to_string()
        } else {
            format!("KMI-{ver_digits}")
        };
    }
    if lower.contains("minimax") {
        return if ver_digits.is_empty() {
            "MMX".to_string()
        } else {
            format!("MMX-{ver_digits}")
        };
    }

    let tokens: Vec<String> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_uppercase())
        .collect();
    if tokens.is_empty() {
        return provider
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(4)
            .collect::<String>()
            .to_ascii_uppercase();
    }
    let head: String = tokens[0].chars().take(3).collect();
    if tokens.len() > 1 {
        let tail: String = tokens[tokens.len() - 1].chars().take(3).collect();
        if tail != head {
            return format!("{head}-{tail}");
        }
    }
    head
}
