// [LAYER: CORE]
//! Formal `CW-METH-2026.1` methodology specification and analytical separation note.

use crate::domain::{
    AnalyticalSeparationNote, CreditRating, MethodologyPillarSpec, MethodologySpec, PillarId,
    RatingScaleDefinition, CREDITWATCH_AGENCY_NAME, CREDITWATCH_METHODOLOGY_VERSION,
    CREDITWATCH_MOTTO,
};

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
