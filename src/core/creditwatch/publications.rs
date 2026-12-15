// [LAYER: CORE]
//! Institutional Publication Engine for **MEOW/ACC CreditWatch**.
//!
//! Every material rating action produces an auditable, eight-paragraph formal publication
//! grounded strictly in observed telemetry, derived indicators, logged external evidence,
//! and explicitly labeled committee or algorithmic judgments.

use chrono::{DateTime, Utc};

use crate::core::creditwatch::methodology::AlgorithmicProviderAssessment;
use crate::domain::{
    ComparativeCreditReport, ComparativePeerRow, CreditPublication, CreditRating, CreditWatchCase,
    CreditWatchDirection, DecisionAuthority, EvidenceItem, EvidenceOrigin, ExternalEvidenceRecord,
    PillarId, ProviderRatingState, PublicationKind, PublicationParagraph, RatingActionRecord,
    RatingActionType, CREDITWATCH_AGENCY_NAME, CREDITWATCH_METHODOLOGY_VERSION, CREDITWATCH_MOTTO,
};
use crate::plumbing::sha256_hex;

fn format_dateline(ts_ms: u64) -> String {
    let dt = DateTime::<Utc>::from_timestamp_millis(ts_ms as i64).unwrap_or_else(Utc::now);
    format!(
        "NEW YORK / MEOW-HQ ({}) — {}",
        dt.format("%Y-%m-%d %H:%M UTC"),
        CREDITWATCH_AGENCY_NAME
    )
}

fn collect_key_metrics(assessment: &AlgorithmicProviderAssessment) -> Vec<EvidenceItem> {
    let mut items = Vec::new();
    for p in &assessment.pillars {
        if let Some(first) = p.evidence.first() {
            items.push(first.clone());
        }
    }
    items
}

/// Generates an auditable **8-paragraph** formal Rating Action Report for every rating decision.
#[allow(clippy::too_many_arguments)]
pub fn build_rating_action_report(
    publication_id: String,
    action: &RatingActionRecord,
    assessment: &AlgorithmicProviderAssessment,
    external_evidence: &[ExternalEvidenceRecord],
    custom_rationale: &str,
) -> CreditPublication {
    let p = &assessment.provider;
    let t = &assessment.telemetry;
    let bp = &assessment.behavioral_penalty;
    let action_verb = match action.action_type {
        RatingActionType::Assigned => "Assigns",
        RatingActionType::Affirmed => "Affirms",
        RatingActionType::Upgraded => "Upgrades",
        RatingActionType::Downgraded => "Downgrades",
        RatingActionType::PlacedUnderReview => "Places Under CreditWatch Review",
        RatingActionType::ResolvedReview => "Resolves CreditWatch Review on",
        RatingActionType::OutlookChanged => "Revises Rating Outlook on",
        RatingActionType::Suspended => "Suspends Credit Rating of",
        RatingActionType::Withdrawn => "Withdraws Credit Rating of",
    };

    let title = match action.action_type {
        RatingActionType::Upgraded | RatingActionType::Downgraded => format!(
            "{} {} {} to '{}' from '{}'; Outlook {}",
            CREDITWATCH_AGENCY_NAME,
            action_verb,
            p.display_name,
            action.new_rating.as_str(),
            action.previous_rating.as_str(),
            action.new_outlook.label()
        ),
        RatingActionType::Assigned => format!(
            "{} {} Initial '{}' ({}) Credit Rating to {}; Outlook {}",
            CREDITWATCH_AGENCY_NAME,
            action_verb,
            action.new_rating.as_str(),
            action.new_rating.classification(),
            p.display_name,
            action.new_outlook.label()
        ),
        RatingActionType::Affirmed => format!(
            "{} {} '{}' Credit Rating on {}; Outlook {}",
            CREDITWATCH_AGENCY_NAME,
            action_verb,
            action.new_rating.as_str(),
            p.display_name,
            action.new_outlook.label()
        ),
        RatingActionType::Suspended | RatingActionType::Withdrawn => format!(
            "{} {} {} (Prior Rating: '{}')",
            CREDITWATCH_AGENCY_NAME,
            action_verb,
            p.display_name,
            action.previous_rating.as_str()
        ),
        _ => format!(
            "{} {} {} — Rating '{}' | Outlook {}",
            CREDITWATCH_AGENCY_NAME,
            action_verb,
            p.display_name,
            action.new_rating.as_str(),
            action.new_outlook.label()
        ),
    };

    let subtitle = format!(
        "{} · Methodology {} · Action ID {} · {}",
        action.authority.label(),
        action.methodology_version,
        action.action_id,
        CREDITWATCH_MOTTO
    );

    let authority_origin = match action.authority {
        DecisionAuthority::RatingCommittee => EvidenceOrigin::AnalystJudgment,
        DecisionAuthority::AlgorithmicSurveillance => EvidenceOrigin::AlgorithmicConclusion,
    };

    let p1 = &assessment.pillars[0];
    let p2 = &assessment.pillars[1];
    let p3 = &assessment.pillars[2];
    let p4 = &assessment.pillars[3];
    let p5 = &assessment.pillars[4];

    let caps_prose = if assessment.structural_caps_applied.is_empty() {
        "No structural ceiling or weakest-link floor overrode the base archetype anchor during this review.".to_string()
    } else {
        format!(
            "Non-linear structural controls actively bounded the credit synthesis: {}.",
            assessment.structural_caps_applied.join("; ")
        )
    };

    let ext_prose = if external_evidence.is_empty() {
        "No active external governance or commercial incident notices were logged on the institutional docket during this surveillance window; commercial and governance pillars therefore reflect directly observed metering fidelity and wire-dialect conformance.".to_string()
    } else {
        let headlines: Vec<String> = external_evidence
            .iter()
            .take(4)
            .map(|e| {
                format!(
                    "{} [{} — {}]",
                    e.headline,
                    e.pillar.title(),
                    e.severity.to_uppercase()
                )
            })
            .collect();
        format!(
            "The CreditWatch docket incorporates {} external evidence filing(s), including: {}. These filings are explicitly segregated from zero-PII runtime telemetry and weighed under Pillars IV–VI.",
            external_evidence.len(),
            headlines.join("; ")
        )
    };

    let trigger_prose = if action.triggering_events.is_empty() {
        "Scheduled periodic credit surveillance and telemetry window reconciliation.".to_string()
    } else {
        action.triggering_events.join("; ")
    };

    let watch_prose = if action.creditwatch_direction == CreditWatchDirection::None {
        format!(
            "{} is not currently listed on CreditWatch. The {} Rating Outlook reflects MEOW/ACC CreditWatch's forward-looking 30–90 day directional opinion based on chronological bucket trajectory ({}) and pending structural catalysts.",
            p.display_name,
            action.new_outlook.label(),
            t.recovery_trajectory.replace('_', " ")
        )
    } else {
        format!(
            "{} carries an active {} designation alongside its '{}' rating. Consistent with institutional separation under {}, CreditWatch placement signals active near-term surveillance and never mechanically alters the headline rating without formal committee or surveillance resolution.",
            p.display_name,
            action.creditwatch_direction.label(),
            action.new_rating.as_str(),
            action.methodology_version
        )
    };

    // Eight-paragraph formal institutional credit release
    let paragraphs = vec![
        PublicationParagraph {
            heading: "1. Institutional Rating Action & Sovereign Determination".to_string(),
            body: format!(
                "{} today {} the long-term operational and commercial credit rating of {} ({}) at '{}' ({}) from '{}' ({}), with a {} Rating Outlook. This determination is formally classified as a {} chaired by {} under methodology {}. {}",
                CREDITWATCH_AGENCY_NAME,
                action_verb.to_lowercase(),
                p.display_name,
                p.tier.display_label(),
                action.new_rating.as_str(),
                action.new_rating.classification(),
                action.previous_rating.as_str(),
                action.previous_rating.classification(),
                action.new_outlook.label(),
                action.authority.label(),
                action.committee_chair,
                action.methodology_version,
                custom_rationale.trim()
            ),
            origin: authority_origin,
        },
        PublicationParagraph {
            heading: "2. Primary Analytical Drivers & Triggering Events".to_string(),
            body: format!(
                "The rating action was triggered by: {}. Under {}, MEOW/ACC CreditWatch refuses simplistic arithmetic averaging of telemetry gauges; instead, {} is anchored according to its '{}' risk transmission archetype and subjected to non-linear floors, sufficiency gates, and behavioral notch deductions. {}",
                trigger_prose,
                action.methodology_version,
                p.display_name,
                p.tier.display_label(),
                caps_prose
            ),
            origin: authority_origin,
        },
        PublicationParagraph {
            heading: "3. Pillar I — Operational Reliability & Service Continuity".to_string(),
            body: format!(
                "Operational Reliability is assessed as {} (diagnostic indicator: {}). Across the active surveillance window of {} verified HEAV3NS-MICRO turn(s), {} recorded a {:.1}% verified completion rate ({} completed, {} failed, {} rolled back, {} cancelled) with an average retry density of {:.2} retries per turn and {} degraded chronological bucket(s) out of {}. {}",
                p1.band.label(),
                p1.signal_score.map(|s| format!("{s:.1}/100")).unwrap_or_else(|| "Unassessed".to_string()),
                t.turns,
                p.display_name,
                t.verified_ship_rate * 100.0,
                t.completed_turns,
                t.failed_turns,
                t.rolled_back_turns,
                t.cancelled_turns,
                t.retry_rate,
                t.degraded_buckets,
                t.distinct_time_buckets,
                p1.summary
            ),
            origin: EvidenceOrigin::ObservedTelemetry,
        },
        PublicationParagraph {
            heading: "4. Pillar II — Execution Consistency & Tail-Latency Regime".to_string(),
            body: {
                let speed_clause = if let (Some(p50_us), Some(p95_us), true) =
                    (t.tpot_p50_us, t.tpot_p95_us, t.tpot_sample_count >= 3)
                {
                    let p50_tps = 1_000_000.0 / (p50_us.max(1) as f64);
                    let p95_tps = 1_000_000.0 / (p95_us.max(1) as f64);
                    format!(
                        "Workload-normalized decode throughput stands at p50 {:.1} tok/s ({:.1}ms/tok) and p95 {:.1} tok/s ({:.1}ms/tok) across {} completed generation turns (E2E turn wall-clock p50 {}ms / p95 {}ms; TTFT p50 {}ms)",
                        p50_tps,
                        (p50_us as f64) / 1_000.0,
                        p95_tps,
                        (p95_us as f64) / 1_000.0,
                        t.tpot_sample_count,
                        t.p50_ms,
                        t.p95_ms,
                        t.ttft_p50_ms
                    )
                } else {
                    format!(
                        "Harness-isolated per-round provider wait stands at p50 {}ms, p95 {}ms, and p99 {}ms across {} active inference turns (E2E turn wall-clock p50 {}ms / p95 {}ms; TTFT p50 {}ms)",
                        t.provider_round_p50_ms,
                        t.provider_round_p95_ms,
                        t.provider_round_p99_ms,
                        t.inference_turns,
                        t.p50_ms,
                        t.p95_ms,
                        t.ttft_p50_ms
                    )
                };
                format!(
                    "Execution Consistency is assessed as {} (diagnostic indicator: {}). {}, yielding a p95/p50 tail expansion ratio of {} and a cross-bucket latency coefficient of variation of {}. CreditWatch emphasizes execution predictability over headline median speed: sustained narrow tail envelopes protect engineering workflows far more reliably than erratic sub-second bursts punctuated by multi-second stalls.",
                    p2.band.label(),
                    p2.signal_score.map(|s| format!("{s:.1}/100")).unwrap_or_else(|| "Unassessed".to_string()),
                    speed_clause,
                    t.tail_ratio.map(|r| format!("{r:.2}x")).unwrap_or_else(|| "N/A".to_string()),
                    t.bucket_latency_cv.map(|c| format!("{c:.2}")).unwrap_or_else(|| "N/A".to_string()),
                )
            },
            origin: EvidenceOrigin::DerivedIndicator,
        },
        PublicationParagraph {
            heading: "5. Pillar III & VI — Infrastructure Resilience & Behavioral Volatility Penalty".to_string(),
            body: format!(
                "Infrastructure Resilience stands at {} ({:.1}% KV-cache prefix stability, {:.1}% blended cache hit rate, {} active model endpoint(s) out of {} catalog listings, {:.0}% lead-model concentration). Behavioral Risk is classified as '{}' with a raw volatility adjustment of -{} notch(es) and a deduplicated institutional notch penalty of -{} notch(es). Correlation audit: {}",
                p3.band.label(),
                t.kv_prefix_stability_rate * 100.0,
                t.kv_cache_hit_rate * 100.0,
                t.active_models_count,
                p.models.len(),
                t.max_model_concentration_pct,
                bp.classification.replace('_', " "),
                bp.raw_notch_penalty,
                bp.deduplicated_notch_penalty,
                bp.correlation_dedup_note
            ),
            origin: EvidenceOrigin::DerivedIndicator,
        },
        PublicationParagraph {
            heading: "6. Pillar IV & V — Commercial Integrity & Platform Governance".to_string(),
            body: format!(
                "Commercial Integrity is rated {} (exact token metering observed on {:.1}% of turns; billing classification '{}'; failure waste tax: {}). Platform Governance is rated {} on wire dialect `{}`. {}",
                p4.band.label(),
                t.exact_token_metering_rate * 100.0,
                p.billing_hint,
                t.failure_waste_tax_pct.map(|w| format!("{w:.1}% of metered spend")).unwrap_or_else(|| "N/A (local or unmetered)".to_string()),
                p5.band.label(),
                p.wire_protocol.as_str(),
                ext_prose
            ),
            origin: if external_evidence.is_empty() {
                EvidenceOrigin::ObservedTelemetry
            } else {
                EvidenceOrigin::ExternalEvidence
            },
        },
        PublicationParagraph {
            heading: "7. Rating Outlook, CreditWatch Standing & Rating Catalysts".to_string(),
            body: format!(
                "{} Upside catalysts: {} Downside catalysts: {}",
                watch_prose,
                assessment.upgrade_triggers.join(" "),
                assessment.downgrade_triggers.join(" ")
            ),
            origin: authority_origin,
        },
        PublicationParagraph {
            heading: "8. Evidence Provenance, Analytical Limitations & Institutional Disclosures".to_string(),
            body: format!(
                "Evidence sufficiency for this action is classified as '{}'. Analytical assumptions: {} Evidence limitations: {} MEOW/ACC CreditWatch affirms that credit ratings reflect institutional creditworthiness only—distinct from operational benchmarks, market sentiment, and verified token cap (vTOK) economic productivity. Every claim in this release is bound to record digest {} under {}.",
                assessment.sufficiency.label(),
                assessment.analytical_assumptions.join(" "),
                assessment.evidence_limitations.join(" "),
                &action.record_sha256[..16],
                action.methodology_version
            ),
            origin: EvidenceOrigin::AlgorithmicConclusion,
        },
    ];

    let dateline = format_dateline(action.decided_at_ms);
    let summary = format!(
        "{} ({} -> {}, Outlook: {}, Authority: {}). {}",
        p.display_name,
        action.previous_rating.as_str(),
        action.new_rating.as_str(),
        action.new_outlook.label(),
        action.authority.badge(),
        custom_rationale.trim()
    );

    let key_metrics = collect_key_metrics(assessment);
    let disclosures = vec![
        format!("Decision Authority: {} (Chair: {}).", action.authority.label(), action.committee_chair),
        format!("Methodology Version: {} · Evidence Sufficiency: {}.", action.methodology_version, assessment.sufficiency.label()),
        "Analytical Independence: Credit ratings do not modify MEOW/ACC Verified Token Cap (vTOK), unit ship cost, or market capitalization calculations.".to_string(),
    ];

    let digest_input = format!(
        "{}:{}:{}:{}:{}",
        publication_id,
        action.action_id,
        action.new_rating.as_str(),
        action.decided_at_ms,
        title
    );
    let document_sha256 = sha256_hex(digest_input.as_bytes());

    CreditPublication {
        publication_id,
        kind: PublicationKind::RatingActionReport,
        provider_id: Some(p.id.clone()),
        provider_display_name: Some(p.display_name.clone()),
        title,
        subtitle,
        dateline,
        published_at_ms: action.decided_at_ms,
        methodology_version: action.methodology_version.clone(),
        authority: action.authority,
        rating_at_publication: Some(action.new_rating),
        previous_rating: Some(action.previous_rating),
        outlook_at_publication: Some(action.new_outlook),
        creditwatch_at_publication: Some(action.creditwatch_direction),
        related_action_id: Some(action.action_id.clone()),
        related_case_id: None,
        summary,
        paragraphs,
        key_metrics,
        disclosures,
        document_sha256,
    }
}

pub fn build_creditwatch_bulletin(
    publication_id: String,
    case: &CreditWatchCase,
    assessment: &AlgorithmicProviderAssessment,
    is_resolution: bool,
    now_ms: u64,
) -> CreditPublication {
    let p = &assessment.provider;
    let title = if is_resolution {
        format!(
            "CreditWatch Resolution Bulletin: {} Removed from {} (Rating '{}')",
            p.display_name,
            case.direction.label(),
            case.rating_at_placement.as_str()
        )
    } else {
        format!(
            "CreditWatch Placement Bulletin: {} Placed on {} — Current Rating '{}' Unchanged",
            p.display_name,
            case.direction.label(),
            case.rating_at_placement.as_str()
        )
    };

    let subtitle = format!(
        "Surveillance Case {} · {} · Methodology {}",
        case.case_id,
        case.authority.label(),
        CREDITWATCH_METHODOLOGY_VERSION
    );

    let origin = match case.authority {
        DecisionAuthority::RatingCommittee => EvidenceOrigin::AnalystJudgment,
        DecisionAuthority::AlgorithmicSurveillance => EvidenceOrigin::AlgorithmicConclusion,
    };

    let paragraphs = if is_resolution {
        vec![
            PublicationParagraph {
                heading: "1. CreditWatch Resolution Summary".to_string(),
                body: format!(
                    "{} has formally resolved surveillance case {} and removed {} from {}. Resolution determination: {}",
                    CREDITWATCH_AGENCY_NAME,
                    case.case_id,
                    p.display_name,
                    case.direction.label(),
                    case.resolution_summary
                        .as_deref()
                        .unwrap_or("Surveillance review concluded by the CreditWatch committee.")
                ),
                origin,
            },
            PublicationParagraph {
                heading: "2. Original Triggers & Surveillance Findings".to_string(),
                body: format!(
                    "Case {} was originally opened on rating '{}' following triggers: {}. During the review, the surveillance desk verified {} live turn(s) ({:.1}% ship rate, p50 {}ms, p95 {}ms) and audited all active external docket filings.",
                    case.case_id,
                    case.rating_at_placement.as_str(),
                    case.trigger_events.join("; "),
                    assessment.telemetry.turns,
                    assessment.telemetry.verified_ship_rate * 100.0,
                    assessment.telemetry.p50_ms,
                    assessment.telemetry.p95_ms
                ),
                origin: EvidenceOrigin::ObservedTelemetry,
            },
            PublicationParagraph {
                heading: "3. Resulting Action & Ongoing Monitoring".to_string(),
                body: format!(
                    "{} Regular periodic surveillance continues under {}.",
                    match &case.resolution_action_id {
                        Some(aid) => format!("A formal linked Rating Action ({aid}) has been recorded with its accompanying eight-paragraph Rating Action Report."),
                        None => "The review concluded without modifying the headline credit rating; normal surveillance cadence resumes.".to_string(),
                    },
                    CREDITWATCH_METHODOLOGY_VERSION
                ),
                origin,
            },
        ]
    } else {
        vec![
            PublicationParagraph {
                heading: "1. CreditWatch Placement Notice (Rating Unchanged)".to_string(),
                body: format!(
                    "{} has placed the '{}' ({}) credit rating of {} on {}. In accordance with institutional CreditWatch doctrine, placement under active surveillance DOES NOT automatically alter the provider's current credit rating; it signals a heightened probability of a near-term rating action pending verification of material developments.",
                    CREDITWATCH_AGENCY_NAME,
                    case.rating_at_placement.as_str(),
                    case.rating_at_placement.classification(),
                    p.display_name,
                    case.direction.label()
                ),
                origin,
            },
            PublicationParagraph {
                heading: "2. Material Surveillance Triggers & Analytical Basis".to_string(),
                body: format!(
                    "Triggering developments: {}. Analytical basis: {}",
                    case.trigger_events.join("; "),
                    case.analytical_basis
                ),
                origin,
            },
            PublicationParagraph {
                heading: "3. Monitoring Criteria & Expected Resolution Horizon".to_string(),
                body: format!(
                    "Expected resolution window: {}. CreditWatch surveillance will evaluate: {}. Upon completion, the agency will issue a formal Resolution Bulletin and, if warranted, convene a Rating Action.",
                    case.expected_resolution_window,
                    if case.monitoring_criteria.is_empty() {
                        "chronological ship-rate recovery, tail-latency containment, and resolution of logged commercial or governance notices".to_string()
                    } else {
                        case.monitoring_criteria.join("; ")
                    }
                ),
                origin: EvidenceOrigin::DerivedIndicator,
            },
        ]
    };

    let summary = if is_resolution {
        format!(
            "Resolved {} on {}: {}",
            case.direction.label(),
            p.display_name,
            case.resolution_summary
                .as_deref()
                .unwrap_or("Review closed.")
        )
    } else {
        format!(
            "Placed {} ('{}') on {} without altering current rating. Basis: {}",
            p.display_name,
            case.rating_at_placement.as_str(),
            case.direction.label(),
            case.analytical_basis
        )
    };

    let digest_input = format!(
        "{}:{}:{}:{}",
        publication_id, case.case_id, is_resolution, now_ms
    );
    let document_sha256 = sha256_hex(digest_input.as_bytes());

    CreditPublication {
        publication_id,
        kind: PublicationKind::CreditWatchBulletin,
        provider_id: Some(p.id.clone()),
        provider_display_name: Some(p.display_name.clone()),
        title,
        subtitle,
        dateline: format_dateline(now_ms),
        published_at_ms: now_ms,
        methodology_version: CREDITWATCH_METHODOLOGY_VERSION.to_string(),
        authority: case.authority,
        rating_at_publication: Some(case.rating_at_placement),
        previous_rating: Some(case.rating_at_placement),
        outlook_at_publication: Some(assessment.indicated_outlook),
        creditwatch_at_publication: Some(if is_resolution {
            CreditWatchDirection::None
        } else {
            case.direction
        }),
        related_action_id: case.resolution_action_id.clone(),
        related_case_id: Some(case.case_id.clone()),
        summary,
        paragraphs,
        key_metrics: collect_key_metrics(assessment),
        disclosures: vec![
            "CreditWatch Independence Rule: Active CreditWatch listing does not mechanically alter a provider's standing rating.".to_string(),
            format!("Authority: {}.", case.authority.label()),
        ],
        document_sha256,
    }
}

pub fn build_opinion_rationale_paragraphs(
    assessment: &AlgorithmicProviderAssessment,
    state: &ProviderRatingState,
) -> Vec<PublicationParagraph> {
    let p = &assessment.provider;
    let t = &assessment.telemetry;
    let bp = &assessment.behavioral_penalty;

    let origin = match state.authority {
        DecisionAuthority::RatingCommittee => EvidenceOrigin::AnalystJudgment,
        DecisionAuthority::AlgorithmicSurveillance => EvidenceOrigin::AlgorithmicConclusion,
    };

    let override_note = if state.committee_override
        && state.current_rating != assessment.indicated_rating
    {
        format!(
            " Note: The convened Rating Committee maintains '{}' versus the algorithmic baseline indication of '{}', reflecting qualitative committee judgment recorded on the docket.",
            state.current_rating.as_str(),
            assessment.indicated_rating.as_str()
        )
    } else {
        String::new()
    };

    vec![
        PublicationParagraph {
            heading: "Institutional Credit Thesis".to_string(),
            body: format!(
                "{} carries a {} credit rating of '{}' ({}) with a {} Outlook and CreditWatch status '{}'. {}{}",
                p.display_name,
                state.authority.badge(),
                state.current_rating.as_str(),
                state.current_rating.classification(),
                state.outlook.label(),
                state.creditwatch.label(),
                assessment.headline_rationale,
                override_note
            ),
            origin,
        },
        PublicationParagraph {
            heading: "Operational & Execution Standing".to_string(),
            body: if t.turns == 0 {
                format!(
                    "{} has zero observed live turns in the current MEOW/ACC telemetry window. Under {}, zero observed failures never constitute proof of operational creditworthiness; the provider remains NR until verifiable turn receipts accumulate.",
                    p.display_name, CREDITWATCH_METHODOLOGY_VERSION
                )
            } else {
                format!(
                    "Across {} verified turns spanning {} chronological bucket(s), {} achieved a {:.1}% verified completion rate with p50 {}ms, p95 {}ms, and p99 {}ms latency (tail ratio {}). Behavioral risk assessment applies -{} deduplicated notch(es) ({}).",
                    t.turns,
                    t.distinct_time_buckets,
                    p.display_name,
                    t.verified_ship_rate * 100.0,
                    t.p50_ms,
                    t.p95_ms,
                    t.p99_ms,
                    t.tail_ratio.map(|r| format!("{r:.2}x")).unwrap_or_else(|| "N/A".to_string()),
                    bp.deduplicated_notch_penalty,
                    bp.correlation_dedup_note
                )
            },
            origin: EvidenceOrigin::ObservedTelemetry,
        },
        PublicationParagraph {
            heading: "Commercial, Governance & Evidence Integrity".to_string(),
            body: format!(
                "Operating on `{}` under commercial model '{}', {} exhibits {:.1}% exact token metering fidelity and '{}' evidence sufficiency. {}",
                p.wire_protocol.as_str(),
                p.billing_hint,
                p.display_name,
                t.exact_token_metering_rate * 100.0,
                assessment.sufficiency.label(),
                if assessment.structural_caps_applied.is_empty() {
                    "No structural rating ceiling is currently binding.".to_string()
                } else {
                    format!(
                        "Active methodology caps: {}.",
                        assessment.structural_caps_applied.join("; ")
                    )
                }
            ),
            origin: EvidenceOrigin::DerivedIndicator,
        },
    ]
}

#[allow(clippy::too_many_arguments)]
pub fn build_periodic_credit_review_publication(
    publication_id: String,
    reviewer: &str,
    scope_provider: Option<&AlgorithmicProviderAssessment>,
    rated_count: usize,
    nr_count: usize,
    actions_taken: usize,
    triggers_found: usize,
    now_ms: u64,
) -> CreditPublication {
    let (title, provider_id, provider_display_name, rating_opt, outlook_opt) = if let Some(a) =
        scope_provider
    {
        (
            format!(
                "Periodic Credit Review: {} — Indicated '{}' ({})",
                a.provider.display_name,
                a.indicated_rating.as_str(),
                a.indicated_outlook.label()
            ),
            Some(a.provider.id.clone()),
            Some(a.provider.display_name.clone()),
            Some(a.indicated_rating),
            Some(a.indicated_outlook),
        )
    } else {
        (
                format!(
                    "Fleet Periodic Credit Review: {rated_count} Rated Providers, {nr_count} NR, {triggers_found} Surveillance Triggers"
                ),
                None,
                None,
                None,
                None,
            )
    };

    let paragraphs = vec![
        PublicationParagraph {
            heading: "1. Review Mandate & Scope".to_string(),
            body: format!(
                "{CREDITWATCH_AGENCY_NAME} conducted a formal Periodic Credit Review initiated by {reviewer} under methodology {CREDITWATCH_METHODOLOGY_VERSION}. Scope covered {rated_count} rated provider(s) and {nr_count} unrated (NR) catalog venue(s), auditing live zero-PII HEAV3NS-MICRO turn receipts alongside external commercial and governance filings."
            ),
            origin: EvidenceOrigin::AlgorithmicConclusion,
        },
        PublicationParagraph {
            heading: "2. Surveillance Findings & Rating Alignment".to_string(),
            body: format!(
                "The surveillance sweep identified {triggers_found} active material trigger(s) and recorded {actions_taken} algorithmic rating action(s). Providers failing the 5-turn evidence sufficiency threshold remain strictly designated NR to preserve institutional integrity."
            ),
            origin: EvidenceOrigin::DerivedIndicator,
        },
        PublicationParagraph {
            heading: "3. Next Surveillance Cycle & Disclosures".to_string(),
            body: "All evaluated providers remain under continuous telemetry surveillance with formal periodic review windows scheduled every 7 days or immediately upon breach of reliability, tail-volatility, commercial, or governance triggers.".to_string(),
            origin: EvidenceOrigin::AlgorithmicConclusion,
        },
    ];

    let summary = format!(
        "Periodic review by {reviewer}: {rated_count} rated, {nr_count} NR, {triggers_found} trigger(s), {actions_taken} rating action(s)."
    );
    let document_sha256 = sha256_hex(format!("{publication_id}:{now_ms}:{summary}").as_bytes());

    CreditPublication {
        publication_id,
        kind: PublicationKind::PeriodicCreditReview,
        provider_id,
        provider_display_name,
        title,
        subtitle: format!(
            "Scheduled Surveillance Review · Reviewer: {reviewer} · {CREDITWATCH_METHODOLOGY_VERSION}"
        ),
        dateline: format_dateline(now_ms),
        published_at_ms: now_ms,
        methodology_version: CREDITWATCH_METHODOLOGY_VERSION.to_string(),
        authority: DecisionAuthority::AlgorithmicSurveillance,
        rating_at_publication: rating_opt,
        previous_rating: rating_opt,
        outlook_at_publication: outlook_opt,
        creditwatch_at_publication: None,
        related_action_id: None,
        related_case_id: None,
        summary,
        paragraphs,
        key_metrics: scope_provider.map(collect_key_metrics).unwrap_or_default(),
        disclosures: vec![
            "Automated surveillance findings are explicitly distinguished from convened Rating Committee judgments.".to_string(),
        ],
        document_sha256,
    }
}

pub fn build_comparative_credit_report(
    assessments: &[(&AlgorithmicProviderAssessment, &ProviderRatingState)],
    now_ms: u64,
) -> ComparativeCreditReport {
    let mut peers: Vec<ComparativePeerRow> = assessments
        .iter()
        .filter(|(_, st)| st.current_rating != CreditRating::NR)
        .map(|(a, st)| {
            let mut scored_pillars: Vec<(PillarId, f64)> = a
                .pillars
                .iter()
                .filter_map(|p| p.signal_score.map(|s| (p.pillar, s)))
                .collect();
            scored_pillars.sort_by(|x, y| y.1.total_cmp(&x.1));
            let strongest = scored_pillars
                .first()
                .map(|x| x.0)
                .unwrap_or(PillarId::OperationalReliability);
            let weakest = scored_pillars
                .last()
                .map(|x| x.0)
                .unwrap_or(PillarId::BehavioralRisk);

            let driver = if a.behavioral_penalty.deduplicated_notch_penalty > 0 {
                format!(
                    "Penalized -{} notch(es) for behavioral tail volatility ({:.2}x p95/p50).",
                    a.behavioral_penalty.deduplicated_notch_penalty,
                    a.telemetry.tail_ratio.unwrap_or(0.0)
                )
            } else if !a.structural_caps_applied.is_empty() {
                a.structural_caps_applied[0].clone()
            } else {
                format!(
                    "Anchored by {} ({:.1}% ship, p50 {}ms).",
                    strongest.title(),
                    a.telemetry.verified_ship_rate * 100.0,
                    a.telemetry.p50_ms
                )
            };

            ComparativePeerRow {
                provider_id: a.provider.id.clone(),
                display_name: a.provider.display_name.clone(),
                monogram: a.provider.monogram.clone(),
                color_hex: a.provider.color_hex.clone(),
                tier_label: a.provider.tier.display_label().to_string(),
                current_rating: st.current_rating,
                outlook: st.outlook,
                creditwatch: st.creditwatch,
                evidence_sufficiency: a.sufficiency,
                observed_turns: a.telemetry.turns,
                verified_ship_rate: a.telemetry.verified_ship_rate,
                p50_ms: a.telemetry.p50_ms,
                p95_ms: a.telemetry.p95_ms,
                tail_ratio: a.telemetry.tail_ratio,
                behavioral_notch_penalty: a.behavioral_penalty.deduplicated_notch_penalty,
                strongest_pillar: strongest,
                weakest_pillar: weakest,
                differentiating_driver: driver,
            }
        })
        .collect();

    peers.sort_by(|a, b| {
        b.current_rating
            .credit_rank()
            .cmp(&a.current_rating.credit_rank())
            .then(b.observed_turns.cmp(&a.observed_turns))
            .then(a.display_name.cmp(&b.display_name))
    });

    let ig_count = peers
        .iter()
        .filter(|p| p.current_rating.is_investment_grade())
        .count();
    let spec_count = peers.len().saturating_sub(ig_count);
    let penalized_count = peers
        .iter()
        .filter(|p| p.behavioral_notch_penalty > 0)
        .count();

    let mut key_findings = Vec::new();
    if let Some(top) = peers.first() {
        key_findings.push(format!(
            "Highest credit standing: {} at '{}' ({} Outlook, {:.1}% verified ship across {} turns).",
            top.display_name,
            top.current_rating.as_str(),
            top.outlook.label(),
            top.verified_ship_rate * 100.0,
            top.observed_turns
        ));
    }
    if let Some(bottom) = peers.last() {
        if peers.len() > 1 {
            key_findings.push(format!(
                "Weakest rated peer: {} at '{}' — primary differentiator: {}",
                bottom.display_name,
                bottom.current_rating.as_str(),
                bottom.differentiating_driver
            ));
        }
    }
    key_findings.push(format!(
        "Credit bifurcation: {ig_count} Investment Grade (AAA–BBB) vs {spec_count} Speculative/Default (BB–D); {penalized_count} rated peer(s) carry active behavioral volatility notch deductions."
    ));
    key_findings.push(
        "Unobserved providers remain strictly segregated as NR so high-throughput peer rankings never conflate silence with credit strength."
            .to_string(),
    );

    let rating_dispersion_note = if peers.len() >= 2 {
        let spread = peers
            .first()
            .unwrap()
            .current_rating
            .credit_rank()
            .saturating_sub(peers.last().unwrap().current_rating.credit_rank());
        format!(
            "Cross-provider rating dispersion spans {} credit notch(es) from '{}' ({}) to '{}' ({}).",
            spread,
            peers.first().unwrap().current_rating.as_str(),
            peers.first().unwrap().display_name,
            peers.last().unwrap().current_rating.as_str(),
            peers.last().unwrap().display_name
        )
    } else if peers.len() == 1 {
        format!(
            "Only 1 provider ({}) currently satisfies the evidence sufficiency gate; cross-provider dispersion expands as additional venues record >= 5 verified turns.",
            peers[0].display_name
        )
    } else {
        "No providers currently satisfy the 5-turn evidence sufficiency threshold; all tracked venues are faithfully held at NR.".to_string()
    };

    let executive_summary = format!(
        "Comparative Credit Analysis across {} rated AI inference provider(s) under {}. {}",
        peers.len(),
        CREDITWATCH_METHODOLOGY_VERSION,
        rating_dispersion_note
    );

    let methodology_paragraphs = vec![
        PublicationParagraph {
            heading: "Cross-Provider Credit Dispersion & Predictability Premium".to_string(),
            body: format!(
                "{rating_dispersion_note} Across rated venues, MEOW/ACC CreditWatch differentiates creditworthiness by tail predictability, operational continuity, and commercial/governance discipline—explicitly rejecting raw throughput or median latency as standalone proxies for credit strength."
            ),
            origin: EvidenceOrigin::DerivedIndicator,
        },
        PublicationParagraph {
            heading: "Distinction From Tokenomics & Market Capitalization".to_string(),
            body: "A high-volume provider leading MEOW/ACC Verified Token Cap (vTOK) may still hold a lower credit rating than a smaller, steadier peer if tail-latency volatility, failure waste tax, or governance instability impairs its risk-adjusted reliability.".to_string(),
            origin: EvidenceOrigin::AlgorithmicConclusion,
        },
    ];

    ComparativeCreditReport {
        report_id: format!("cw-comp-{}", now_ms / 1000),
        generated_at_ms: now_ms,
        methodology_version: CREDITWATCH_METHODOLOGY_VERSION.to_string(),
        title: "MEOW/ACC CreditWatch — Comparative Inference Provider Credit Analysis".to_string(),
        executive_summary,
        key_findings,
        rating_dispersion_note,
        peers,
        methodology_paragraphs,
    }
}

/// Converts a live `ComparativeCreditReport` into an auditable archived `CreditPublication`.
pub fn build_comparative_publication(
    publication_id: String,
    report: &ComparativeCreditReport,
    author: &str,
    now_ms: u64,
) -> CreditPublication {
    let mut paragraphs = vec![
        PublicationParagraph {
            heading: "1. Comparative Executive Summary".to_string(),
            body: format!(
                "{} Published by {} under methodology {}.",
                report.executive_summary, author, report.methodology_version
            ),
            origin: EvidenceOrigin::DerivedIndicator,
        },
        PublicationParagraph {
            heading: "2. Cross-Provider Key Findings".to_string(),
            body: report.key_findings.join(" "),
            origin: EvidenceOrigin::DerivedIndicator,
        },
    ];

    for (idx, p) in report.methodology_paragraphs.iter().enumerate() {
        paragraphs.push(PublicationParagraph {
            heading: format!("{}. {}", idx + 3, p.heading),
            body: p.body.clone(),
            origin: p.origin,
        });
    }

    let key_metrics: Vec<EvidenceItem> = report
        .peers
        .iter()
        .take(12)
        .map(|peer| EvidenceItem {
            origin: EvidenceOrigin::DerivedIndicator,
            pillar: peer.strongest_pillar,
            label: format!("{} ({})", peer.display_name, peer.current_rating.as_str()),
            value: format!(
                "{:.1}% ship · {}ms p50 · {}x tail",
                peer.verified_ship_rate * 100.0,
                peer.p50_ms,
                peer.tail_ratio
                    .map(|r| format!("{r:.2}"))
                    .unwrap_or_else(|| "N/A".to_string())
            ),
            detail: peer.differentiating_driver.clone(),
            observed_at_ms: Some(now_ms),
        })
        .collect();

    let document_sha256 = sha256_hex(
        format!(
            "{}:{}:{}:{}",
            publication_id,
            report.report_id,
            report.peers.len(),
            now_ms
        )
        .as_bytes(),
    );

    CreditPublication {
        publication_id,
        kind: PublicationKind::ComparativeCreditAnalysis,
        provider_id: None,
        provider_display_name: None,
        title: format!("{} ({} Rated Peers)", report.title, report.peers.len()),
        subtitle: format!(
            "Cross-Provider Peer Credit Study · Author: {} · {}",
            author, report.methodology_version
        ),
        dateline: format_dateline(now_ms),
        published_at_ms: now_ms,
        methodology_version: report.methodology_version.clone(),
        authority: DecisionAuthority::RatingCommittee,
        rating_at_publication: None,
        previous_rating: None,
        outlook_at_publication: None,
        creditwatch_at_publication: None,
        related_action_id: None,
        related_case_id: None,
        summary: report.executive_summary.clone(),
        paragraphs,
        key_metrics,
        disclosures: vec![
            "Comparative Credit Analysis evaluates relative creditworthiness independently of Verified Token Cap (vTOK) and market sentiment.".to_string(),
            format!("Methodology Version: {}.", report.methodology_version),
        ],
        document_sha256,
    }
}
