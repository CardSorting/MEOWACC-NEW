// [LAYER: CORE]
//! Non-linear credit synthesis, weakest-link ceilings, evidence sufficiency gates,
//! analyst narrative assembly, and automated surveillance trigger detection.

use std::collections::BTreeSet;

use crate::core::creditwatch::methodology::pillars::{evaluate_six_pillars, EvaluatedPillars};
use crate::core::creditwatch::methodology::types::{
    archetype_pillar_role, AlgorithmicProviderAssessment, ProviderTelemetryEvidence,
};
use crate::domain::{
    BehavioralPenaltyAssessment, CreditRating, CreditWatchDirection, EvidenceItem, EvidenceOrigin,
    EvidenceSufficiency, ExternalEvidenceRecord, PillarAssessment, PillarBand, PillarId,
    RankingProviderDescriptor, RankingProviderTier, RatingOutlook, SurveillanceTrigger,
};

fn build_insufficient_assessment(
    provider: &RankingProviderDescriptor,
    telemetry: ProviderTelemetryEvidence,
    active_ext: &[&ExternalEvidenceRecord],
    current_cw: CreditWatchDirection,
    now_ms: u64,
) -> AlgorithmicProviderAssessment {
    let ext_for = |pillar: PillarId| -> Vec<&ExternalEvidenceRecord> {
        active_ext
            .iter()
            .copied()
            .filter(|e| e.pillar == pillar)
            .collect()
    };

    let limitations = vec![
        format!(
            "Observed sample contains only {} turns (< 5 minimum evidence threshold); CW-METH-2026.1 mandates NR rather than speculative grading.",
            telemetry.turns
        ),
        "Absence of recorded failures on unverified or near-zero volume never constitutes affirmative credit evidence."
            .to_string(),
    ];
    let assumptions = vec![format!(
        "Catalog profile ({}, wire dialect {}) verified via MEOW/ACC Factory registry awaiting live execution receipts.",
        provider.billing_hint,
        provider.wire_protocol.as_str()
    )];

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
                obs.push(
                    "No sufficient live telemetry receipts within the active surveillance window."
                        .to_string(),
                );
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
                    format!(
                        "{} remains unassessed pending verifiable HEAV3NS-MICRO turn receipts.",
                        p.title()
                    )
                } else {
                    format!(
                        "{} has {} logged external evidence item(s) awaiting telemetry corroboration.",
                        p.title(),
                        p_ext.len()
                    )
                },
                key_observations: obs,
                limitations: vec![
                    "Requires >= 5 observed turns to exit NR evidence gate.".to_string()
                ],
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

    AlgorithmicProviderAssessment {
        provider: provider.clone(),
        telemetry,
        sufficiency: EvidenceSufficiency::Insufficient,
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

    if sufficiency == EvidenceSufficiency::Insufficient {
        return build_insufficient_assessment(provider, telemetry, &active_ext, current_cw, now_ms);
    }

    let eval = evaluate_six_pillars(provider, &telemetry, &active_ext);
    let mut structural_caps_applied: Vec<String> = Vec::new();
    let mut strengths: Vec<String> = Vec::new();
    let mut weaknesses: Vec<String> = Vec::new();
    let mut key_risks: Vec<String> = Vec::new();
    let mut upgrade_triggers: Vec<String> = Vec::new();
    let mut downgrade_triggers: Vec<String> = Vec::new();
    let mut assumptions: Vec<String> = Vec::new();
    let mut limitations: Vec<String> = Vec::new();

    // -----------------------------------------------------------------------
    // Non-Linear Credit Synthesis (Archetype Anchor + Structural Floors + Volatility Notches)
    // -----------------------------------------------------------------------
    let core_anchor = match provider.tier {
        RankingProviderTier::Flagship => {
            // Flagship labs: Reliability & Governance & Consistency lead
            eval.p1_score * 0.34
                + eval.p2_score * 0.22
                + eval.p3_score * 0.16
                + eval.p4_score * 0.12
                + eval.p5_score * 0.16
        }
        RankingProviderTier::FastRouter => {
            // Routers/Hubs: Consistency, Commercial Metering & Failover Resilience lead
            eval.p1_score * 0.28
                + eval.p2_score * 0.26
                + eval.p3_score * 0.18
                + eval.p4_score * 0.18
                + eval.p5_score * 0.10
        }
        RankingProviderTier::SubscriptionHub => {
            // Subscription Engines: Reliability, Consistency & Behavioral stability lead
            eval.p1_score * 0.32
                + eval.p2_score * 0.28
                + eval.p3_score * 0.16
                + eval.p4_score * 0.10
                + eval.p5_score * 0.14
        }
        RankingProviderTier::LocalCustom => {
            // Local Sovereign: Zero billing counterparty risk; Execution & Reliability dominate
            eval.p1_score * 0.42
                + eval.p2_score * 0.30
                + eval.p3_score * 0.20
                + eval.p5_score * 0.08
        }
    };

    let mut rating = if core_anchor >= 90.0
        && eval.p1_score >= 92.0
        && eval.p2_score >= 85.0
        && eval.p3_score >= 76.0
        && eval.p4_score >= 82.0
        && eval.p5_score >= 78.0
    {
        CreditRating::AAA
    } else if core_anchor >= 83.0 && eval.p1_score >= 85.0 && eval.p2_score >= 76.0 {
        CreditRating::AA
    } else if core_anchor >= 75.0 && eval.p1_score >= 78.0 {
        CreditRating::A
    } else if core_anchor >= 67.0 && eval.p1_score >= 68.0 {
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
    if eval.deduplicated_penalty > 0 {
        rating = rating.downgrade_notches(eval.deduplicated_penalty);
        structural_caps_applied.push(format!(
            "Behavioral Volatility Penalty: -{} notch(es) ({})",
            eval.deduplicated_penalty,
            eval.classification.replace('_', " ")
        ));
    }

    // Apply Weakest-Link Structural Floors
    if eval.p1_score < 36.0 {
        let cap = if telemetry.recovery_trajectory == "recovering" {
            CreditRating::C
        } else {
            CreditRating::D
        };
        if rating.credit_rank() > cap.credit_rank() {
            rating = cap;
            structural_caps_applied.push(format!(
                "Weakest-Link Floor: Impaired Operational Reliability ({:.1}) caps rating at {}",
                eval.p1_score,
                cap.as_str()
            ));
        }
    } else if eval.p1_score < 50.0 {
        if rating.credit_rank() > CreditRating::CCC.credit_rank() {
            rating = CreditRating::CCC;
            structural_caps_applied.push(format!(
                "Weakest-Link Floor: Weak Operational Reliability ({:.1}) caps rating at CCC",
                eval.p1_score
            ));
        }
    } else if eval.p1_score < 65.0 && rating.credit_rank() > CreditRating::BB.credit_rank() {
        rating = CreditRating::BB;
        structural_caps_applied.push(format!(
            "Weakest-Link Floor: Constrained Operational Reliability ({:.1}) caps rating at BB",
            eval.p1_score
        ));
    }

    if eval.has_material_pricing_discrepancy
        && rating.credit_rank() > CreditRating::BB.credit_rank()
    {
        rating = CreditRating::BB;
        structural_caps_applied.push(
            "Commercial Integrity Ceiling: Material pricing/billing discrepancy on docket caps rating at BB."
                .to_string(),
        );
    }

    if eval.has_critical_governance_breach && rating.credit_rank() > CreditRating::BBB.credit_rank()
    {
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
        || eval.deduplicated_penalty >= 2
        || eval.has_material_pricing_discrepancy
        || eval.has_critical_governance_breach
    {
        RatingOutlook::Negative
    } else if (telemetry.recovery_trajectory == "recovering"
        || (eval.p1_score >= 86.0
            && eval.p2_score >= 80.0
            && sufficiency != EvidenceSufficiency::High))
        && rating != CreditRating::AAA
    {
        RatingOutlook::Positive
    } else {
        RatingOutlook::Stable
    };

    // Assemble analyst strengths, weaknesses, risks, triggers, assumptions, limitations
    if eval.p1_score >= 85.0 {
        strengths.push(format!(
            "High operational reliability ({:.1}% verified ship rate across {} turns).",
            telemetry.verified_ship_rate * 100.0,
            telemetry.turns
        ));
    }
    if eval.p2_score >= 80.0 {
        strengths.push(format!(
            "Predictable execution corridor (p50 {}ms, tail ratio {:.2}x) with contained latency variance.",
            telemetry.p50_ms, eval.tail_ratio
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
    } else if telemetry.exact_token_metering_rate >= 0.90 && !eval.has_material_pricing_discrepancy
    {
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

    if eval.p1_score < 78.0 {
        weaknesses.push(format!(
            "Elevated delivery friction ({:.1}% verified ship rate; {:.1}% failure/rollback rate).",
            telemetry.verified_ship_rate * 100.0,
            eval.hard_fail_rate * 100.0
        ));
    }
    if eval.deduplicated_penalty > 0 {
        weaknesses.push(format!(
            "Behavioral volatility penalty of -{} notch(es) due to tail dispersion ({:.2}x p95/p50) or cross-bucket swings.",
            eval.deduplicated_penalty, eval.tail_ratio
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
        (eval.tail_ratio + 1.2).max(3.6)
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

    let triggers =
        detect_surveillance_triggers(provider, &telemetry, &eval, rating, current_cw, now_ms);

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
        eval.tail_ratio,
        tail_metric_label,
        eval.deduplicated_penalty
    );

    AlgorithmicProviderAssessment {
        provider: provider.clone(),
        telemetry,
        sufficiency,
        indicated_rating: rating,
        indicated_outlook,
        pillars: eval.pillars,
        behavioral_penalty: eval.behavioral_penalty,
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

fn detect_surveillance_triggers(
    provider: &RankingProviderDescriptor,
    telemetry: &ProviderTelemetryEvidence,
    eval: &EvaluatedPillars,
    rating: CreditRating,
    current_cw: CreditWatchDirection,
    now_ms: u64,
) -> Vec<SurveillanceTrigger> {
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
            severity: if eval.p1_score < 60.0 {
                "critical"
            } else {
                "high"
            }
            .to_string(),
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
                eval.hard_fail_rate * 100.0
            ),
            metric_badge: format!("{:.1}% SHIP", telemetry.verified_ship_rate * 100.0),
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    if eval.deduplicated_penalty >= 2 || eval.tail_ratio >= 4.5 {
        triggers.push(SurveillanceTrigger {
            trigger_id: format!("trig:{}:volatility", provider.id),
            provider_id: provider.id.clone(),
            provider_display_name: provider.display_name.clone(),
            current_rating: rating,
            suggested_creditwatch: CreditWatchDirection::Negative,
            severity: if eval.deduplicated_penalty >= 2 {
                "high"
            } else {
                "medium"
            }
            .to_string(),
            category: "Sustained Performance Volatility".to_string(),
            pillar: PillarId::BehavioralRisk,
            origin: EvidenceOrigin::DerivedIndicator,
            headline: format!(
                "{} exhibiting acute latency tail swings ({:.2}x p95/p50; -{} notch behavioral drag)",
                provider.display_name, eval.tail_ratio, eval.deduplicated_penalty
            ),
            detail: format!(
                "Per-round median {}ms vs p95 {}ms (CV {:.2}); predictability risk materially exceeds peer corridor.",
                telemetry.provider_round_p50_ms,
                telemetry.provider_round_p95_ms,
                telemetry.bucket_latency_cv.unwrap_or(0.0)
            ),
            metric_badge: format!("{:.2}x TAIL", eval.tail_ratio),
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    if eval.has_material_pricing_discrepancy || eval.waste_tax >= 20.0 {
        triggers.push(SurveillanceTrigger {
            trigger_id: format!("trig:{}:commercial", provider.id),
            provider_id: provider.id.clone(),
            provider_display_name: provider.display_name.clone(),
            current_rating: rating,
            suggested_creditwatch: CreditWatchDirection::Negative,
            severity: "high".to_string(),
            category: "Material Pricing or Waste Tax Discrepancy".to_string(),
            pillar: PillarId::CommercialIntegrity,
            origin: if eval.has_material_pricing_discrepancy {
                EvidenceOrigin::ExternalEvidence
            } else {
                EvidenceOrigin::DerivedIndicator
            },
            headline: format!(
                "{} flagged for commercial integrity review ({:.1}% waste tax / {} commercial docket notices)",
                provider.display_name,
                eval.waste_tax,
                eval.p4_ext_count
            ),
            detail: "Observed failure waste tax or documented pricing discrepancy threatens commercial credit standing.".to_string(),
            metric_badge: if eval.has_material_pricing_discrepancy {
                "PRICING NOTICE".to_string()
            } else {
                format!("{:.1}% WASTE", eval.waste_tax)
            },
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    if telemetry.rate_limit_hits >= 3 && eval.rate_limit_rate >= 0.12 {
        triggers.push(SurveillanceTrigger {
            trigger_id: format!("trig:{}:rate_limit", provider.id),
            provider_id: provider.id.clone(),
            provider_display_name: provider.display_name.clone(),
            current_rating: rating,
            suggested_creditwatch: CreditWatchDirection::Negative,
            severity: if eval.rate_limit_rate >= 0.25 {
                "high"
            } else {
                "medium"
            }
            .to_string(),
            category: "Capacity Throttling Pressure (HTTP 429)".to_string(),
            pillar: PillarId::InfrastructureResilience,
            origin: EvidenceOrigin::ObservedTelemetry,
            headline: format!(
                "{} triggered {} HTTP 429 rate limits ({:.1}% of turns; {}ms backoff wait)",
                provider.display_name,
                telemetry.rate_limit_hits,
                eval.rate_limit_rate * 100.0,
                telemetry.backoff_wait_ms_total
            ),
            detail: "Directly observed HEAV3NS-MICRO transport telemetry indicates sustained capacity throttling under workload."
                .to_string(),
            metric_badge: format!("{}x 429", telemetry.rate_limit_hits),
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    if telemetry.contract_error_hits >= 3 && eval.contract_err_rate >= 0.10 {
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
                eval.contract_err_rate * 100.0
            ),
            detail: "Elevated HTTP 400/422 or model_not_found responses observed by HEAV3NS-MICRO indicate potential undocumented API changes."
                .to_string(),
            metric_badge: format!("{} CONTRACT", telemetry.contract_error_hits),
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    if telemetry.auth_error_hits >= 3 && eval.auth_err_rate >= 0.10 {
        triggers.push(SurveillanceTrigger {
            trigger_id: format!("trig:{}:auth_errors", provider.id),
            provider_id: provider.id.clone(),
            provider_display_name: provider.display_name.clone(),
            current_rating: rating,
            suggested_creditwatch: CreditWatchDirection::Negative,
            severity: if eval.auth_err_rate >= 0.25 {
                "high"
            } else {
                "medium"
            }
            .to_string(),
            category: "Auth / Session Rejection Drift (HTTP 401/403)".to_string(),
            pillar: PillarId::PlatformGovernance,
            origin: EvidenceOrigin::ObservedTelemetry,
            headline: format!(
                "{} recorded {} HTTP 401/403 auth/session rejections ({:.1}% of observed turns)",
                provider.display_name,
                telemetry.auth_error_hits,
                eval.auth_err_rate * 100.0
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
            severity: if failover_count >= 4 {
                "critical"
            } else {
                "high"
            }
            .to_string(),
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

    if eval.has_critical_governance_breach {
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
                provider.display_name, eval.p5_ext_count
            ),
            detail: eval.p5_ext_first_headline.clone().unwrap_or_else(|| {
                "API breaking change or governance communication event.".to_string()
            }),
            metric_badge: "GOV EVENT".to_string(),
            already_on_creditwatch: already_on_cw,
            detected_at_ms: now_ms,
        });
    }

    if telemetry.recovery_trajectory == "recovering"
        && eval.p1_score >= 82.0
        && eval.deduplicated_penalty == 0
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

    triggers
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
