// [LAYER: CORE]
//! Formal `CW-METH-2026.1` six-pillar non-linear credit rating methodology,
//! behavioral volatility penalty engine (with anti-double-counting correlation dampener),
//! evidence sufficiency gates, and automated surveillance trigger detection.

use std::collections::{BTreeMap, BTreeSet};

use crate::domain::{
    AnalyticalSeparationNote, BehavioralPenaltyAssessment, BillingKind, CreditRating,
    CreditWatchDirection, EvidenceItem, EvidenceOrigin, EvidenceSufficiency,
    ExternalEvidenceRecord, MethodologyPillarSpec, MethodologySpec, PillarAssessment, PillarBand,
    PillarId, PrefixStabilityKind, ProviderTransportForensics, RankingProviderDescriptor,
    RankingProviderTier, RatingOutlook, RatingScaleDefinition, SurveillanceTrigger, TelemetryEvent,
    TurnOutcome, CREDITWATCH_AGENCY_NAME, CREDITWATCH_METHODOLOGY_VERSION, CREDITWATCH_MOTTO,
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

#[derive(Default)]
struct BucketStats {
    turns: u64,
    non_cancelled_turns: u64,
    completed: u64,
    failed: u64,
    provider_round_ms: Vec<u64>,
    tpot_us: Vec<u64>,
}

fn percentile_u64(sorted: &[u64], pct: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = (((sorted.len().saturating_sub(1)) as f64) * pct.clamp(0.0, 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn band_from_score(score: f64) -> PillarBand {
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

pub fn build_methodology_spec() -> MethodologySpec {
    let rating_scale = CreditRating::ALL_INCLUDING_NR
        .iter()
        .map(|r| RatingScaleDefinition {
            code: r.as_str().to_string(),
            classification: r.classification().to_string(),
            grade_category: r.grade_category().to_string(),
            credit_rank: r.credit_rank(),
            definition: r.definition().to_string(),
        })
        .collect();

    let pillars = vec![
        MethodologyPillarSpec {
            pillar: PillarId::OperationalReliability,
            numeral: "I".to_string(),
            title: "Operational Reliability".to_string(),
            mandate: "Evaluates historical provider delivery completion (separating user cancellations from provider faults), incident frequency, retry overhead, failure clustering, and turn-weighted recovery across observation periods.".to_string(),
            indicators: vec![
                "Observed provider delivery rate (excluding user-initiated cancellations) and raw verified ship rate".to_string(),
                "Hard failure, CI-gate rejection, and transactional rollback density".to_string(),
                "Upstream HTTP 5xx/timeout/failover incidence, retry amplification, and multi-turn degraded bucket density".to_string(),
                "Turn-weighted post-incident recovery trajectory across chronological buckets".to_string(),
            ],
            interaction_rule: "Acts as a primary structural floor: Impaired Operational Reliability (<36) caps creditworthiness at C/D regardless of cheap pricing or fast median latency.".to_string(),
        },
        MethodologyPillarSpec {
            pillar: PillarId::ExecutionConsistency,
            numeral: "II".to_string(),
            title: "Execution Consistency".to_string(),
            mandate: "Assesses harness-isolated per-round provider wait latency distributions (stripping local tool builds, CAS snapshots, human approvals, and 0-token aborts), tail-latency ratios (p95/p50), TTFT stability, and cross-bucket variance.".to_string(),
            indicators: vec![
                "Per-round provider wait distribution (p50, p95, p99) and tail expansion ratio".to_string(),
                "Cross-bucket per-round provider latency coefficient of variation (CV)".to_string(),
                "TTFT p50/p95 spread and multi-round intra-turn jitter on active inference turns".to_string(),
            ],
            interaction_rule: "Interacts non-linearly with Behavioral Risk: fast median speed cannot offset severe tail-latency whipsaws.".to_string(),
        },
        MethodologyPillarSpec {
            pillar: PillarId::InfrastructureResilience,
            numeral: "III".to_string(),
            title: "Infrastructure Resilience".to_string(),
            mandate: "Measures capacity continuity, exact KV-cache prefix retention and reuse (cached_prompt_tokens / prompt_tokens), HTTP 429/5xx/failover endurance, and rescue failover reliability under load.".to_string(),
            indicators: vec![
                "KV-cache prefix stability (Pinned/Stable vs Repinned/Drift) and exact cached-prompt hit ratio".to_string(),
                "HTTP 429 throttling, network transport errors, upstream 5xx/timeout faults, and primary failover cascades".to_string(),
                "Observed fallback rescue credit and multi-bucket continuity under parallel tool workloads".to_string(),
            ],
            interaction_rule: "Reinforces or constrains the Investment Grade boundary; sustained throttling, primary failover cascades, or persistent prefix invalidation caps Prime eligibility.".to_string(),
        },
        MethodologyPillarSpec {
            pillar: PillarId::CommercialIntegrity,
            numeral: "IV".to_string(),
            title: "Commercial Integrity".to_string(),
            mandate: "Examines exact volume-weighted provider token metering discipline, failure waste tax on metered turns, billing transparency (metered vs opaque subscription seats), and documented pricing or SLA discrepancies.".to_string(),
            indicators: vec![
                "Volume-weighted exact provider-reported token metering rate (excluding 0-token pre-inference aborts)".to_string(),
                "Failure waste tax (% of metered spend consumed by non-shipped turns) and HTTP 402/budget errors".to_string(),
                "External evidence ledger of pricing discrepancies or billing disputes".to_string(),
            ],
            interaction_rule: "For Local/Self-Hosted ($0/tok) runtimes, vendor billing counterparty risk is absent and weight shifts to Pillars I–III. Unmetered/subscription seats are capped below Prime until metered billing transparency is observed; confirmed material pricing discrepancies cap cloud ratings at BB.".to_string(),
        },
        MethodologyPillarSpec {
            pillar: PillarId::PlatformGovernance,
            numeral: "V".to_string(),
            title: "Platform Governance".to_string(),
            mandate: "Tracks concrete harness-observed wire-protocol conformance, tool-call schema reliability, HTTP 400/422 contract faults, HTTP 401/403 authentication integrity, and documented breaking API changes — awarding zero credit for unverified marketing claims or documentation URLs.".to_string(),
            indicators: vec![
                "Harness-observed wire conformance (exact usage reporting and provider delivery integrity)".to_string(),
                "Observed tool-call schema success rate (credited only when >= 5 tool calls are observed)".to_string(),
                "HTTP 400/422 contract/schema errors, HTTP 401/403 auth faults, and external breaking-change notices".to_string(),
            ],
            interaction_rule: "Unannounced breaking API events override strong telemetry by imposing an immediate governance ceiling (<= BBB) and triggering CreditWatch Negative review.".to_string(),
        },
        MethodologyPillarSpec {
            pillar: PillarId::BehavioralRisk,
            numeral: "VI".to_string(),
            title: "Behavioral Risk".to_string(),
            mandate: "Captures unexplained performance regime shifts, extreme latency swings, repeated anomalous behavior, and structural divergence from established baselines.".to_string(),
            indicators: vec![
                "Severity, frequency, duration, materiality, and recovery of latency/outcome anomalies".to_string(),
                "Structural weakness vs isolated incident classification".to_string(),
                "Anti-double-counting correlation dampener separating outage side-effects from standalone volatility".to_string(),
            ],
            interaction_rule: "Applies explicit non-linear notch deductions (0 to 3 notches) after structural anchoring, so unpredictable providers rate below calmer, steadier peers.".to_string(),
        },
    ];

    MethodologySpec {
        agency_name: CREDITWATCH_AGENCY_NAME.to_string(),
        motto: CREDITWATCH_MOTTO.to_string(),
        version: CREDITWATCH_METHODOLOGY_VERSION.to_string(),
        effective_date: "2026-12-12".to_string(),
        thesis: "AI inference providers should be subject to ongoing institutional credit assessment based on their ability to consistently deliver, maintain service integrity, manage operational risk, and honor their economic commitments.".to_string(),
        governance_statement: "Ratings represent formal institutional credit opinions, never raw telemetry scores. Telemetry is evidence; CW-METH-2026.1 interprets evidence; the resulting credit rating, outlook, and CreditWatch status are independently maintained and auditable. Algorithmically generated assessments are explicitly labeled and never impersonate a convened human Rating Committee.".to_string(),
        rating_scale,
        pillars,
        non_linear_rules: vec![
            "No Simple Six-Pillar Averaging: Credit ratings are synthesized through structural anchoring, archetype-aware pillar relevance, weakest-link ceilings, and explicit notch deductions rather than arithmetic means.".to_string(),
            "Evidence Sufficiency Gate: Providers with fewer than 5 observed turns and no formal committee docket default to NR (Not Rated). Thin observations (5–19 turns) are capped at BBB; moderate depth (20–49 turns or single time bucket) is capped at A. Absence of failures never establishes AAA creditworthiness.".to_string(),
            "Weakest-Link Structural Floors: Impaired Operational Reliability (<36) caps the provider at C/D; Weak Reliability (<50) caps at CCC; Constrained Reliability (<65) caps at BB regardless of pricing or speed.".to_string(),
            "Archetype-Sensitive Weighting: Direct Flagship Labs face stricter governance & reliability scrutiny; Fast Routers face heightened consistency & commercial pass-through scrutiny; Subscription Engines face elevated behavioral throttling scrutiny; Local Sovereign ($0/tok) runtimes carry zero vendor billing counterparty risk and are anchored on operational execution.".to_string(),
            "CreditWatch Independence: Placing a provider on CreditWatch Positive, Negative, or Developing never automatically mutates its current rating. Resolution requires an explicit Rating Action accompanied by a formal publication.".to_string(),
        ],
        behavioral_penalty_rules: vec![
            "Predictability Premium: A steady 300ms provider with narrow tail dispersion outrates an erratic provider swinging between 100ms and 8,000ms even if both share identical mean latency.".to_string(),
            "Five-Factor Penalty Calibration: Deductions incorporate Severity, Frequency, Duration (across chronological buckets), Materiality, and Recovery status.".to_string(),
            "Structural vs Isolated Distinction: Single-bucket isolated blips with verified recovery incur 0 notch deductions and generate monitoring notes; recurring multi-bucket instability triggers 1–3 notch penalties.".to_string(),
            "Anti-Double-Counting Correlation Guard: When a latency spike occurs inside the exact same chronological bucket as a reliability failure cluster, correlated variance is dampened so a single infrastructure outage is not penalized twice.".to_string(),
        ],
        evidence_integrity_rules: vec![
            "Zero Manufactured Evidence: Every metric traces directly to zero-PII HEAV3NS-MICRO receipts, derived statistical indicators, explicitly logged external evidence, or labeled analyst judgment.".to_string(),
            "Five-Class Provenance Tagging: All facts are tagged as Directly Observed Telemetry, Derived Analytical Indicator, External Evidence, Analyst Judgment, or Algorithmically Generated Conclusion.".to_string(),
            "Reproducible Audit Trail: Every rating action records observation window bounds, methodology version, decision authority, evidence sufficiency, and a deterministic SHA-256 verification digest.".to_string(),
        ],
        separation_of_concepts: default_separation_note(),
    }
}

pub fn default_separation_note() -> AnalyticalSeparationNote {
    AnalyticalSeparationNote {
        creditworthiness: "MEOW/ACC CreditWatch Rating (AAA–D, NR): Institutional opinion on a provider's structural capacity to reliably honor operational, behavioral, governance, and commercial inference commitments over time.".to_string(),
        operational_performance: "Raw Telemetry & Latency Benchmarks (p50/p95 ms, TTFT, KV-cache hit %): Direct runtime measurements. Telemetry is evidence feeding credit analysis, not a credit rating itself.".to_string(),
        market_sentiment: "Velocity Sentiment Index & Momentum Deltas: Short-horizon adoption momentum and fleet flow dynamics across MEOW/ACC market tapes.".to_string(),
        economic_productivity: "Verified Token Cap (vTOK) & Unit Ship Cost ($/ship): Verified engineering output economics. Existing MEOW/ACC tokenomics and vTOK calculations remain strictly independent of credit ratings.".to_string(),
    }
}

pub fn aggregate_provider_telemetry(
    provider_id: &str,
    events: &[&TelemetryEvent],
    failover_attributed_events: &[&TelemetryEvent],
) -> ProviderTelemetryEvidence {
    let turns = events.len() as u64;
    if turns == 0 {
        let mut rate_limit_hits = 0u64;
        let mut server_error_hits = 0u64;
        let mut timeout_hits = 0u64;
        let mut network_error_hits = 0u64;
        let mut budget_error_hits = 0u64;
        let mut contract_error_hits = 0u64;
        let mut auth_error_hits = 0u64;
        let mut backoff_wait_ms_total = 0u64;
        let mut window_start_ms = u64::MAX;
        let mut window_end_ms = 0u64;
        for ev in failover_attributed_events {
            window_start_ms = window_start_ms.min(ev.timestamp_ms);
            window_end_ms = window_end_ms.max(ev.timestamp_ms);
            let pc = &ev.provider_credit;
            rate_limit_hits = rate_limit_hits.saturating_add(pc.rate_limit_hits as u64);
            server_error_hits = server_error_hits.saturating_add(pc.server_error_hits as u64);
            timeout_hits = timeout_hits.saturating_add(pc.timeout_hits as u64);
            network_error_hits = network_error_hits.saturating_add(pc.network_error_hits as u64);
            budget_error_hits = budget_error_hits.saturating_add(pc.budget_error_hits as u64);
            contract_error_hits = contract_error_hits.saturating_add(pc.contract_error_hits as u64);
            auth_error_hits = auth_error_hits.saturating_add(pc.auth_error_hits as u64);
            backoff_wait_ms_total = backoff_wait_ms_total.saturating_add(pc.backoff_wait_ms);
        }
        let failed_primary_failover_events = failover_attributed_events.len() as u64;
        return ProviderTelemetryEvidence {
            provider_id: provider_id.to_string(),
            turns: 0,
            completed_turns: 0,
            failed_turns: 0,
            cancelled_turns: 0,
            rolled_back_turns: 0,
            deferred_turns: 0,
            verified_ship_rate: 0.0,
            provider_delivery_rate: 0.0,
            total_retries: 0,
            retry_rate: 0.0,
            tool_calls: 0,
            tool_failures: 0,
            p50_ms: 0,
            p95_ms: 0,
            p99_ms: 0,
            provider_round_p50_ms: 0,
            provider_round_p95_ms: 0,
            provider_round_p99_ms: 0,
            tpot_p50_us: None,
            tpot_p95_us: None,
            tpot_sample_count: 0,
            inference_turns: 0,
            ttft_p50_ms: 0,
            ttft_p95_ms: 0,
            tail_ratio: None,
            bucket_latency_cv: None,
            ship_rate_swing_pct: None,
            distinct_time_buckets: 0,
            degraded_buckets: 0,
            latency_spike_buckets: 0,
            overlapped_outage_latency_buckets: 0,
            recovery_trajectory: "unobserved".to_string(),
            active_models_count: 0,
            max_model_concentration_pct: 0.0,
            kv_cache_hit_rate: 0.0,
            kv_prefix_stability_rate: 0.0,
            exact_token_metering_rate: 0.0,
            failure_waste_tax_pct: None,
            metered_usd_total: 0.0,
            metered_turns: 0,
            subscription_turns: 0,
            local_turns: 0,
            parallel_tool_turns: 0,
            rate_limit_hits,
            server_error_hits,
            timeout_hits,
            network_error_hits,
            budget_error_hits,
            contract_error_hits,
            auth_error_hits,
            fallback_model_turns: 0,
            provider_failover_turns: failed_primary_failover_events,
            failed_primary_failover_events,
            rescue_failover_turns: 0,
            backoff_wait_ms_total,
            avg_intra_turn_jitter: None,
            window_start_ms: (window_start_ms != u64::MAX).then_some(window_start_ms),
            window_end_ms: (window_end_ms > 0).then_some(window_end_ms),
        };
    }

    let mut completed_turns = 0u64;
    let mut failed_turns = 0u64;
    let mut cancelled_turns = 0u64;
    let mut rolled_back_turns = 0u64;
    let mut deferred_turns = 0u64;
    let mut total_retries = 0u64;
    let mut tool_calls = 0u64;
    let mut tool_failures = 0u64;
    let mut durations: Vec<u64> = Vec::with_capacity(events.len());
    let mut provider_round_latencies: Vec<u64> = Vec::with_capacity(events.len());
    let mut all_provider_round_latencies: Vec<u64> = Vec::with_capacity(events.len());
    let mut tpot_us_samples: Vec<u64> = Vec::with_capacity(events.len());
    let mut inference_turns = 0u64;
    let mut ttfts: Vec<u64> = Vec::new();
    let mut model_counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut prompt_total = 0u64;
    let mut cached_total = 0u64;
    let mut stable_prefix_turns = 0u64;
    let mut exact_token_turns = 0u64;
    let mut turns_with_tokens = 0u64;
    let mut total_raw_tokens = 0u64;
    let mut exact_raw_tokens = 0u64;
    let mut metered_usd_total = 0.0f64;
    let mut wasted_usd_total = 0.0f64;
    let mut metered_turns = 0u64;
    let mut subscription_turns = 0u64;
    let mut local_turns = 0u64;
    let mut parallel_tool_turns = 0u64;
    let mut rate_limit_hits = 0u64;
    let mut server_error_hits = 0u64;
    let mut timeout_hits = 0u64;
    let mut network_error_hits = 0u64;
    let mut budget_error_hits = 0u64;
    let mut contract_error_hits = 0u64;
    let mut auth_error_hits = 0u64;
    let mut fallback_model_turns = 0u64;
    let mut provider_failover_turns = 0u64;
    let mut rescue_failover_turns = 0u64;
    let mut backoff_wait_ms_total = 0u64;
    let mut jitter_ratios: Vec<f64> = Vec::new();
    let mut window_start_ms = u64::MAX;
    let mut window_end_ms = 0u64;

    // Adaptive bucket size: 1h if span <= 72h, else 24h so multi-day windows remain clean
    for ev in events {
        window_start_ms = window_start_ms.min(ev.timestamp_ms);
        window_end_ms = window_end_ms.max(ev.timestamp_ms);
    }
    let span_ms = window_end_ms.saturating_sub(window_start_ms);
    let bucket_ms: u64 = if span_ms > 72 * 3_600_000 {
        24 * 3_600_000
    } else if span_ms > 6 * 3_600_000 {
        3_600_000
    } else {
        600_000
    };

    let mut buckets: BTreeMap<u64, BucketStats> = BTreeMap::new();

    for ev in events {
        let ci_ok = !ev.safety.ci_gate_ran || ev.safety.ci_gate_passed;
        let is_completed =
            ev.execution.outcome == TurnOutcome::Completed && !ev.safety.cas_undo_invoked && ci_ok;
        match ev.execution.outcome {
            TurnOutcome::Completed => {
                if is_completed {
                    completed_turns += 1;
                } else if ev.safety.cas_undo_invoked {
                    rolled_back_turns += 1;
                } else {
                    failed_turns += 1;
                }
            }
            TurnOutcome::Failed => failed_turns += 1,
            TurnOutcome::Cancelled => cancelled_turns += 1,
            TurnOutcome::RolledBack => rolled_back_turns += 1,
            TurnOutcome::Deferred => deferred_turns += 1,
        }
        total_retries = total_retries.saturating_add(ev.dag.retries as u64);
        let summary_calls: u64 = ev.dag.tool_summaries.iter().map(|t| t.calls as u64).sum();
        let summary_fails: u64 = ev
            .dag
            .tool_summaries
            .iter()
            .map(|t| t.calls.saturating_sub(t.successes) as u64)
            .sum();
        if summary_calls > 0 {
            tool_calls = tool_calls.saturating_add(summary_calls);
            tool_failures = tool_failures.saturating_add(summary_fails);
        } else if ev.dag.tools_run > 0 {
            // Historical HEAV3NS-MICRO receipts record `dag.tools_run` even when per-tool
            // breakdowns (`tool_summaries`) were not emitted; honor observed tool volume
            // and attribute any failed shell commands cleanly.
            let run = ev.dag.tools_run as u64;
            tool_calls = tool_calls.saturating_add(run);
            tool_failures =
                tool_failures.saturating_add((ev.safety.commands_failed as u64).min(run));
        }
        if ev.dag.parallel_tool_rounds > 0 {
            parallel_tool_turns += 1;
        }
        durations.push(ev.execution.duration_ms);
        let timing = ev.resolved_timing();
        let rounds = ev.execution.llm_rounds.max(1) as u64;
        let raw_provider_ms = timing
            .provider_wait_ms
            .filter(|&ms| ms > 0)
            .unwrap_or(timing.active_ms);
        let per_round_ms = (raw_provider_ms / rounds).max(1);
        all_provider_round_latencies.push(per_round_ms);
        let turn_raw_tokens = ev
            .tokens
            .prompt_tokens
            .saturating_add(ev.tokens.completion_tokens);
        let ran_inference = is_completed || turn_raw_tokens > 0;
        let mut turn_tpot_us: Option<u64> = None;
        if ran_inference {
            inference_turns += 1;
            provider_round_latencies.push(per_round_ms);
            // Workload-invariant TPOT (microseconds per output token) over completed
            // generation turns (>= 50 completion tokens) so user-cancelled idle turns
            // and varying prompt/output sizes never masquerade as latency spikes.
            if is_completed && ev.tokens.completion_tokens >= 50 && raw_provider_ms > 0 {
                let ttft_deduct = ev.execution.ttft_ms.unwrap_or(0).min(raw_provider_ms / 2);
                let decode_ms = raw_provider_ms.saturating_sub(ttft_deduct).max(1);
                let us_per_tok = ((decode_ms as f64) * 1_000.0
                    / (ev.tokens.completion_tokens as f64))
                    .round()
                    .max(1.0) as u64;
                tpot_us_samples.push(us_per_tok);
                turn_tpot_us = Some(us_per_tok);
            }
        }
        if let Some(ttft) = ev.execution.ttft_ms {
            if ttft > 0 && ran_inference {
                ttfts.push(ttft);
            }
        }
        *model_counts
            .entry(ev.model.trim().to_ascii_lowercase())
            .or_insert(0) += 1;

        prompt_total = prompt_total.saturating_add(ev.tokens.prompt_tokens);
        let clamped_cached = ev.tokens.cached_prompt_tokens.min(ev.tokens.prompt_tokens);
        cached_total = cached_total.saturating_add(clamped_cached);
        if matches!(
            ev.tokens.prefix_status,
            PrefixStabilityKind::PinnedInitial | PrefixStabilityKind::Stable
        ) {
            stable_prefix_turns += 1;
        }
        total_raw_tokens = total_raw_tokens.saturating_add(turn_raw_tokens);
        if turn_raw_tokens > 0 {
            turns_with_tokens += 1;
            if ev.tokens.tokens_exact {
                exact_raw_tokens = exact_raw_tokens.saturating_add(turn_raw_tokens);
                exact_token_turns += 1;
            }
        } else if ev.tokens.tokens_exact {
            exact_token_turns += 1;
        }
        match ev.tokens.billing_kind {
            BillingKind::Metered => metered_turns += 1,
            BillingKind::Subscription => subscription_turns += 1,
            BillingKind::LocalNoBill => local_turns += 1,
            BillingKind::Unknown => {}
        }
        if ev.tokens.billing_kind == BillingKind::Metered {
            if let Some(usd) = ev.tokens.estimated_usd {
                if usd.is_finite() && usd > 0.0 {
                    metered_usd_total += usd;
                    if !is_completed {
                        wasted_usd_total += usd;
                    }
                }
            }
        }

        let bkey = (ev.timestamp_ms / bucket_ms) * bucket_ms;
        let pc = &ev.provider_credit;
        // Primary-Provider Failover Attribution: if another primary provider failed and THIS
        // provider rescued the turn via fallback chain, credit the rescue cleanly without
        // penalizing the rescuer for the failed primary's HTTP faults/backoff!
        let rescued_different_primary = pc.provider_failover_triggered
            && pc
                .failed_primary_provider
                .as_deref()
                .is_some_and(|fp| !fp.eq_ignore_ascii_case(provider_id));
        if rescued_different_primary {
            rescue_failover_turns += 1;
        } else {
            rate_limit_hits = rate_limit_hits.saturating_add(pc.rate_limit_hits as u64);
            server_error_hits = server_error_hits.saturating_add(pc.server_error_hits as u64);
            timeout_hits = timeout_hits.saturating_add(pc.timeout_hits as u64);
            network_error_hits = network_error_hits.saturating_add(pc.network_error_hits as u64);
            budget_error_hits = budget_error_hits.saturating_add(pc.budget_error_hits as u64);
            contract_error_hits = contract_error_hits.saturating_add(pc.contract_error_hits as u64);
            auth_error_hits = auth_error_hits.saturating_add(pc.auth_error_hits as u64);
            if pc.fallback_model_triggered {
                fallback_model_turns += 1;
            }
            if pc.provider_failover_triggered {
                provider_failover_turns += 1;
            }
            backoff_wait_ms_total = backoff_wait_ms_total.saturating_add(pc.backoff_wait_ms);
        }
        // Only measure intra-turn round jitter on multi-round inference turns with a
        // meaningful >= 500ms floor so instant cached tool-dispatch acks vs long code-gen
        // rounds do not fabricate artificial 15x–20x jitter ratios.
        if ev.execution.llm_rounds >= 2
            && pc.min_round_llm_ms >= 500
            && pc.max_round_llm_ms >= pc.min_round_llm_ms
        {
            jitter_ratios.push((pc.max_round_llm_ms as f64) / (pc.min_round_llm_ms as f64));
        }
        let b = buckets.entry(bkey).or_default();
        b.turns += 1;
        if ev.execution.outcome != TurnOutcome::Cancelled {
            b.non_cancelled_turns += 1;
        }
        if is_completed {
            b.completed += 1;
        } else if matches!(
            ev.execution.outcome,
            TurnOutcome::Failed | TurnOutcome::RolledBack
        ) || (ev.execution.outcome == TurnOutcome::Completed && !is_completed)
        {
            b.failed += 1;
        }
        if ran_inference {
            b.provider_round_ms.push(per_round_ms);
        }
        if let Some(us_per_tok) = turn_tpot_us {
            b.tpot_us.push(us_per_tok);
        }
    }

    // Attribute failover faults that forced HEAV3NS-MICRO to abandon THIS provider as primary
    let failed_primary_failover_events = failover_attributed_events.len() as u64;
    for ev in failover_attributed_events {
        let pc = &ev.provider_credit;
        provider_failover_turns += 1;
        rate_limit_hits = rate_limit_hits.saturating_add(pc.rate_limit_hits as u64);
        server_error_hits = server_error_hits.saturating_add(pc.server_error_hits as u64);
        timeout_hits = timeout_hits.saturating_add(pc.timeout_hits as u64);
        network_error_hits = network_error_hits.saturating_add(pc.network_error_hits as u64);
        budget_error_hits = budget_error_hits.saturating_add(pc.budget_error_hits as u64);
        contract_error_hits = contract_error_hits.saturating_add(pc.contract_error_hits as u64);
        auth_error_hits = auth_error_hits.saturating_add(pc.auth_error_hits as u64);
        backoff_wait_ms_total = backoff_wait_ms_total.saturating_add(pc.backoff_wait_ms);
    }

    durations.sort_unstable();
    ttfts.sort_unstable();
    tpot_us_samples.sort_unstable();
    let effective_round_latencies = if provider_round_latencies.is_empty() {
        &mut all_provider_round_latencies
    } else {
        &mut provider_round_latencies
    };
    effective_round_latencies.sort_unstable();

    let p50_ms = percentile_u64(&durations, 0.50);
    let p95_ms = percentile_u64(&durations, 0.95);
    let p99_ms = percentile_u64(&durations, 0.99);
    let provider_round_p50_ms = percentile_u64(effective_round_latencies, 0.50);
    let provider_round_p95_ms = percentile_u64(effective_round_latencies, 0.95);
    let provider_round_p99_ms = percentile_u64(effective_round_latencies, 0.99);
    let ttft_p50_ms = percentile_u64(&ttfts, 0.50);
    let ttft_p95_ms = percentile_u64(&ttfts, 0.95);
    let tpot_sample_count = tpot_us_samples.len() as u64;
    let use_tpot_consistency = tpot_us_samples.len() >= 3;
    let (tpot_p50_us, tpot_p95_us) = if !tpot_us_samples.is_empty() {
        (
            Some(percentile_u64(&tpot_us_samples, 0.50)),
            Some(percentile_u64(&tpot_us_samples, 0.95)),
        )
    } else {
        (None, None)
    };
    // Prefer workload-invariant TPOT (us/token) tail ratio when >= 3 completed generation
    // samples exist; fall back to per-round provider wait for ultra-short / non-generative traffic.
    let tail_ratio = if use_tpot_consistency {
        match (tpot_p50_us, tpot_p95_us) {
            (Some(p50), Some(p95)) if p50 > 0 => Some((p95 as f64) / (p50 as f64)),
            _ => None,
        }
    } else if provider_round_p50_ms > 0 {
        Some((provider_round_p95_ms as f64) / (provider_round_p50_ms as f64))
    } else {
        None
    };

    let mut bucket_p50s: Vec<f64> = Vec::with_capacity(buckets.len());
    let mut bucket_delivery_rates: Vec<(u64, u64, f64)> = Vec::with_capacity(buckets.len());
    let mut degraded_buckets = 0usize;
    let mut latency_spike_buckets = 0usize;
    let mut overlapped_outage_latency_buckets = 0usize;
    let min_bucket_sample_for_noise_filter = if turns >= 10 { 2u64 } else { 1u64 };

    for b in buckets.values_mut() {
        let mut is_degraded = false;
        if b.non_cancelled_turns > 0 {
            let bdelivery = (b.completed as f64) / (b.non_cancelled_turns as f64);
            bucket_delivery_rates.push((b.non_cancelled_turns, b.completed, bdelivery));
            if b.non_cancelled_turns >= min_bucket_sample_for_noise_filter {
                is_degraded = bdelivery < 0.72
                    || (b.failed > 0 && (b.failed as f64 / b.non_cancelled_turns as f64) >= 0.25);
            }
        }

        let mut is_latency_spike = false;
        if use_tpot_consistency {
            if !b.tpot_us.is_empty() {
                b.tpot_us.sort_unstable();
                let bp50 = percentile_u64(&b.tpot_us, 0.50);
                let bp95 = percentile_u64(&b.tpot_us, 0.95);
                let ref_p50 = tpot_p50_us.unwrap_or(0);
                bucket_p50s.push(bp50 as f64);
                is_latency_spike = ref_p50 > 0
                    && ((bp95 as f64) >= (ref_p50 as f64) * 3.5
                        || (bp50 as f64) >= (ref_p50 as f64) * 2.2);
            }
        } else if !b.provider_round_ms.is_empty() {
            b.provider_round_ms.sort_unstable();
            let bp50 = percentile_u64(&b.provider_round_ms, 0.50);
            let bp95 = percentile_u64(&b.provider_round_ms, 0.95);
            bucket_p50s.push(bp50 as f64);
            is_latency_spike = provider_round_p50_ms > 0
                && ((bp95 as f64) >= (provider_round_p50_ms as f64) * 3.5
                    || (bp50 as f64) >= (provider_round_p50_ms as f64) * 2.2);
        }

        if is_degraded {
            degraded_buckets += 1;
        }
        if is_latency_spike {
            latency_spike_buckets += 1;
        }
        if is_degraded && is_latency_spike {
            overlapped_outage_latency_buckets += 1;
        }
    }

    let bucket_latency_cv = if bucket_p50s.len() >= 2 {
        let mean = bucket_p50s.iter().sum::<f64>() / (bucket_p50s.len() as f64);
        if mean > 1.0 {
            let var = bucket_p50s.iter().map(|x| (x - mean).powi(2)).sum::<f64>()
                / (bucket_p50s.len() as f64);
            Some(var.sqrt() / mean)
        } else {
            Some(0.0)
        }
    } else {
        None
    };

    let substantive_delivery_rates: Vec<f64> = bucket_delivery_rates
        .iter()
        .filter(|(nc, _, _)| *nc >= min_bucket_sample_for_noise_filter)
        .map(|(_, _, rate)| *rate)
        .collect();
    let ship_rate_swing_pct = if substantive_delivery_rates.len() >= 2 {
        let min_s = substantive_delivery_rates
            .iter()
            .copied()
            .fold(f64::INFINITY, f64::min);
        let max_s = substantive_delivery_rates
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        Some(((max_s - min_s) * 100.0).max(0.0))
    } else {
        None
    };

    // Turn-weighted chronological trajectory: split buckets into earlier (first 2/3)
    // vs recent (final 1/3) and weight by non-cancelled turns so a single 1-turn noise
    // bucket cannot flip an entire multi-hour surveillance window to "deteriorating".
    let recovery_trajectory = if bucket_delivery_rates.len() < 3 {
        "insufficient_window".to_string()
    } else {
        let split = (bucket_delivery_rates.len() * 2) / 3;
        let (earlier_nc, earlier_comp) = bucket_delivery_rates[..split]
            .iter()
            .fold((0u64, 0u64), |(nc, comp), (bnc, bcomp, _)| {
                (nc + *bnc, comp + *bcomp)
            });
        let (recent_nc, recent_comp) = bucket_delivery_rates[split..]
            .iter()
            .fold((0u64, 0u64), |(nc, comp), (bnc, bcomp, _)| {
                (nc + *bnc, comp + *bcomp)
            });
        if earlier_nc < 3 || recent_nc < 3 {
            "stable".to_string()
        } else {
            let earlier = (earlier_comp as f64) / (earlier_nc as f64);
            let recent = (recent_comp as f64) / (recent_nc as f64);
            // Do not flag Prime delivery (>= 88% recent non-cancelled delivery with 0 degraded buckets)
            // as "deteriorating" merely because an earlier small window happened to be 100.0%.
            if recent - earlier >= 0.08 {
                "recovering".to_string()
            } else if (earlier - recent >= 0.10 && recent < 0.88) || (earlier - recent >= 0.16) {
                "deteriorating".to_string()
            } else {
                "stable".to_string()
            }
        }
    };

    let max_model_turns = model_counts.values().copied().max().unwrap_or(0);
    let max_model_concentration_pct = (max_model_turns as f64 / turns as f64) * 100.0;
    // Exact KV-cache hit ratio: prompt_tokens ALREADY includes cached_prompt_tokens
    // across OpenAI, Anthropic, and Gemini wire dialects (clamped per-event above).
    let kv_cache_hit_rate = if prompt_total > 0 {
        (cached_total as f64) / (prompt_total as f64)
    } else {
        0.0
    };
    let failure_waste_tax_pct = if metered_usd_total > 0.0001 {
        Some((wasted_usd_total / metered_usd_total) * 100.0)
    } else {
        None
    };
    let non_cancelled_turns = turns.saturating_sub(cancelled_turns);
    let provider_delivery_rate = if non_cancelled_turns > 0 {
        (completed_turns as f64) / (non_cancelled_turns as f64)
    } else {
        0.0
    };
    let exact_token_metering_rate = if total_raw_tokens > 0 {
        (exact_raw_tokens as f64) / (total_raw_tokens as f64)
    } else if turns_with_tokens > 0 {
        (exact_token_turns as f64) / (turns_with_tokens as f64)
    } else {
        (exact_token_turns as f64) / (turns as f64)
    };

    ProviderTelemetryEvidence {
        provider_id: provider_id.to_string(),
        turns,
        completed_turns,
        failed_turns,
        cancelled_turns,
        rolled_back_turns,
        deferred_turns,
        verified_ship_rate: (completed_turns as f64) / (turns as f64),
        provider_delivery_rate,
        total_retries,
        retry_rate: (total_retries as f64) / (turns as f64),
        tool_calls,
        tool_failures,
        p50_ms,
        p95_ms,
        p99_ms,
        provider_round_p50_ms,
        provider_round_p95_ms,
        provider_round_p99_ms,
        tpot_p50_us,
        tpot_p95_us,
        tpot_sample_count,
        inference_turns,
        ttft_p50_ms,
        ttft_p95_ms,
        tail_ratio,
        bucket_latency_cv,
        ship_rate_swing_pct,
        distinct_time_buckets: buckets.len(),
        degraded_buckets,
        latency_spike_buckets,
        overlapped_outage_latency_buckets,
        recovery_trajectory,
        active_models_count: model_counts.len(),
        max_model_concentration_pct,
        kv_cache_hit_rate,
        kv_prefix_stability_rate: (stable_prefix_turns as f64) / (turns as f64),
        exact_token_metering_rate,
        failure_waste_tax_pct,
        metered_usd_total,
        metered_turns,
        subscription_turns,
        local_turns,
        parallel_tool_turns,
        rate_limit_hits,
        server_error_hits,
        timeout_hits,
        network_error_hits,
        budget_error_hits,
        contract_error_hits,
        auth_error_hits,
        fallback_model_turns,
        provider_failover_turns,
        failed_primary_failover_events,
        rescue_failover_turns,
        backoff_wait_ms_total,
        avg_intra_turn_jitter: if jitter_ratios.is_empty() {
            None
        } else {
            Some(jitter_ratios.iter().sum::<f64>() / (jitter_ratios.len() as f64))
        },
        window_start_ms: Some(window_start_ms),
        window_end_ms: Some(window_end_ms),
    }
}

fn severity_weight(sev: &str) -> f64 {
    match sev.trim().to_ascii_lowercase().as_str() {
        "critical" => 26.0,
        "high" => 16.0,
        "medium" => 9.0,
        "low" => 4.0,
        _ => 6.0,
    }
}

pub fn evaluate_provider_credit(
    provider: &RankingProviderDescriptor,
    telemetry: ProviderTelemetryEvidence,
    external_evidence: &[ExternalEvidenceRecord],
    current_cw: CreditWatchDirection,
    now_ms: u64,
) -> AlgorithmicProviderAssessment {
    let active_ext: Vec<&ExternalEvidenceRecord> =
        external_evidence.iter().filter(|e| e.active).collect();

    let ext_for = |pillar: PillarId| -> Vec<&ExternalEvidenceRecord> {
        active_ext
            .iter()
            .copied()
            .filter(|e| e.pillar == pillar)
            .collect()
    };

    // 1. Evidence Sufficiency Gate
    let sufficiency = if telemetry.turns < 5 {
        EvidenceSufficiency::Insufficient
    } else if telemetry.turns < 20 {
        EvidenceSufficiency::Preliminary
    } else if telemetry.turns < 50 || telemetry.distinct_time_buckets < 2 {
        EvidenceSufficiency::Moderate
    } else {
        EvidenceSufficiency::High
    };

    let mut structural_caps_applied: Vec<String> = Vec::new();
    let mut strengths: Vec<String> = Vec::new();
    let mut weaknesses: Vec<String> = Vec::new();
    let mut key_risks: Vec<String> = Vec::new();
    let mut upgrade_triggers: Vec<String> = Vec::new();
    let mut downgrade_triggers: Vec<String> = Vec::new();
    let mut assumptions: Vec<String> = Vec::new();
    let mut limitations: Vec<String> = Vec::new();

    if sufficiency == EvidenceSufficiency::Insufficient {
        limitations.push(format!(
            "Observed sample contains only {} turns (< 5 minimum evidence threshold); CW-METH-2026.1 mandates NR rather than speculative grading.",
            telemetry.turns
        ));
        limitations.push(
            "Absence of recorded failures on unverified or near-zero volume never constitutes affirmative credit evidence."
                .to_string(),
        );
        assumptions.push(format!(
            "Catalog profile ({}, wire dialect {}) verified via MEOW/ACC Factory registry awaiting live execution receipts.",
            provider.billing_hint,
            provider.wire_protocol.as_str()
        ));

        let unassessed_pillars: Vec<PillarAssessment> = PillarId::ALL
            .iter()
            .map(|p| {
                let p_ext = ext_for(*p);
                let mut obs = Vec::new();
                let mut ev_items = Vec::new();
                for e in &p_ext {
                    obs.push(format!("[{}] {}", e.severity.to_uppercase(), e.headline));
                    ev_items.push(EvidenceItem {
                        origin: EvidenceOrigin::ExternalEvidence,
                        pillar: *p,
                        label: e.category.clone(),
                        value: e.severity.to_uppercase(),
                        detail: e.headline.clone(),
                        observed_at_ms: Some(e.observed_at_ms),
                    });
                }
                if obs.is_empty() {
                    obs.push("No sufficient live telemetry receipts within the active surveillance window.".to_string());
                }
                PillarAssessment {
                    pillar: *p,
                    numeral: p.numeral().to_string(),
                    title: p.title().to_string(),
                    band: if p_ext.is_empty() {
                        PillarBand::Unassessed
                    } else {
                        PillarBand::Constrained
                    },
                    signal_score: None,
                    primary_origin: if p_ext.is_empty() {
                        EvidenceOrigin::AlgorithmicConclusion
                    } else {
                        EvidenceOrigin::ExternalEvidence
                    },
                    contextual_role: archetype_pillar_role(provider.tier, *p),
                    summary: if p_ext.is_empty() {
                        format!("{} remains unassessed pending verifiable HEAV3NS-MICRO turn receipts.", p.title())
                    } else {
                        format!("{} has {} logged external evidence item(s) awaiting telemetry corroboration.", p.title(), p_ext.len())
                    },
                    key_observations: obs,
                    limitations: vec!["Requires >= 5 observed turns to exit NR evidence gate.".to_string()],
                    evidence: ev_items,
                }
            })
            .collect();

        let penalty = BehavioralPenaltyAssessment {
            severity: "unassessed".to_string(),
            frequency_count: 0,
            duration_buckets: 0,
            materiality: "none".to_string(),
            recovery_status: "unobserved".to_string(),
            classification: "insufficient_evidence".to_string(),
            raw_notch_penalty: 0,
            deduplicated_notch_penalty: 0,
            correlation_dedup_note: "Behavioral volatility assessment deferred until minimum 5-turn observation window is established.".to_string(),
            latency_tail_ratio: telemetry.tail_ratio,
            bucket_latency_cv: telemetry.bucket_latency_cv,
            ship_rate_swing_pct: telemetry.ship_rate_swing_pct,
            drivers: Vec::new(),
        };

        let mut nr_triggers = Vec::new();
        if telemetry.failed_primary_failover_events >= 2 {
            nr_triggers.push(SurveillanceTrigger {
                trigger_id: format!("trig:{}:failover_cascade", provider.id),
                provider_id: provider.id.clone(),
                provider_display_name: provider.display_name.clone(),
                current_rating: CreditRating::NR,
                suggested_creditwatch: CreditWatchDirection::Negative,
                severity: if telemetry.failed_primary_failover_events >= 4 {
                    "high"
                } else {
                    "medium"
                }
                .to_string(),
                category: "Primary Provider Failover Cascade".to_string(),
                pillar: PillarId::InfrastructureResilience,
                origin: EvidenceOrigin::ObservedTelemetry,
                headline: format!(
                    "{} forced {} primary-provider failover(s) to fallback providers ({} 5xx / {} 429)",
                    provider.display_name,
                    telemetry.failed_primary_failover_events,
                    telemetry.server_error_hits,
                    telemetry.rate_limit_hits
                ),
                detail: "HEAV3NS-MICRO abandoned this primary provider mid-turn and rescued execution on a secondary fallback provider.".to_string(),
                metric_badge: format!("{} FAILOVERS", telemetry.failed_primary_failover_events),
                already_on_creditwatch: current_cw != CreditWatchDirection::None,
                detected_at_ms: now_ms,
            });
        }

        return AlgorithmicProviderAssessment {
            provider: provider.clone(),
            telemetry,
            sufficiency,
            indicated_rating: CreditRating::NR,
            indicated_outlook: RatingOutlook::NotMeaningful,
            pillars: unassessed_pillars,
            behavioral_penalty: penalty,
            structural_caps_applied: vec![
                "NR Evidence Sufficiency Gate (< 5 observed turns)".to_string(),
            ],
            principal_strengths: vec![format!(
                "Registered in MEOW/ACC Provider Factory ({} catalog models; {} wire dialect).",
                provider.models.len(),
                provider.wire_protocol.as_str()
            )],
            principal_weaknesses: vec![
                "No statistically defensible live execution history in active surveillance window."
                    .to_string(),
            ],
            key_credit_risks: vec![
                "Unverified operational continuity and latency behavior under production coding workloads.".to_string(),
            ],
            upgrade_triggers: vec![
                "Accumulate >= 5 verified HEAV3NS-MICRO turns across multiple observation windows to initiate formal rating assignment.".to_string(),
            ],
            downgrade_triggers: vec![
                "Not applicable while rated NR; verified outage or commercial breach reports will be archived on the external evidence docket.".to_string(),
            ],
            analytical_assumptions: assumptions,
            evidence_limitations: limitations,
            headline_rationale: format!(
                "{} is classified NR (Not Rated) under CW-METH-2026.1 due to insufficient observed execution receipts.",
                provider.display_name
            ),
            triggers: nr_triggers,
        };
    }

    // -----------------------------------------------------------------------
    // Pillar I: Operational Reliability (User Cancellations Separated from Provider Faults)
    // -----------------------------------------------------------------------
    let p1_ext = ext_for(PillarId::OperationalReliability);
    let non_cancelled_turns = telemetry.turns.saturating_sub(telemetry.cancelled_turns);
    let hard_fail_rate = if non_cancelled_turns > 0 {
        ((telemetry.failed_turns + telemetry.rolled_back_turns) as f64)
            / (non_cancelled_turns as f64)
    } else {
        0.0
    };
    let degraded_bucket_ratio =
        (telemetry.degraded_buckets as f64) / (telemetry.distinct_time_buckets.max(1) as f64);
    let p1_ext_drag: f64 = p1_ext.iter().map(|e| severity_weight(&e.severity)).sum();
    let upstream_fault_rate = ((telemetry.server_error_hits
        + telemetry.timeout_hits
        + telemetry.provider_failover_turns) as f64)
        / (telemetry.turns as f64);
    let fallback_rate = ((telemetry.fallback_model_turns + telemetry.provider_failover_turns)
        as f64)
        / (telemetry.turns as f64);
    // Anchor on user-cancel-adjusted provider delivery rate; apply bounded, non-triple-counted
    // marginal penalties for hard crashes/CI-fails/rollbacks, retries, upstream faults, and
    // sustained degraded chronological buckets.
    let mut p1_score = telemetry.provider_delivery_rate * 100.0
        - (hard_fail_rate * 20.0).min(18.0)
        - (telemetry.retry_rate * 15.0).min(15.0)
        - (upstream_fault_rate * 32.0).min(24.0)
        - (fallback_rate * 16.0).min(12.0)
        - (degraded_bucket_ratio * 12.0).min(12.0)
        - p1_ext_drag;
    if telemetry.recovery_trajectory == "recovering" {
        p1_score += 4.0;
    } else if telemetry.recovery_trajectory == "deteriorating" {
        p1_score -= 4.0;
    }
    let p1_score = p1_score.clamp(0.0, 100.0);
    let p1_band = band_from_score(p1_score);

    let mut p1_evidence = vec![
        EvidenceItem {
            origin: EvidenceOrigin::ObservedTelemetry,
            pillar: PillarId::OperationalReliability,
            label: "Provider Delivery & Verified Ship Rate".to_string(),
            value: format!(
                "{:.1}% delivery · {:.1}% ship",
                telemetry.provider_delivery_rate * 100.0,
                telemetry.verified_ship_rate * 100.0
            ),
            detail: format!(
                "{} verified shipped / {} non-cancelled turns ({} total; {} failed, {} rolled back, {} user-cancelled excluded from provider fault denominator).",
                telemetry.completed_turns,
                non_cancelled_turns,
                telemetry.turns,
                telemetry.failed_turns,
                telemetry.rolled_back_turns,
                telemetry.cancelled_turns
            ),
            observed_at_ms: telemetry.window_end_ms,
        },
        EvidenceItem {
            origin: EvidenceOrigin::DerivedIndicator,
            pillar: PillarId::OperationalReliability,
            label: "Retry & Incident Density".to_string(),
            value: format!("{:.2} retries/turn", telemetry.retry_rate),
            detail: format!(
                "{} degraded chronological bucket(s) out of {}; trajectory: {}.",
                telemetry.degraded_buckets,
                telemetry.distinct_time_buckets,
                telemetry.recovery_trajectory
            ),
            observed_at_ms: telemetry.window_end_ms,
        },
    ];
    if telemetry.server_error_hits > 0
        || telemetry.timeout_hits > 0
        || telemetry.provider_failover_turns > 0
        || telemetry.fallback_model_turns > 0
    {
        p1_evidence.push(EvidenceItem {
            origin: EvidenceOrigin::ObservedTelemetry,
            pillar: PillarId::OperationalReliability,
            label: "HEAV3NS-MICRO Transport Faults & Failovers".to_string(),
            value: format!(
                "{} 5xx · {} timeouts · {} failovers",
                telemetry.server_error_hits,
                telemetry.timeout_hits,
                telemetry.provider_failover_turns + telemetry.fallback_model_turns
            ),
            detail: format!(
                "Directly observed upstream faults ({} provider failovers, {} model fallbacks, {}ms backoff wait).",
                telemetry.provider_failover_turns,
                telemetry.fallback_model_turns,
                telemetry.backoff_wait_ms_total
            ),
            observed_at_ms: telemetry.window_end_ms,
        });
    }
    for e in &p1_ext {
        p1_evidence.push(EvidenceItem {
            origin: EvidenceOrigin::ExternalEvidence,
            pillar: PillarId::OperationalReliability,
            label: e.category.clone(),
            value: e.severity.to_uppercase(),
            detail: e.headline.clone(),
            observed_at_ms: Some(e.observed_at_ms),
        });
    }

    let pillar_1 = PillarAssessment {
        pillar: PillarId::OperationalReliability,
        numeral: "I".to_string(),
        title: "Operational Reliability".to_string(),
        band: p1_band,
        signal_score: Some(round1(p1_score)),
        primary_origin: EvidenceOrigin::ObservedTelemetry,
        contextual_role: archetype_pillar_role(provider.tier, PillarId::OperationalReliability),
        summary: format!(
            "Sustained {:.1}% provider delivery ({:.1}% raw verified ship across {} turns; {} user-cancelled excluded) with {:.1}% hard failure/rollback incidence and {} trajectory.",
            telemetry.provider_delivery_rate * 100.0,
            telemetry.verified_ship_rate * 100.0,
            telemetry.turns,
            telemetry.cancelled_turns,
            hard_fail_rate * 100.0,
            telemetry.recovery_trajectory.replace('_', " ")
        ),
        key_observations: vec![
            format!(
                "Provider delivery observed at {:.1}% ({} shipped of {} non-cancelled turns; raw ship rate {:.1}% across {} total turns).",
                telemetry.provider_delivery_rate * 100.0,
                telemetry.completed_turns,
                non_cancelled_turns,
                telemetry.verified_ship_rate * 100.0,
                telemetry.turns
            ),
            format!(
                "Retry amplification averaged {:.2} retries/turn across {} chronological bucket(s).",
                telemetry.retry_rate, telemetry.distinct_time_buckets
            ),
        ],
        limitations: if telemetry.distinct_time_buckets < 3 {
            vec!["Limited longitudinal bucket count reduces multi-cycle outage recovery visibility.".to_string()]
        } else {
            Vec::new()
        },
        evidence: p1_evidence,
    };

    // -----------------------------------------------------------------------
    // Pillar II: Execution Consistency (Harness-Isolated Per-Round Provider Latency)
    // -----------------------------------------------------------------------
    let p2_ext = ext_for(PillarId::ExecutionConsistency);
    let tail_ratio = telemetry.tail_ratio.unwrap_or(1.5);
    let cv = telemetry.bucket_latency_cv.unwrap_or(0.18);
    let p2_ext_drag: f64 = p2_ext.iter().map(|e| severity_weight(&e.severity)).sum();

    // Predictability dominates raw speed: narrow workload-normalized TPOT tail ratio
    // & low cross-bucket CV score highest, stripping prompt/output size variance, local
    // tool builds, human approvals, user cancellations, and 0-token pre-inference aborts.
    let tail_penalty = ((tail_ratio - 1.8).max(0.0) * 11.0).min(46.0);
    let cv_penalty = ((cv - 0.22).max(0.0) * 46.0).min(34.0);
    let extreme_p95_penalty =
        if let (Some(p95_us), true) = (telemetry.tpot_p95_us, telemetry.tpot_sample_count >= 3) {
            // Decode speed floor: < 5 tok/s (> 200ms/tok) = -14; < 10 tok/s = -8; < 15 tok/s = -3
            if p95_us > 200_000 {
                14.0
            } else if p95_us > 100_000 {
                8.0
            } else if p95_us > 66_667 {
                3.0
            } else {
                0.0
            }
        } else if telemetry.provider_round_p95_ms > 30_000 {
            14.0
        } else if telemetry.provider_round_p95_ms > 18_000 {
            8.0
        } else if telemetry.provider_round_p95_ms > 10_000 {
            3.0
        } else {
            0.0
        };
    // Multi-round agentic coding legitimately pairs short tool-dispatch acks (~0.6s) with
    // multi-hundred-token file writes (~10s = ~17x); only penalize extreme > 25x stall anomalies.
    let jitter_penalty = telemetry
        .avg_intra_turn_jitter
        .map(|j| ((j - 25.0).max(0.0) * 0.5).min(6.0))
        .unwrap_or(0.0);
    let backoff_avg_ms = (telemetry.backoff_wait_ms_total as f64) / (telemetry.turns as f64);
    let backoff_penalty = if backoff_avg_ms > 2_000.0 {
        10.0
    } else if backoff_avg_ms > 500.0 {
        5.0
    } else {
        0.0
    };
    let p2_score = (96.0
        - tail_penalty
        - cv_penalty
        - extreme_p95_penalty
        - jitter_penalty
        - backoff_penalty
        - p2_ext_drag)
        .clamp(0.0, 100.0);
    let p2_band = band_from_score(p2_score);

    let latency_ev_value = if let (Some(p50_us), Some(p95_us), true) = (
        telemetry.tpot_p50_us,
        telemetry.tpot_p95_us,
        telemetry.tpot_sample_count >= 3,
    ) {
        let p50_tps = 1_000_000.0 / (p50_us.max(1) as f64);
        let p95_tps = 1_000_000.0 / (p95_us.max(1) as f64);
        format!(
            "p50 {:.1} tok/s ({:.1}ms/tok) · p95 {:.1} tok/s ({:.1}ms/tok)",
            p50_tps,
            (p50_us as f64) / 1_000.0,
            p95_tps,
            (p95_us as f64) / 1_000.0
        )
    } else {
        format!(
            "p50 {}ms · p95 {}ms · p99 {}ms",
            telemetry.provider_round_p50_ms,
            telemetry.provider_round_p95_ms,
            telemetry.provider_round_p99_ms
        )
    };
    let mut p2_evidence = vec![
        EvidenceItem {
            origin: EvidenceOrigin::ObservedTelemetry,
            pillar: PillarId::ExecutionConsistency,
            label: if telemetry.tpot_sample_count >= 3 {
                "Decode Throughput & TPOT Consistency (Workload-Normalized)".to_string()
            } else {
                "Provider Per-Round Latency (Isolated)".to_string()
            },
            value: latency_ev_value,
            detail: format!(
                "Workload-invariant decode consistency across {} completed generation turns (per-round wait p50 {}ms / p95 {}ms; E2E turn wall-clock p50 {}ms / p95 {}ms; TTFT p50 {}ms / p95 {}ms).",
                telemetry.tpot_sample_count,
                telemetry.provider_round_p50_ms,
                telemetry.provider_round_p95_ms,
                telemetry.p50_ms,
                telemetry.p95_ms,
                telemetry.ttft_p50_ms,
                telemetry.ttft_p95_ms
            ),
            observed_at_ms: telemetry.window_end_ms,
        },
        EvidenceItem {
            origin: EvidenceOrigin::DerivedIndicator,
            pillar: PillarId::ExecutionConsistency,
            label: "Per-Round Tail Expansion & Bucket Variance".to_string(),
            value: format!(
                "{:.2}x p95/p50 · CV {:.2}",
                tail_ratio,
                telemetry.bucket_latency_cv.unwrap_or(0.0)
            ),
            detail: format!(
                "{} latency-spike bucket(s) observed across {} chronological window(s).",
                telemetry.latency_spike_buckets, telemetry.distinct_time_buckets
            ),
            observed_at_ms: telemetry.window_end_ms,
        },
    ];
    for e in &p2_ext {
        p2_evidence.push(EvidenceItem {
            origin: EvidenceOrigin::ExternalEvidence,
            pillar: PillarId::ExecutionConsistency,
            label: e.category.clone(),
            value: e.severity.to_uppercase(),
            detail: e.headline.clone(),
            observed_at_ms: Some(e.observed_at_ms),
        });
    }

    let pillar_2 = PillarAssessment {
        pillar: PillarId::ExecutionConsistency,
        numeral: "II".to_string(),
        title: "Execution Consistency".to_string(),
        band: p2_band,
        signal_score: Some(round1(p2_score)),
        primary_origin: EvidenceOrigin::DerivedIndicator,
        contextual_role: archetype_pillar_role(provider.tier, PillarId::ExecutionConsistency),
        summary: format!(
            "Per-round provider tail-to-median ratio of {:.2}x (round p50 {}ms, p95 {}ms; E2E turn p50 {}ms) with cross-bucket CV of {:.2}.",
            tail_ratio,
            telemetry.provider_round_p50_ms,
            telemetry.provider_round_p95_ms,
            telemetry.p50_ms,
            telemetry.bucket_latency_cv.unwrap_or(0.0)
        ),
        key_observations: vec![
            format!(
                "Isolated per-round provider wait: p50={}ms, p95={}ms, p99={}ms (tail ratio {:.2}x across {} inference turns; E2E turn p50={}ms).",
                telemetry.provider_round_p50_ms,
                telemetry.provider_round_p95_ms,
                telemetry.provider_round_p99_ms,
                tail_ratio,
                telemetry.inference_turns,
                telemetry.p50_ms
            ),
            if tail_ratio <= 2.2 {
                "Tight per-round tail dispersion indicates disciplined queueing and predictable provider inference."
                    .to_string()
            } else {
                "Elevated per-round tail dispersion exposes downstream engineering workflows to unpredictable stalls."
                    .to_string()
            },
        ],
        limitations: if telemetry.ttft_p50_ms == 0 {
            vec!["Streaming TTFT telemetry not uniformly reported on all receipts; duration spread carries primary weight.".to_string()]
        } else {
            Vec::new()
        },
        evidence: p2_evidence,
    };

    // -----------------------------------------------------------------------
    // Pillar III: Infrastructure Resilience
    // -----------------------------------------------------------------------
    let p3_ext = ext_for(PillarId::InfrastructureResilience);
    let p3_ext_drag: f64 = p3_ext.iter().map(|e| severity_weight(&e.severity)).sum();
    // Mild concentration observation only when the provider exposes multiple catalog models
    // yet all high-volume traffic stays pinned to one model; never harshly punish user choice.
    let conc_penalty = if telemetry.active_models_count <= 1
        && provider.models.len() >= 2
        && telemetry.turns >= 25
    {
        4.0
    } else {
        0.0
    };
    let prefix_component = telemetry.kv_prefix_stability_rate * 26.0;
    let cache_component = (telemetry.kv_cache_hit_rate * 16.0).min(14.0);
    let multi_bucket_bonus = if telemetry.distinct_time_buckets >= 4 {
        8.0
    } else if telemetry.distinct_time_buckets >= 2 {
        4.0
    } else {
        0.0
    };
    let rescue_bonus = if telemetry.rescue_failover_turns > 0 {
        ((telemetry.rescue_failover_turns as f64) * 1.5).min(4.0)
    } else {
        0.0
    };
    let rate_limit_rate = (telemetry.rate_limit_hits as f64) / (telemetry.turns as f64);
    let network_err_rate = (telemetry.network_error_hits as f64) / (telemetry.turns as f64);
    let infra_fault_rate = ((telemetry.server_error_hits
        + telemetry.timeout_hits
        + telemetry.failed_primary_failover_events) as f64)
        / (telemetry.turns as f64);
    let throttle_penalty =
        (rate_limit_rate * 34.0 + network_err_rate * 26.0 + infra_fault_rate * 28.0).min(36.0);
    let p3_score = (56.0 + prefix_component + cache_component + multi_bucket_bonus + rescue_bonus
        - conc_penalty
        - throttle_penalty
        - degraded_bucket_ratio * 18.0
        - p3_ext_drag)
        .clamp(0.0, 100.0);
    let p3_band = band_from_score(p3_score);

    let mut p3_evidence = vec![
        EvidenceItem {
            origin: EvidenceOrigin::ObservedTelemetry,
            pillar: PillarId::InfrastructureResilience,
            label: "KV Prefix Stability & Cache Reuse".to_string(),
            value: format!(
                "{:.1}% stable · {:.1}% cache hit",
                telemetry.kv_prefix_stability_rate * 100.0,
                telemetry.kv_cache_hit_rate * 100.0
            ),
            detail: "Measures infrastructure prefix retention and warm-cache execution stability."
                .to_string(),
            observed_at_ms: telemetry.window_end_ms,
        },
        EvidenceItem {
            origin: EvidenceOrigin::DerivedIndicator,
            pillar: PillarId::InfrastructureResilience,
            label: "Model Concentration Exposure".to_string(),
            value: format!(
                "{} active models ({:.0}% top share)",
                telemetry.active_models_count, telemetry.max_model_concentration_pct
            ),
            detail: format!(
                "{} catalog models registered; {} parallel-tool workload turns observed.",
                provider.models.len(),
                telemetry.parallel_tool_turns
            ),
            observed_at_ms: telemetry.window_end_ms,
        },
    ];
    if telemetry.rate_limit_hits > 0 || telemetry.network_error_hits > 0 {
        p3_evidence.push(EvidenceItem {
            origin: EvidenceOrigin::ObservedTelemetry,
            pillar: PillarId::InfrastructureResilience,
            label: "HTTP 429 Capacity Throttling & Network Resilience".to_string(),
            value: format!(
                "{} HTTP 429 · {} transport faults",
                telemetry.rate_limit_hits, telemetry.network_error_hits
            ),
            detail: format!(
                "Observed {:.1}% rate-limit incidence across {} turns ({}ms total backoff wait).",
                rate_limit_rate * 100.0,
                telemetry.turns,
                telemetry.backoff_wait_ms_total
            ),
            observed_at_ms: telemetry.window_end_ms,
        });
    }
    for e in &p3_ext {
        p3_evidence.push(EvidenceItem {
            origin: EvidenceOrigin::ExternalEvidence,
            pillar: PillarId::InfrastructureResilience,
            label: e.category.clone(),
            value: e.severity.to_uppercase(),
            detail: e.headline.clone(),
            observed_at_ms: Some(e.observed_at_ms),
        });
    }

    let pillar_3 = PillarAssessment {
        pillar: PillarId::InfrastructureResilience,
        numeral: "III".to_string(),
        title: "Infrastructure Resilience".to_string(),
        band: p3_band,
        signal_score: Some(round1(p3_score)),
        primary_origin: EvidenceOrigin::DerivedIndicator,
        contextual_role: archetype_pillar_role(provider.tier, PillarId::InfrastructureResilience),
        summary: format!(
            "KV prefix stability at {:.1}% across {} active model(s) with {:.0}% top-model concentration.",
            telemetry.kv_prefix_stability_rate * 100.0,
            telemetry.active_models_count,
            telemetry.max_model_concentration_pct
        ),
        key_observations: vec![
            format!(
                "Active model breadth: {} observed out of {} catalog listings ({:.0}% concentration in lead model).",
                telemetry.active_models_count,
                provider.models.len(),
                telemetry.max_model_concentration_pct
            ),
            format!(
                "KV-cache prefix stability observed at {:.1}% ({:.1}% blended cache hit rate).",
                telemetry.kv_prefix_stability_rate * 100.0,
                telemetry.kv_cache_hit_rate * 100.0
            ),
        ],
        limitations: vec![
            "Underlying cloud region / GPU cluster topology is inferred from delivery behavior rather than private vendor telemetry.".to_string(),
        ],
        evidence: p3_evidence,
    };

    // -----------------------------------------------------------------------
    // Pillar IV: Commercial Integrity
    // -----------------------------------------------------------------------
    let p4_ext = ext_for(PillarId::CommercialIntegrity);
    let p4_ext_drag: f64 = p4_ext.iter().map(|e| severity_weight(&e.severity)).sum();
    let has_material_pricing_discrepancy = p4_ext.iter().any(|e| {
        matches!(
            e.severity.to_ascii_lowercase().as_str(),
            "high" | "critical"
        )
    });
    let waste_tax = telemetry.failure_waste_tax_pct.unwrap_or(0.0);

    let budget_err_rate = (telemetry.budget_error_hits as f64) / (telemetry.turns as f64);
    let is_unmetered_cloud = !provider.is_local && telemetry.metered_turns == 0;
    let p4_score = if provider.is_local {
        // Local runtimes carry no third-party vendor billing counterparty risk
        (86.0 + telemetry.exact_token_metering_rate * 8.0 - p4_ext_drag).clamp(0.0, 100.0)
    } else if is_unmetered_cloud {
        // Subscription / unmetered seats cannot prove per-token invoice transparency;
        // cap below Prime (>= 88) until metered billing receipts are observed.
        (54.0 + telemetry.exact_token_metering_rate * 26.0
            - (budget_err_rate * 30.0).min(18.0)
            - p4_ext_drag)
            .clamp(0.0, 82.0)
    } else {
        (56.0 + telemetry.exact_token_metering_rate * 34.0
            - (waste_tax * 0.75).min(30.0)
            - (budget_err_rate * 30.0).min(18.0)
            - p4_ext_drag)
            .clamp(0.0, 100.0)
    };
    let p4_band = band_from_score(p4_score);

    let mut p4_evidence = vec![
        EvidenceItem {
            origin: EvidenceOrigin::ObservedTelemetry,
            pillar: PillarId::CommercialIntegrity,
            label: "Exact Token Metering Rate".to_string(),
            value: format!("{:.1}%", telemetry.exact_token_metering_rate * 100.0),
            detail: format!(
                "Billing classification: {} ({} metered, {} subscription, {} local turns).",
                provider.billing_hint,
                telemetry.metered_turns,
                telemetry.subscription_turns,
                telemetry.local_turns
            ),
            observed_at_ms: telemetry.window_end_ms,
        },
        EvidenceItem {
            origin: EvidenceOrigin::DerivedIndicator,
            pillar: PillarId::CommercialIntegrity,
            label: "Failure Waste Tax".to_string(),
            value: match telemetry.failure_waste_tax_pct {
                Some(w) => format!("{w:.1}% of spend"),
                None => {
                    if provider.is_local {
                        "$0 Local Sovereign".to_string()
                    } else {
                        "Unmetered / Subscription".to_string()
                    }
                }
            },
            detail: format!(
                "Total metered spend observed: ${:.4}.",
                telemetry.metered_usd_total
            ),
            observed_at_ms: telemetry.window_end_ms,
        },
    ];
    for e in &p4_ext {
        p4_evidence.push(EvidenceItem {
            origin: EvidenceOrigin::ExternalEvidence,
            pillar: PillarId::CommercialIntegrity,
            label: e.category.clone(),
            value: e.severity.to_uppercase(),
            detail: e.headline.clone(),
            observed_at_ms: Some(e.observed_at_ms),
        });
    }

    let pillar_4 = PillarAssessment {
        pillar: PillarId::CommercialIntegrity,
        numeral: "IV".to_string(),
        title: "Commercial Integrity".to_string(),
        band: p4_band,
        signal_score: Some(round1(p4_score)),
        primary_origin: if p4_ext.is_empty() {
            EvidenceOrigin::ObservedTelemetry
        } else {
            EvidenceOrigin::ExternalEvidence
        },
        contextual_role: archetype_pillar_role(provider.tier, PillarId::CommercialIntegrity),
        summary: if provider.is_local {
            "Local sovereign runtime ($0/tok) eliminates vendor billing counterparty risk; metering discipline evaluated for internal FinOps transparency.".to_string()
        } else {
            format!(
                "Exact token metering observed on {:.1}% of turns with {} external commercial evidence item(s).",
                telemetry.exact_token_metering_rate * 100.0,
                p4_ext.len()
            )
        },
        key_observations: vec![
            format!(
                "Exact token metering fidelity: {:.1}% across observed receipts.",
                telemetry.exact_token_metering_rate * 100.0
            ),
            if let Some(w) = telemetry.failure_waste_tax_pct {
                format!("Failure waste tax consumed {w:.1}% of observed metered spend.")
            } else {
                format!(
                    "Commercial structure classified as {}.",
                    provider.billing_hint
                )
            },
        ],
        limitations: {
            let mut p4_lims = Vec::new();
            if is_unmetered_cloud {
                p4_lims.push(
                    "Observed turns ran on unmetered/subscription billing; Commercial Integrity is capped below Prime until metered unit-cost transparency is observed."
                        .to_string(),
                );
            }
            if !provider.is_local && p4_ext.is_empty() {
                p4_lims.push("Private enterprise SLA credit enforcement is not directly observable via zero-PII telemetry unless logged as external evidence.".to_string());
            }
            p4_lims
        },
        evidence: p4_evidence,
    };

    // -----------------------------------------------------------------------
    // Pillar V: Platform Governance (Strictly Harness-Observed — Zero Aspirational Credit)
    // -----------------------------------------------------------------------
    let p5_ext = ext_for(PillarId::PlatformGovernance);
    let p5_ext_drag: f64 = p5_ext.iter().map(|e| severity_weight(&e.severity)).sum();
    let has_critical_governance_breach = p5_ext.iter().any(|e| {
        matches!(
            e.severity.to_ascii_lowercase().as_str(),
            "high" | "critical"
        )
    });
    let tool_fail_rate = if telemetry.tool_calls > 0 {
        (telemetry.tool_failures as f64) / (telemetry.tool_calls as f64)
    } else {
        0.0
    };
    let contract_err_rate = (telemetry.contract_error_hits as f64) / (telemetry.turns as f64);
    let auth_err_rate = (telemetry.auth_error_hits as f64) / (telemetry.turns as f64);
    // Earn Governance standing strictly from observed wire fidelity, delivery conformance,
    // and tool-call schema reliability (>= 5 observed tool calls); never award free points
    // for marketing documentation URLs.
    let tool_conformance_credit = if telemetry.tool_calls >= 5 {
        let sample_weight = ((telemetry.tool_calls as f64) / 20.0).clamp(0.0, 1.0);
        (1.0 - tool_fail_rate) * 12.0 * sample_weight
    } else {
        0.0
    };
    let p5_score = (56.0
        + telemetry.exact_token_metering_rate * 12.0
        + telemetry.provider_delivery_rate * 12.0
        + tool_conformance_credit
        - (tool_fail_rate * 28.0).min(20.0)
        - (contract_err_rate * 48.0).min(28.0)
        - (auth_err_rate * 42.0).min(26.0)
        - p5_ext_drag)
        .clamp(0.0, 100.0);
    let p5_band = band_from_score(p5_score);

    let mut p5_evidence = vec![EvidenceItem {
        origin: EvidenceOrigin::ObservedTelemetry,
        pillar: PillarId::PlatformGovernance,
        label: "Wire Protocol & Schema Conformance".to_string(),
        value: format!(
            "{} · {:.1}% exact usage",
            provider.wire_protocol.as_str(),
            telemetry.exact_token_metering_rate * 100.0
        ),
        detail: if telemetry.tool_calls >= 5 {
            format!(
                "Tool-call schema success rate: {:.1}% across {} observed calls; {} contract faults, {} auth faults.",
                (1.0 - tool_fail_rate) * 100.0,
                telemetry.tool_calls,
                telemetry.contract_error_hits,
                telemetry.auth_error_hits
            )
        } else {
            format!(
                "Only {} tool calls observed (< 5 threshold for tool-schema conformance credit); {} contract faults, {} auth faults.",
                telemetry.tool_calls,
                telemetry.contract_error_hits,
                telemetry.auth_error_hits
            )
        },
        observed_at_ms: telemetry.window_end_ms,
    }];
    if telemetry.contract_error_hits > 0 {
        p5_evidence.push(EvidenceItem {
            origin: EvidenceOrigin::ObservedTelemetry,
            pillar: PillarId::PlatformGovernance,
            label: "Observed API Contract / Schema Faults".to_string(),
            value: format!(
                "{} errors ({:.1}%)",
                telemetry.contract_error_hits,
                contract_err_rate * 100.0
            ),
            detail: "HTTP 400/422 invalid-input, model_not_found, or context contract faults captured by HEAV3NS-MICRO."
                .to_string(),
            observed_at_ms: telemetry.window_end_ms,
        });
    }
    if telemetry.auth_error_hits > 0 {
        p5_evidence.push(EvidenceItem {
            origin: EvidenceOrigin::ObservedTelemetry,
            pillar: PillarId::PlatformGovernance,
            label: "Observed Auth / Credential Rejections".to_string(),
            value: format!(
                "{} errors ({:.1}%)",
                telemetry.auth_error_hits,
                auth_err_rate * 100.0
            ),
            detail:
                "HTTP 401/403 authentication or session token rejections captured by HEAV3NS-MICRO."
                    .to_string(),
            observed_at_ms: telemetry.window_end_ms,
        });
    }
    for e in &p5_ext {
        p5_evidence.push(EvidenceItem {
            origin: EvidenceOrigin::ExternalEvidence,
            pillar: PillarId::PlatformGovernance,
            label: e.category.clone(),
            value: e.severity.to_uppercase(),
            detail: e.headline.clone(),
            observed_at_ms: Some(e.observed_at_ms),
        });
    }

    let pillar_5 = PillarAssessment {
        pillar: PillarId::PlatformGovernance,
        numeral: "V".to_string(),
        title: "Platform Governance".to_string(),
        band: p5_band,
        signal_score: Some(round1(p5_score)),
        primary_origin: if p5_ext.is_empty() {
            EvidenceOrigin::ObservedTelemetry
        } else {
            EvidenceOrigin::ExternalEvidence
        },
        contextual_role: archetype_pillar_role(provider.tier, PillarId::PlatformGovernance),
        summary: format!(
            "Operates on `{}` dialect with {} active governance/API evidence notice(s) on file.",
            provider.wire_protocol.as_str(),
            p5_ext.len()
        ),
        key_observations: vec![
            format!("Wire dialect `{}` with {} cataloged model identifiers.", provider.wire_protocol.as_str(), provider.models.len()),
            if p5_ext.is_empty() {
                "No undocumented breaking API changes logged on the external governance docket.".to_string()
            } else {
                format!("{} external governance incident(s) actively weighing on platform predictability.", p5_ext.len())
            },
        ],
        limitations: vec![
            "Governance scoring relies on observed wire conformance plus explicit analyst-logged API/communication notices.".to_string(),
        ],
        evidence: p5_evidence,
    };

    // -----------------------------------------------------------------------
    // Pillar VI: Behavioral Risk & Non-Linear Volatility Penalty (with Anti-Double-Counting)
    // -----------------------------------------------------------------------
    let p6_ext = ext_for(PillarId::BehavioralRisk);
    let mut raw_penalty: u8 = 0;
    let mut drivers: Vec<String> = Vec::new();

    if tail_ratio >= 6.0 {
        raw_penalty = raw_penalty.saturating_add(2);
        drivers.push(format!(
            "Severe per-round latency tail whipsaw: p95/p50 ratio at {:.2}x ({}ms median vs {}ms p95).",
            tail_ratio, telemetry.provider_round_p50_ms, telemetry.provider_round_p95_ms
        ));
    } else if tail_ratio >= 3.6 {
        raw_penalty = raw_penalty.saturating_add(1);
        drivers.push(format!(
            "Elevated per-round tail latency expansion: p95/p50 ratio at {tail_ratio:.2}x."
        ));
    }

    if let Some(cv_val) = telemetry.bucket_latency_cv {
        if cv_val >= 0.70 && telemetry.distinct_time_buckets >= 3 {
            raw_penalty = raw_penalty.saturating_add(2);
            drivers.push(format!(
                "Persistent cross-period latency instability (CV {:.2} across {} buckets).",
                cv_val, telemetry.distinct_time_buckets
            ));
        } else if cv_val >= 0.42 && telemetry.distinct_time_buckets >= 2 {
            raw_penalty = raw_penalty.saturating_add(1);
            drivers.push(format!(
                "Material cross-period latency variance (CV {cv_val:.2})."
            ));
        }
    }

    if rate_limit_rate >= 0.15 {
        raw_penalty = raw_penalty.saturating_add(1);
        drivers.push(format!(
            "Recurring HTTP 429 capacity throttling ({} hits, {:.1}% of turns, {}ms backoff wait).",
            telemetry.rate_limit_hits,
            rate_limit_rate * 100.0,
            telemetry.backoff_wait_ms_total
        ));
    }

    if let Some(swing) = telemetry.ship_rate_swing_pct {
        if swing >= 35.0 && telemetry.distinct_time_buckets >= 3 {
            raw_penalty = raw_penalty.saturating_add(1);
            drivers.push(format!(
                "Abrupt ship-rate regime swing of {swing:.1} percentage points across chronological buckets."
            ));
        }
    }

    for e in &p6_ext {
        if matches!(
            e.severity.to_ascii_lowercase().as_str(),
            "high" | "critical"
        ) {
            raw_penalty = raw_penalty.saturating_add(1);
            drivers.push(format!("External behavioral notice: {}", e.headline));
        }
    }

    // Correlation Anti-Double-Counting Guard:
    // If latency spikes occurred inside the SAME chronological buckets as reliability failures,
    // Pillar I already penalized the outage; avoid double-counting correlated tail noise.
    let mut deduplicated_penalty = raw_penalty;
    let correlation_dedup_note = if telemetry.overlapped_outage_latency_buckets > 0
        && telemetry.latency_spike_buckets > 0
        && raw_penalty > 0
    {
        let overlap_ratio = (telemetry.overlapped_outage_latency_buckets as f64)
            / (telemetry.latency_spike_buckets as f64);
        if overlap_ratio >= 0.60 {
            deduplicated_penalty = deduplicated_penalty.saturating_sub(1);
            format!(
                "Anti-double-counting applied (-1 raw notch): {} of {} latency-spike buckets overlapped directly with Pillar I failure bursts.",
                telemetry.overlapped_outage_latency_buckets, telemetry.latency_spike_buckets
            )
        } else {
            format!(
                "Partial overlap ({}/{} buckets) audited; standalone latency volatility remains independently material.",
                telemetry.overlapped_outage_latency_buckets, telemetry.latency_spike_buckets
            )
        }
    } else if raw_penalty == 0 {
        "No behavioral volatility penalty triggered; latency and completion patterns remain within predictable operating corridors.".to_string()
    } else {
        "Latency and behavioral swings occurred independently of hard reliability outages; full structural penalty retained.".to_string()
    };

    // Structural vs Isolated distinction: single-bucket isolated incident with recovery is dampened
    let anomaly_buckets = telemetry
        .latency_spike_buckets
        .max(telemetry.degraded_buckets);
    let classification = if deduplicated_penalty == 0 {
        "predictable_baseline"
    } else if anomaly_buckets <= 1 && telemetry.recovery_trajectory == "recovering" {
        deduplicated_penalty = deduplicated_penalty.saturating_sub(1);
        "isolated_recovered_incident"
    } else if anomaly_buckets >= 2 || tail_ratio >= 5.0 {
        "persistent_structural_volatility"
    } else {
        "elevated_behavioral_variance"
    };
    deduplicated_penalty = deduplicated_penalty.min(3);

    let behavioral_severity = match deduplicated_penalty {
        0 => "low",
        1 => "moderate",
        2 => "high",
        _ => "severe",
    };
    let materiality = if telemetry.turns >= 50 && deduplicated_penalty >= 2 {
        "high"
    } else if deduplicated_penalty >= 1 {
        "material"
    } else {
        "contained"
    };

    let p6_score = (92.0
        - (deduplicated_penalty as f64) * 20.0
        - ((tail_ratio - 2.0).max(0.0) * 5.0).min(18.0))
    .clamp(0.0, 100.0);
    let p6_band = band_from_score(p6_score);

    let behavioral_penalty = BehavioralPenaltyAssessment {
        severity: behavioral_severity.to_string(),
        frequency_count: telemetry.latency_spike_buckets + p6_ext.len(),
        duration_buckets: anomaly_buckets,
        materiality: materiality.to_string(),
        recovery_status: telemetry.recovery_trajectory.clone(),
        classification: classification.to_string(),
        raw_notch_penalty: raw_penalty,
        deduplicated_notch_penalty: deduplicated_penalty,
        correlation_dedup_note: correlation_dedup_note.clone(),
        latency_tail_ratio: telemetry.tail_ratio,
        bucket_latency_cv: telemetry.bucket_latency_cv,
        ship_rate_swing_pct: telemetry.ship_rate_swing_pct,
        drivers: drivers.clone(),
    };

    let mut p6_evidence = vec![EvidenceItem {
        origin: EvidenceOrigin::DerivedIndicator,
        pillar: PillarId::BehavioralRisk,
        label: "Behavioral Volatility Penalty".to_string(),
        value: format!("-{deduplicated_penalty} notch(es)"),
        detail: correlation_dedup_note,
        observed_at_ms: telemetry.window_end_ms,
    }];
    for e in &p6_ext {
        p6_evidence.push(EvidenceItem {
            origin: EvidenceOrigin::ExternalEvidence,
            pillar: PillarId::BehavioralRisk,
            label: e.category.clone(),
            value: e.severity.to_uppercase(),
            detail: e.headline.clone(),
            observed_at_ms: Some(e.observed_at_ms),
        });
    }

    let pillar_6 = PillarAssessment {
        pillar: PillarId::BehavioralRisk,
        numeral: "VI".to_string(),
        title: "Behavioral Risk".to_string(),
        band: p6_band,
        signal_score: Some(round1(p6_score)),
        primary_origin: EvidenceOrigin::DerivedIndicator,
        contextual_role: archetype_pillar_role(provider.tier, PillarId::BehavioralRisk),
        summary: format!(
            "Behavioral profile classified as `{}` with -{} deduplicated notch adjustment.",
            classification.replace('_', " "),
            deduplicated_penalty
        ),
        key_observations: if drivers.is_empty() {
            vec![
                "No material behavioral divergence or repeated latency whipsaws observed."
                    .to_string(),
            ]
        } else {
            drivers.clone()
        },
        limitations: Vec::new(),
        evidence: p6_evidence,
    };

    // -----------------------------------------------------------------------
    // Non-Linear Credit Synthesis (Archetype Anchor + Structural Floors + Volatility Notches)
    // -----------------------------------------------------------------------
    let core_anchor = match provider.tier {
        RankingProviderTier::Flagship => {
            // Flagship labs: Reliability & Governance & Consistency lead
            p1_score * 0.34 + p2_score * 0.22 + p3_score * 0.16 + p4_score * 0.12 + p5_score * 0.16
        }
        RankingProviderTier::FastRouter => {
            // Routers/Hubs: Consistency, Commercial Metering & Failover Resilience lead
            p1_score * 0.28 + p2_score * 0.26 + p3_score * 0.18 + p4_score * 0.18 + p5_score * 0.10
        }
        RankingProviderTier::SubscriptionHub => {
            // Subscription Engines: Reliability, Consistency & Behavioral stability lead
            p1_score * 0.32 + p2_score * 0.28 + p3_score * 0.16 + p4_score * 0.10 + p5_score * 0.14
        }
        RankingProviderTier::LocalCustom => {
            // Local Sovereign: Zero billing counterparty risk; Execution & Reliability dominate
            p1_score * 0.42 + p2_score * 0.30 + p3_score * 0.20 + p5_score * 0.08
        }
    };

    let mut rating = if core_anchor >= 90.0
        && p1_score >= 92.0
        && p2_score >= 85.0
        && p3_score >= 76.0
        && p4_score >= 82.0
        && p5_score >= 78.0
    {
        CreditRating::AAA
    } else if core_anchor >= 83.0 && p1_score >= 85.0 && p2_score >= 76.0 {
        CreditRating::AA
    } else if core_anchor >= 75.0 && p1_score >= 78.0 {
        CreditRating::A
    } else if core_anchor >= 67.0 && p1_score >= 68.0 {
        CreditRating::BBB
    } else if core_anchor >= 58.0 {
        CreditRating::BB
    } else if core_anchor >= 48.0 {
        CreditRating::B
    } else if core_anchor >= 38.0 {
        CreditRating::CCC
    } else if core_anchor >= 28.0 {
        CreditRating::CC
    } else if core_anchor >= 18.0 {
        CreditRating::C
    } else {
        CreditRating::D
    };

    // Apply Behavioral Volatility Notch Deduction (non-linear step-down)
    if deduplicated_penalty > 0 {
        rating = rating.downgrade_notches(deduplicated_penalty);
        structural_caps_applied.push(format!(
            "Behavioral Volatility Penalty: -{} notch(es) ({})",
            deduplicated_penalty,
            classification.replace('_', " ")
        ));
    }

    // Apply Weakest-Link Structural Floors
    if p1_score < 36.0 {
        let cap = if telemetry.recovery_trajectory == "recovering" {
            CreditRating::C
        } else {
            CreditRating::D
        };
        if rating.credit_rank() > cap.credit_rank() {
            rating = cap;
            structural_caps_applied.push(format!(
                "Weakest-Link Floor: Impaired Operational Reliability ({:.1}) caps rating at {}",
                p1_score,
                cap.as_str()
            ));
        }
    } else if p1_score < 50.0 {
        if rating.credit_rank() > CreditRating::CCC.credit_rank() {
            rating = CreditRating::CCC;
            structural_caps_applied.push(format!(
                "Weakest-Link Floor: Weak Operational Reliability ({p1_score:.1}) caps rating at CCC"
            ));
        }
    } else if p1_score < 65.0 && rating.credit_rank() > CreditRating::BB.credit_rank() {
        rating = CreditRating::BB;
        structural_caps_applied.push(format!(
            "Weakest-Link Floor: Constrained Operational Reliability ({p1_score:.1}) caps rating at BB"
        ));
    }

    if has_material_pricing_discrepancy && rating.credit_rank() > CreditRating::BB.credit_rank() {
        rating = CreditRating::BB;
        structural_caps_applied.push(
            "Commercial Integrity Ceiling: Material pricing/billing discrepancy on docket caps rating at BB."
                .to_string(),
        );
    }

    if has_critical_governance_breach && rating.credit_rank() > CreditRating::BBB.credit_rank() {
        rating = CreditRating::BBB;
        structural_caps_applied.push(
            "Platform Governance Ceiling: Unannounced breaking API/governance event caps rating at BBB."
                .to_string(),
        );
    }

    // Apply Evidence Sufficiency Ceiling
    match sufficiency {
        EvidenceSufficiency::Preliminary => {
            if rating.credit_rank() > CreditRating::BBB.credit_rank() {
                rating = CreditRating::BBB;
                structural_caps_applied.push(format!(
                    "Evidence Sufficiency Cap: {} observed turns (< 20) caps rating at BBB",
                    telemetry.turns
                ));
            }
        }
        EvidenceSufficiency::Moderate => {
            if rating.credit_rank() > CreditRating::A.credit_rank() {
                rating = CreditRating::A;
                structural_caps_applied.push(format!(
                    "Evidence Sufficiency Cap: Moderate observation depth ({} turns, {} buckets) caps rating at A",
                    telemetry.turns, telemetry.distinct_time_buckets
                ));
            }
        }
        EvidenceSufficiency::High | EvidenceSufficiency::Insufficient => {}
    }

    // Forward-Looking Rating Outlook (independent of CreditWatch)
    let indicated_outlook = if matches!(rating, CreditRating::D | CreditRating::NR) {
        RatingOutlook::NotMeaningful
    } else if telemetry.recovery_trajectory == "deteriorating"
        || deduplicated_penalty >= 2
        || has_material_pricing_discrepancy
        || has_critical_governance_breach
    {
        RatingOutlook::Negative
    } else if (telemetry.recovery_trajectory == "recovering"
        || (p1_score >= 86.0 && p2_score >= 80.0 && sufficiency != EvidenceSufficiency::High))
        && rating != CreditRating::AAA
    {
        RatingOutlook::Positive
    } else {
        RatingOutlook::Stable
    };

    // Assemble analyst strengths, weaknesses, risks, triggers, assumptions, limitations
    if p1_score >= 85.0 {
        strengths.push(format!(
            "High operational reliability ({:.1}% verified ship rate across {} turns).",
            telemetry.verified_ship_rate * 100.0,
            telemetry.turns
        ));
    }
    if p2_score >= 80.0 {
        strengths.push(format!(
            "Predictable execution corridor (p50 {}ms, tail ratio {:.2}x) with contained latency variance.",
            telemetry.p50_ms, tail_ratio
        ));
    }
    if telemetry.kv_prefix_stability_rate >= 0.80 {
        strengths.push(format!(
            "Disciplined KV-cache prefix retention ({:.1}% stable turns, {:.1}% cache reuse).",
            telemetry.kv_prefix_stability_rate * 100.0,
            telemetry.kv_cache_hit_rate * 100.0
        ));
    }
    if provider.is_local {
        strengths.push(
            "Zero vendor billing counterparty exposure ($0/tok sovereign local execution)."
                .to_string(),
        );
    } else if telemetry.exact_token_metering_rate >= 0.90 && !has_material_pricing_discrepancy {
        strengths.push(format!(
            "Transparent commercial metering ({:.1}% exact provider token reporting).",
            telemetry.exact_token_metering_rate * 100.0
        ));
    }
    if strengths.is_empty() {
        strengths.push(format!(
            "Active production execution across {} model(s) on `{}` wire dialect.",
            telemetry.active_models_count,
            provider.wire_protocol.as_str()
        ));
    }

    if p1_score < 78.0 {
        weaknesses.push(format!(
            "Elevated delivery friction ({:.1}% verified ship rate; {:.1}% failure/rollback rate).",
            telemetry.verified_ship_rate * 100.0,
            hard_fail_rate * 100.0
        ));
    }
    if deduplicated_penalty > 0 {
        weaknesses.push(format!(
            "Behavioral volatility penalty of -{deduplicated_penalty} notch(es) due to tail dispersion ({tail_ratio:.2}x p95/p50) or cross-bucket swings."
        ));
    }
    if telemetry.max_model_concentration_pct >= 85.0 && telemetry.turns >= 15 {
        weaknesses.push(format!(
            "High infrastructure concentration: {:.0}% of observed volume relies on a single model endpoint.",
            telemetry.max_model_concentration_pct
        ));
    }
    if let Some(w) = telemetry.failure_waste_tax_pct {
        if w >= 12.0 {
            weaknesses.push(format!(
                "Material failure waste tax ({w:.1}% of metered spend consumed by non-completed turns)."
            ));
        }
    }
    if !active_ext.is_empty() {
        weaknesses.push(format!(
            "{} active external evidence notice(s) on the CreditWatch surveillance docket.",
            active_ext.len()
        ));
    }
    if weaknesses.is_empty() {
        weaknesses.push(
            "Residual exposure to upstream capacity surges and unannounced model checkpoint revisions."
                .to_string(),
        );
    }

    key_risks.push(format!(
        "Latency regime shift: tail expansion exceeding {:.1}x p95/p50 would trigger behavioral notch erosion.",
        (tail_ratio + 1.2).max(3.6)
    ));
    key_risks.push(
        "Unannounced API contract changes, silent quantization shifts, or billing divergence."
            .to_string(),
    );
    if telemetry.degraded_buckets > 0 {
        key_risks.push(format!(
            "Recurrence of degraded delivery windows ({} degraded bucket(s) already recorded).",
            telemetry.degraded_buckets
        ));
    }

    upgrade_triggers.push(match sufficiency {
        EvidenceSufficiency::Preliminary | EvidenceSufficiency::Moderate => {
            "Sustained multi-bucket observation depth (>= 50 verified turns across >= 2 periods) while maintaining >= 90% verified ship rate and p95/p50 <= 2.4x.".to_string()
        }
        _ => "Sustained >= 92% verified completion, zero active governance/commercial notices, and p95/p50 tail ratio contained below 2.2x across successive review cycles.".to_string(),
    });
    downgrade_triggers.push(
        "Verified ship rate falling below 75% across multiple buckets, sustained p95/p50 tail ratio > 4.0x, or confirmed material commercial/governance breach.".to_string(),
    );

    assumptions.push(
        "Zero-PII HEAV3NS-MICRO structural receipts are representative of production coding inference workloads on this provider.".to_string(),
    );
    assumptions.push(format!(
        "Archetype weighting profile `{}` accurately reflects primary credit risk transmission channels.",
        provider.tier.display_label()
    ));

    if sufficiency != EvidenceSufficiency::High {
        limitations.push(format!(
            "Observation sufficiency is `{}` ({} turns across {} bucket(s)); higher ratings are structurally capped until longitudinal depth expands.",
            sufficiency.label(),
            telemetry.turns,
            telemetry.distinct_time_buckets
        ));
    }
    limitations.push(
        "Internal vendor balance-sheet liquidity and private enterprise SLA rebates are outside zero-PII telemetry scope unless submitted as External Evidence."
            .to_string(),
    );

    // -----------------------------------------------------------------------
    // Automated Surveillance Trigger Detection (Independent of Rating Mutation)
    // -----------------------------------------------------------------------
    let mut triggers: Vec<SurveillanceTrigger> = Vec::new();
    let already_on_cw = current_cw != CreditWatchDirection::None;

    if telemetry.recovery_trajectory == "deteriorating" || telemetry.degraded_buckets >= 2 {
        triggers.push(SurveillanceTrigger {
            trigger_id: format!("trig:{}:reliability", provider.id),
            provider_id: provider.id.clone(),
            provider_display_name: provider.display_name.clone(),
            current_rating: rating,
            suggested_creditwatch: CreditWatchDirection::Negative,
            severity: if p1_score < 60.0 { "critical" } else { "high" }.to_string(),
            category: "Persistent Service Deterioration".to_string(),
            pillar: PillarId::OperationalReliability,
            origin: EvidenceOrigin::DerivedIndicator,
            headline: format!(
                "{} showing sustained reliability erosion ({} degraded buckets, {:.1}% ship rate)",
                provider.display_name,
                telemetry.degraded_buckets,
                telemetry.verified_ship_rate * 100.0
            ),
            detail: format!(
                "Chronological bucket trajectory is `{}` with {:.1}% hard failures/rollbacks.",
                telemetry.recovery_trajectory,
                hard_fail_rate * 100.0
            ),
            metric_badge: format!("{:.1}% SHIP", telemetry.verified_ship_rate * 100.0),
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    if deduplicated_penalty >= 2 || tail_ratio >= 4.5 {
        triggers.push(SurveillanceTrigger {
            trigger_id: format!("trig:{}:volatility", provider.id),
            provider_id: provider.id.clone(),
            provider_display_name: provider.display_name.clone(),
            current_rating: rating,
            suggested_creditwatch: CreditWatchDirection::Negative,
            severity: if deduplicated_penalty >= 2 { "high" } else { "medium" }.to_string(),
            category: "Sustained Performance Volatility".to_string(),
            pillar: PillarId::BehavioralRisk,
            origin: EvidenceOrigin::DerivedIndicator,
            headline: format!(
                "{} exhibiting acute latency tail swings ({:.2}x p95/p50; -{} notch behavioral drag)",
                provider.display_name, tail_ratio, deduplicated_penalty
            ),
            detail: format!(
                "Per-round median {}ms vs p95 {}ms (CV {:.2}); predictability risk materially exceeds peer corridor.",
                telemetry.provider_round_p50_ms,
                telemetry.provider_round_p95_ms,
                telemetry.bucket_latency_cv.unwrap_or(0.0)
            ),
            metric_badge: format!("{tail_ratio:.2}x TAIL"),
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    if has_material_pricing_discrepancy || waste_tax >= 20.0 {
        triggers.push(SurveillanceTrigger {
            trigger_id: format!("trig:{}:commercial", provider.id),
            provider_id: provider.id.clone(),
            provider_display_name: provider.display_name.clone(),
            current_rating: rating,
            suggested_creditwatch: CreditWatchDirection::Negative,
            severity: "high".to_string(),
            category: "Material Pricing or Waste Tax Discrepancy".to_string(),
            pillar: PillarId::CommercialIntegrity,
            origin: if has_material_pricing_discrepancy {
                EvidenceOrigin::ExternalEvidence
            } else {
                EvidenceOrigin::DerivedIndicator
            },
            headline: format!(
                "{} flagged for commercial integrity review ({:.1}% waste tax / {} commercial docket notices)",
                provider.display_name,
                waste_tax,
                p4_ext.len()
            ),
            detail: "Observed failure waste tax or documented pricing discrepancy threatens commercial credit standing.".to_string(),
            metric_badge: if has_material_pricing_discrepancy {
                "PRICING NOTICE".to_string()
            } else {
                format!("{waste_tax:.1}% WASTE")
            },
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    if telemetry.rate_limit_hits >= 3 && rate_limit_rate >= 0.12 {
        triggers.push(SurveillanceTrigger {
            trigger_id: format!("trig:{}:rate_limit", provider.id),
            provider_id: provider.id.clone(),
            provider_display_name: provider.display_name.clone(),
            current_rating: rating,
            suggested_creditwatch: CreditWatchDirection::Negative,
            severity: if rate_limit_rate >= 0.25 { "high" } else { "medium" }.to_string(),
            category: "Capacity Throttling Pressure (HTTP 429)".to_string(),
            pillar: PillarId::InfrastructureResilience,
            origin: EvidenceOrigin::ObservedTelemetry,
            headline: format!(
                "{} triggered {} HTTP 429 rate limits ({:.1}% of turns; {}ms backoff wait)",
                provider.display_name,
                telemetry.rate_limit_hits,
                rate_limit_rate * 100.0,
                telemetry.backoff_wait_ms_total
            ),
            detail: "Directly observed HEAV3NS-MICRO transport telemetry indicates sustained capacity throttling under workload."
                .to_string(),
            metric_badge: format!("{}x 429", telemetry.rate_limit_hits),
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    if telemetry.contract_error_hits >= 3 && contract_err_rate >= 0.10 {
        triggers.push(SurveillanceTrigger {
            trigger_id: format!("trig:{}:contract_errors", provider.id),
            provider_id: provider.id.clone(),
            provider_display_name: provider.display_name.clone(),
            current_rating: rating,
            suggested_creditwatch: CreditWatchDirection::Developing,
            severity: "high".to_string(),
            category: "API Contract / Schema Drift Detected".to_string(),
            pillar: PillarId::PlatformGovernance,
            origin: EvidenceOrigin::ObservedTelemetry,
            headline: format!(
                "{} recorded {} API contract/schema errors ({:.1}% of observed turns)",
                provider.display_name,
                telemetry.contract_error_hits,
                contract_err_rate * 100.0
            ),
            detail: "Elevated HTTP 400/422 or model_not_found responses observed by HEAV3NS-MICRO indicate potential undocumented API changes."
                .to_string(),
            metric_badge: format!("{} CONTRACT", telemetry.contract_error_hits),
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    if telemetry.auth_error_hits >= 3 && auth_err_rate >= 0.10 {
        triggers.push(SurveillanceTrigger {
            trigger_id: format!("trig:{}:auth_errors", provider.id),
            provider_id: provider.id.clone(),
            provider_display_name: provider.display_name.clone(),
            current_rating: rating,
            suggested_creditwatch: CreditWatchDirection::Negative,
            severity: if auth_err_rate >= 0.25 { "high" } else { "medium" }.to_string(),
            category: "Auth / Session Rejection Drift (HTTP 401/403)".to_string(),
            pillar: PillarId::PlatformGovernance,
            origin: EvidenceOrigin::ObservedTelemetry,
            headline: format!(
                "{} recorded {} HTTP 401/403 auth/session rejections ({:.1}% of observed turns)",
                provider.display_name,
                telemetry.auth_error_hits,
                auth_err_rate * 100.0
            ),
            detail: "Recurring authentication or token-refresh rejections observed by HEAV3NS-MICRO indicate credential or session governance instability."
                .to_string(),
            metric_badge: format!("{} AUTH ERR", telemetry.auth_error_hits),
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    if telemetry.failed_primary_failover_events >= 2 || telemetry.provider_failover_turns >= 3 {
        let failover_count = telemetry
            .failed_primary_failover_events
            .max(telemetry.provider_failover_turns);
        triggers.push(SurveillanceTrigger {
            trigger_id: format!("trig:{}:failover_cascade", provider.id),
            provider_id: provider.id.clone(),
            provider_display_name: provider.display_name.clone(),
            current_rating: rating,
            suggested_creditwatch: CreditWatchDirection::Negative,
            severity: if failover_count >= 4 { "critical" } else { "high" }.to_string(),
            category: "Primary Provider Failover Cascade".to_string(),
            pillar: PillarId::InfrastructureResilience,
            origin: EvidenceOrigin::ObservedTelemetry,
            headline: format!(
                "{} forced {failover_count} provider failover event(s) ({} 5xx / {} 429 / {}ms backoff)",
                provider.display_name,
                telemetry.server_error_hits,
                telemetry.rate_limit_hits,
                telemetry.backoff_wait_ms_total
            ),
            detail: "HEAV3NS-MICRO abandoned this primary provider mid-turn and fell back to an alternate inference provider to preserve delivery.".to_string(),
            metric_badge: format!("{failover_count} FAILOVERS"),
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    let transport_outage_hits = telemetry
        .server_error_hits
        .saturating_add(telemetry.timeout_hits);
    let transport_outage_rate = (transport_outage_hits as f64) / (telemetry.turns.max(1) as f64);
    if transport_outage_hits >= 3 && transport_outage_rate >= 0.10 {
        triggers.push(SurveillanceTrigger {
            trigger_id: format!("trig:{}:transport_outage", provider.id),
            provider_id: provider.id.clone(),
            provider_display_name: provider.display_name.clone(),
            current_rating: rating,
            suggested_creditwatch: CreditWatchDirection::Negative,
            severity: if transport_outage_rate >= 0.25 {
                "critical"
            } else {
                "high"
            }
            .to_string(),
            category: "Upstream 5xx / Timeout Transport Outage".to_string(),
            pillar: PillarId::OperationalReliability,
            origin: EvidenceOrigin::ObservedTelemetry,
            headline: format!(
                "{} recorded {transport_outage_hits} upstream 5xx/timeout fault(s) ({} 5xx, {} timeout; {:.1}% of turns)",
                provider.display_name,
                telemetry.server_error_hits,
                telemetry.timeout_hits,
                transport_outage_rate * 100.0
            ),
            detail: "Directly observed HEAV3NS-MICRO HTTP transport errors indicate acute upstream inference server instability.".to_string(),
            metric_badge: format!("{transport_outage_hits}x 5XX/TO"),
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    if has_critical_governance_breach {
        triggers.push(SurveillanceTrigger {
            trigger_id: format!("trig:{}:governance", provider.id),
            provider_id: provider.id.clone(),
            provider_display_name: provider.display_name.clone(),
            current_rating: rating,
            suggested_creditwatch: CreditWatchDirection::Developing,
            severity: "high".to_string(),
            category: "Significant API or Governance Event".to_string(),
            pillar: PillarId::PlatformGovernance,
            origin: EvidenceOrigin::ExternalEvidence,
            headline: format!(
                "{} has {} material platform governance notice(s) under active surveillance",
                provider.display_name,
                p5_ext.len()
            ),
            detail: p5_ext
                .first()
                .map(|e| e.headline.clone())
                .unwrap_or_else(|| {
                    "API breaking change or governance communication event.".to_string()
                }),
            metric_badge: "GOV EVENT".to_string(),
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    if telemetry.recovery_trajectory == "recovering"
        && p1_score >= 82.0
        && deduplicated_penalty == 0
        && rating != CreditRating::AAA
    {
        triggers.push(SurveillanceTrigger {
            trigger_id: format!("trig:{}:recovery", provider.id),
            provider_id: provider.id.clone(),
            provider_display_name: provider.display_name.clone(),
            current_rating: rating,
            suggested_creditwatch: CreditWatchDirection::Positive,
            severity: "info".to_string(),
            category: "Sustained Operational Recovery".to_string(),
            pillar: PillarId::OperationalReliability,
            origin: EvidenceOrigin::DerivedIndicator,
            headline: format!(
                "{} demonstrating multi-bucket reliability recovery ({:.1}% verified completion)",
                provider.display_name,
                telemetry.verified_ship_rate * 100.0
            ),
            detail: "Improving completion trajectory with contained behavioral variance supports potential positive review.".to_string(),
            metric_badge: "POSITIVE DRIFT".to_string(),
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    let tail_metric_label = if telemetry.tpot_sample_count >= 3 {
        "TPOT"
    } else {
        "per-round"
    };
    let headline_rationale = format!(
        "Algorithmic CW-METH-2026.1 assessment indicates {} ({}) with {} outlook across {} observed turns ({:.1}% provider delivery / {:.1}% raw ship, {:.2}x {} p95/p50 tail ratio, -{} behavioral notch adjustment).",
        rating.as_str(),
        rating.classification(),
        indicated_outlook.label(),
        telemetry.turns,
        telemetry.provider_delivery_rate * 100.0,
        telemetry.verified_ship_rate * 100.0,
        tail_ratio,
        tail_metric_label,
        deduplicated_penalty
    );

    AlgorithmicProviderAssessment {
        provider: provider.clone(),
        telemetry,
        sufficiency,
        indicated_rating: rating,
        indicated_outlook,
        pillars: vec![pillar_1, pillar_2, pillar_3, pillar_4, pillar_5, pillar_6],
        behavioral_penalty,
        structural_caps_applied,
        principal_strengths: strengths,
        principal_weaknesses: weaknesses,
        key_credit_risks: key_risks,
        upgrade_triggers,
        downgrade_triggers,
        analytical_assumptions: assumptions,
        evidence_limitations: limitations,
        headline_rationale,
        triggers,
    }
}

fn archetype_pillar_role(tier: RankingProviderTier, pillar: PillarId) -> String {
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

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

pub fn collect_unique_triggers(
    assessments: &[AlgorithmicProviderAssessment],
) -> Vec<SurveillanceTrigger> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for a in assessments {
        for t in &a.triggers {
            if seen.insert(t.trigger_id.clone()) {
                out.push(t.clone());
            }
        }
    }
    out.sort_by(|a, b| {
        severity_rank(&b.severity)
            .cmp(&severity_rank(&a.severity))
            .then(a.provider_display_name.cmp(&b.provider_display_name))
    });
    out
}

fn severity_rank(sev: &str) -> u8 {
    match sev {
        "critical" => 4,
        "high" => 3,
        "medium" => 2,
        "info" => 1,
        _ => 0,
    }
}
