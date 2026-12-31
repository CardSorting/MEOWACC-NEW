// [LAYER: CORE]
//! Shared data structures and pure scoring helpers for `CW-METH-2026.1`.

use crate::domain::{
    BehavioralPenaltyAssessment, CreditRating, EvidenceSufficiency, PillarAssessment, PillarBand,
    PillarId, ProviderTransportForensics, RankingProviderDescriptor, RankingProviderTier,
    RatingOutlook, SurveillanceTrigger,
};

#[derive(Debug, Clone)]
pub struct ProviderTelemetryEvidence {
    pub provider_id: String,
    pub turns: u64,
    pub completed_turns: u64,
    pub failed_turns: u64,
    pub cancelled_turns: u64,
    pub rolled_back_turns: u64,
    pub deferred_turns: u64,
    pub verified_ship_rate: f64,
    /// Provider delivery rate excluding user-initiated cancellations:
    /// `completed_turns / (turns - cancelled_turns).max(1)`.
    pub provider_delivery_rate: f64,
    pub total_retries: u64,
    pub retry_rate: f64,
    pub tool_calls: u64,
    pub tool_failures: u64,
    pub p50_ms: u64,
    pub p95_ms: u64,
    pub p99_ms: u64,
    /// Harness-isolated per-round provider wait latency (strips tool exec, CAS, approval wait,
    /// and 0-token pre-inference aborts) so multi-round agent loops are fairly comparable.
    pub provider_round_p50_ms: u64,
    pub provider_round_p95_ms: u64,
    pub provider_round_p99_ms: u64,
    /// Workload-invariant output decode latency in microseconds per output token (TPOT),
    /// measured across completed generation turns (>= 50 completion tokens) so a 12,000-token
    /// refactor is never mistaken for a latency spike relative to a 300-token reply.
    pub tpot_p50_us: Option<u64>,
    pub tpot_p95_us: Option<u64>,
    pub tpot_sample_count: u64,
    pub inference_turns: u64,
    pub ttft_p50_ms: u64,
    pub ttft_p95_ms: u64,
    pub tail_ratio: Option<f64>,
    pub bucket_latency_cv: Option<f64>,
    pub ship_rate_swing_pct: Option<f64>,
    pub distinct_time_buckets: usize,
    pub degraded_buckets: usize,
    pub latency_spike_buckets: usize,
    pub overlapped_outage_latency_buckets: usize,
    pub recovery_trajectory: String,
    pub active_models_count: usize,
    pub max_model_concentration_pct: f64,
    pub kv_cache_hit_rate: f64,
    pub kv_prefix_stability_rate: f64,
    pub exact_token_metering_rate: f64,
    pub failure_waste_tax_pct: Option<f64>,
    pub metered_usd_total: f64,
    pub metered_turns: u64,
    pub subscription_turns: u64,
    pub local_turns: u64,
    pub parallel_tool_turns: u64,
    // Directly observed HEAV3NS-MICRO provider transport & credit forensics (Pillar 7)
    pub rate_limit_hits: u64,
    pub server_error_hits: u64,
    pub timeout_hits: u64,
    pub network_error_hits: u64,
    pub budget_error_hits: u64,
    pub contract_error_hits: u64,
    pub auth_error_hits: u64,
    pub fallback_model_turns: u64,
    pub provider_failover_turns: u64,
    pub failed_primary_failover_events: u64,
    pub rescue_failover_turns: u64,
    pub backoff_wait_ms_total: u64,
    pub avg_intra_turn_jitter: Option<f64>,
    pub window_start_ms: Option<u64>,
    pub window_end_ms: Option<u64>,
}

impl ProviderTelemetryEvidence {
    pub fn to_transport_forensics(&self) -> ProviderTransportForensics {
        ProviderTransportForensics {
            rate_limit_hits: self.rate_limit_hits,
            server_error_hits: self.server_error_hits,
            timeout_hits: self.timeout_hits,
            network_error_hits: self.network_error_hits,
            budget_error_hits: self.budget_error_hits,
            contract_error_hits: self.contract_error_hits,
            auth_error_hits: self.auth_error_hits,
            fallback_model_turns: self.fallback_model_turns,
            provider_failover_turns: self.provider_failover_turns,
            failed_primary_failover_events: self.failed_primary_failover_events,
            rescue_failover_turns: self.rescue_failover_turns,
            backoff_wait_ms_total: self.backoff_wait_ms_total,
            avg_intra_turn_jitter: self.avg_intra_turn_jitter,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AlgorithmicProviderAssessment {
    pub provider: RankingProviderDescriptor,
    pub telemetry: ProviderTelemetryEvidence,
    pub sufficiency: EvidenceSufficiency,
    pub indicated_rating: CreditRating,
    pub indicated_outlook: RatingOutlook,
    pub pillars: Vec<PillarAssessment>,
    pub behavioral_penalty: BehavioralPenaltyAssessment,
    pub structural_caps_applied: Vec<String>,
    pub principal_strengths: Vec<String>,
    pub principal_weaknesses: Vec<String>,
    pub key_credit_risks: Vec<String>,
    pub upgrade_triggers: Vec<String>,
    pub downgrade_triggers: Vec<String>,
    pub analytical_assumptions: Vec<String>,
    pub evidence_limitations: Vec<String>,
    pub headline_rationale: String,
    pub triggers: Vec<SurveillanceTrigger>,
}

pub(super) fn percentile_u64(sorted: &[u64], pct: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = (((sorted.len().saturating_sub(1)) as f64) * pct.clamp(0.0, 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

pub(super) fn band_from_score(score: f64) -> PillarBand {
    if score >= 88.0 {
        PillarBand::Prime
    } else if score >= 76.0 {
        PillarBand::Strong
    } else if score >= 63.0 {
        PillarBand::Adequate
    } else if score >= 50.0 {
        PillarBand::Constrained
    } else if score >= 36.0 {
        PillarBand::Weak
    } else {
        PillarBand::Impaired
    }
}

pub(super) fn severity_weight(sev: &str) -> f64 {
    match sev.trim().to_ascii_lowercase().as_str() {
        "critical" => 26.0,
        "high" => 16.0,
        "medium" => 9.0,
        "low" => 4.0,
        _ => 6.0,
    }
}

pub(super) fn archetype_pillar_role(tier: RankingProviderTier, pillar: PillarId) -> String {
    match (tier, pillar) {
        (RankingProviderTier::Flagship, PillarId::OperationalReliability) => {
            "Primary Structural Anchor (Direct Frontier Lab)".to_string()
        }
        (RankingProviderTier::Flagship, PillarId::PlatformGovernance) => {
            "Elevated Governance Sensitivity (First-Party API Owner)".to_string()
        }
        (RankingProviderTier::FastRouter, PillarId::ExecutionConsistency) => {
            "Primary Structural Anchor (Multi-Route Latency Discipline)".to_string()
        }
        (RankingProviderTier::FastRouter, PillarId::CommercialIntegrity) => {
            "Elevated Commercial Sensitivity (Pass-Through Metering & Pricing)".to_string()
        }
        (RankingProviderTier::SubscriptionHub, PillarId::BehavioralRisk) => {
            "Elevated Behavioral Sensitivity (Quota & Throttling Regime Risk)".to_string()
        }
        (RankingProviderTier::LocalCustom, PillarId::CommercialIntegrity) => {
            "Zero Vendor Counterparty Risk ($0/tok Sovereign Local Runtime)".to_string()
        }
        (RankingProviderTier::LocalCustom, PillarId::OperationalReliability) => {
            "Dominant Execution Anchor (Local Runtime Stability)".to_string()
        }
        (_, PillarId::BehavioralRisk) => {
            "Non-Linear Notch Modifier (Correlation-Deduplicated Volatility)".to_string()
        }
        _ => "Supporting Institutional Pillar (Contextual Synthesis)".to_string(),
    }
}

pub(super) fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
