// [LAYER: CORE]
//! Six-pillar evaluation engine (Pillars I–VI) and correlation-deduplicated behavioral penalty.

use crate::core::creditwatch::methodology::types::{
    archetype_pillar_role, band_from_score, round1, severity_weight, ProviderTelemetryEvidence,
};
use crate::domain::{
    BehavioralPenaltyAssessment, EvidenceItem, EvidenceOrigin, ExternalEvidenceRecord,
    PillarAssessment, PillarId, RankingProviderDescriptor,
};

pub(super) struct EvaluatedPillars {
    pub(super) p1_score: f64,
    pub(super) p2_score: f64,
    pub(super) p3_score: f64,
    pub(super) p4_score: f64,
    pub(super) p5_score: f64,
    pub(super) pillars: Vec<PillarAssessment>,
    pub(super) behavioral_penalty: BehavioralPenaltyAssessment,
    pub(super) hard_fail_rate: f64,
    pub(super) tail_ratio: f64,
    pub(super) rate_limit_rate: f64,
    pub(super) contract_err_rate: f64,
    pub(super) auth_err_rate: f64,
    pub(super) waste_tax: f64,
    pub(super) has_material_pricing_discrepancy: bool,
    pub(super) has_critical_governance_breach: bool,
    pub(super) p4_ext_count: usize,
    pub(super) p5_ext_count: usize,
    pub(super) p5_ext_first_headline: Option<String>,
    pub(super) deduplicated_penalty: u8,
    pub(super) classification: &'static str,
}

pub(super) fn evaluate_six_pillars(
    provider: &RankingProviderDescriptor,
    telemetry: &ProviderTelemetryEvidence,
    active_ext: &[&ExternalEvidenceRecord],
) -> EvaluatedPillars {
    let ext_for = |pillar: PillarId| -> Vec<&ExternalEvidenceRecord> {
        active_ext
            .iter()
            .copied()
            .filter(|e| e.pillar == pillar)
            .collect()
    };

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
            format!(
                "Wire dialect `{}` with {} cataloged model identifiers.",
                provider.wire_protocol.as_str(),
                provider.models.len()
            ),
            if p5_ext.is_empty() {
                "No undocumented breaking API changes logged on the external governance docket."
                    .to_string()
            } else {
                format!(
                    "{} external governance incident(s) actively weighing on platform predictability.",
                    p5_ext.len()
                )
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
            drivers
        },
        limitations: Vec::new(),
        evidence: p6_evidence,
    };

    EvaluatedPillars {
        p1_score,
        p2_score,
        p3_score,
        p4_score,
        p5_score,
        pillars: vec![pillar_1, pillar_2, pillar_3, pillar_4, pillar_5, pillar_6],
        behavioral_penalty,
        hard_fail_rate,
        tail_ratio,
        rate_limit_rate,
        contract_err_rate,
        auth_err_rate,
        waste_tax,
        has_material_pricing_discrepancy,
        has_critical_governance_breach,
        p4_ext_count: p4_ext.len(),
        p5_ext_count: p5_ext.len(),
        p5_ext_first_headline: p5_ext.first().map(|e| e.headline.clone()),
        deduplicated_penalty,
        classification,
    }
}
