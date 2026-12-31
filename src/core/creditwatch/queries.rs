// [LAYER: CORE]
//! Read-side query endpoints for `CreditWatchService`: overview, provider profiles,
//! publications, actions, cases, comparative reports, and surveillance triggers.

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use crate::core::creditwatch::methodology::{
    collect_unique_triggers, default_separation_note, AlgorithmicProviderAssessment,
};
use crate::core::creditwatch::publications::{
    build_comparative_credit_report, build_opinion_rationale_paragraphs,
};
use crate::core::creditwatch::service::{CachedOverview, CreditWatchService};
use crate::domain::{
    global_ranking_provider_factory, AgencyDistributionStats, ComparativeCreditReport,
    CreditPublication, CreditRating, CreditTransitionSummary, CreditWatchCase,
    CreditWatchCaseStatus, CreditWatchOverviewResponse, ProviderCreditOpinion,
    ProviderCreditProfileResponse, ProviderRatingState, ProviderRegistryEntry, RatingActionRecord,
    RatingActionType, RatingOutlook, StudioError, SurveillanceTrigger, CREDITWATCH_AGENCY_NAME,
    CREDITWATCH_METHODOLOGY_VERSION, CREDITWATCH_MOTTO, CREDITWATCH_SCHEMA_V1,
};

impl CreditWatchService {
    pub fn overview(&self) -> CreditWatchOverviewResponse {
        let sched = self.telemetry.schedule_metadata();
        let tmseq = self.telemetry.mutation_seq();
        let mseq = self.mutation_seq.load(Ordering::Acquire);
        {
            let guard = self.overview_cache.read();
            if let Some(ref hit) = *guard {
                if hit.telemetry_revision == sched.revision
                    && hit.telemetry_mutation_seq == tmseq
                    && hit.telemetry_turns == sched.observed_turns
                    && hit.telemetry_last_ingest_ms == sched.last_ingest_at_ms
                    && hit.mutation_seq == mseq
                {
                    return hit.overview.clone();
                }
            }
        }

        // Single-flight reconciliation gate prevents duplicate algorithmic actions under concurrency
        let _reconcile_guard = self
            .reconcile_lock
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let sched_after = self.telemetry.schedule_metadata();
        let tmseq_after = self.telemetry.mutation_seq();
        let mseq_after = self.mutation_seq.load(Ordering::Acquire);
        {
            let guard = self.overview_cache.read();
            if let Some(ref hit) = *guard {
                if hit.telemetry_revision == sched_after.revision
                    && hit.telemetry_mutation_seq == tmseq_after
                    && hit.telemetry_turns == sched_after.observed_turns
                    && hit.telemetry_last_ingest_ms == sched_after.last_ingest_at_ms
                    && hit.mutation_seq == mseq_after
                {
                    return hit.overview.clone();
                }
            }
        }

        let now_ms = Self::now_ms();
        let (evaluated, total_turns) = self.evaluate_all_providers(true);

        let all_cases = self.ledger.list_creditwatch_cases(None);
        let active_creditwatch: Vec<CreditWatchCase> = all_cases
            .iter()
            .filter(|c| c.status == CreditWatchCaseStatus::Active)
            .cloned()
            .collect();
        let resolved_creditwatch: Vec<CreditWatchCase> = all_cases
            .iter()
            .filter(|c| c.status == CreditWatchCaseStatus::Resolved)
            .cloned()
            .collect();

        let recent_actions = self.ledger.list_creditwatch_rating_actions(None, 120);
        let publications = self.ledger.list_creditwatch_publications(None, 120);
        let external_evidence = self.ledger.list_creditwatch_external_evidence(None);

        let mut ext_counts: HashMap<String, usize> = HashMap::new();
        for e in &external_evidence {
            if e.active {
                *ext_counts
                    .entry(e.provider_id.to_ascii_lowercase())
                    .or_insert(0) += 1;
            }
        }

        let assessments_only: Vec<AlgorithmicProviderAssessment> =
            evaluated.iter().map(|(a, _)| a.clone()).collect();
        let surveillance_triggers = collect_unique_triggers(&assessments_only);

        let mut rating_counts_map: HashMap<CreditRating, usize> = HashMap::new();
        for r in CreditRating::ALL_INCLUDING_NR {
            rating_counts_map.insert(r, 0);
        }

        let mut registry = Vec::with_capacity(evaluated.len());
        let mut rated_providers = 0usize;
        let mut ig_count = 0usize;
        let mut spec_count = 0usize;
        let mut default_count = 0usize;
        let mut nr_count = 0usize;
        let mut pos_outlook = 0usize;
        let mut neg_outlook = 0usize;

        for (a, st) in &evaluated {
            *rating_counts_map.entry(st.current_rating).or_insert(0) += 1;
            match st.current_rating {
                CreditRating::NR => nr_count += 1,
                CreditRating::D => {
                    rated_providers += 1;
                    default_count += 1;
                }
                r if r.is_investment_grade() => {
                    rated_providers += 1;
                    ig_count += 1;
                }
                _ => {
                    rated_providers += 1;
                    spec_count += 1;
                }
            }
            if st.outlook == RatingOutlook::Positive {
                pos_outlook += 1;
            } else if st.outlook == RatingOutlook::Negative {
                neg_outlook += 1;
            }

            registry.push(ProviderRegistryEntry {
                provider_id: a.provider.id.clone(),
                display_name: a.provider.display_name.clone(),
                monogram: a.provider.monogram.clone(),
                color_hex: a.provider.color_hex.clone(),
                tier: a.provider.tier,
                tier_label: a.provider.tier.display_label().to_string(),
                wire_protocol: a.provider.wire_protocol.as_str().to_string(),
                billing_hint: a.provider.billing_hint.clone(),
                is_local: a.provider.is_local,
                observed_live: a.telemetry.turns > 0,
                current_rating: st.current_rating,
                rating_classification: st.current_rating.classification().to_string(),
                grade_category: st.current_rating.grade_category().to_string(),
                status: st.status,
                outlook: st.outlook,
                creditwatch: st.creditwatch,
                authority: st.authority,
                committee_override: st.committee_override,
                algorithmic_indicated_rating: a.indicated_rating,
                evidence_sufficiency: a.sufficiency,
                observed_turns: a.telemetry.turns,
                active_models_count: a.telemetry.active_models_count,
                catalog_models_count: a.provider.models.len(),
                behavioral_notch_penalty: a.behavioral_penalty.deduplicated_notch_penalty,
                pillar_bands: a.pillars.iter().map(|p| (p.pillar, p.band)).collect(),
                transport_forensics: a.telemetry.to_transport_forensics(),
                external_evidence_count: *ext_counts
                    .get(&a.provider.id.to_ascii_lowercase())
                    .unwrap_or(&0),
                active_triggers_count: a.triggers.len(),
                last_action_type: st.last_action_type,
                last_decided_at_ms: st.last_decided_at_ms,
                headline_rationale: a.headline_rationale.clone(),
            });
        }

        let rating_counts: Vec<(String, usize)> = CreditRating::ALL_INCLUDING_NR
            .iter()
            .map(|r| {
                (
                    r.as_str().to_string(),
                    *rating_counts_map.get(r).unwrap_or(&0),
                )
            })
            .collect();

        let pair_refs: Vec<(&AlgorithmicProviderAssessment, &ProviderRatingState)> =
            evaluated.iter().map(|(a, s)| (a, s)).collect();
        let comparative = build_comparative_credit_report(&pair_refs, now_ms);
        let transitions = compute_transition_summary(&recent_actions);

        let stats = AgencyDistributionStats {
            total_providers: registry.len(),
            rated_providers,
            investment_grade_count: ig_count,
            speculative_grade_count: spec_count,
            default_count,
            not_rated_count: nr_count,
            active_creditwatch_count: active_creditwatch.len(),
            positive_outlook_count: pos_outlook,
            negative_outlook_count: neg_outlook,
            total_rating_actions: recent_actions.len(),
            total_publications: publications.len(),
            external_evidence_count: external_evidence.iter().filter(|e| e.active).count(),
            surveillance_triggers_count: surveillance_triggers.len(),
            rating_counts,
            transitions,
        };

        let response = CreditWatchOverviewResponse {
            schema: CREDITWATCH_SCHEMA_V1.to_string(),
            agency_name: CREDITWATCH_AGENCY_NAME.to_string(),
            motto: CREDITWATCH_MOTTO.to_string(),
            methodology_version: CREDITWATCH_METHODOLOGY_VERSION.to_string(),
            generated_at_ms: now_ms,
            observed_turns_total: total_turns,
            stats,
            registry,
            active_creditwatch,
            resolved_creditwatch,
            recent_actions,
            publications,
            surveillance_triggers,
            external_evidence,
            comparative,
            methodology: self.methodology(),
        };

        let final_sched = self.telemetry.schedule_metadata();
        let final_tmseq = self.telemetry.mutation_seq();
        let final_mseq = self.mutation_seq.load(Ordering::Acquire);
        *self.overview_cache.write() = Some(CachedOverview {
            telemetry_revision: final_sched.revision,
            telemetry_mutation_seq: final_tmseq,
            telemetry_turns: final_sched.observed_turns,
            telemetry_last_ingest_ms: final_sched.last_ingest_at_ms,
            mutation_seq: final_mseq,
            overview: response.clone(),
        });

        response
    }

    pub fn provider_profile(
        &self,
        raw_provider_id: &str,
    ) -> Result<ProviderCreditProfileResponse, StudioError> {
        let now_ms = Self::now_ms();
        let desc = self.resolve_provider_descriptor(raw_provider_id)?;
        let _reconcile_guard = self
            .reconcile_lock
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let (assessment, state, ext) = self.evaluate_single_provider(&desc, true, now_ms);

        let opinion = ProviderCreditOpinion {
            provider_id: desc.id.clone(),
            display_name: desc.display_name.clone(),
            monogram: desc.monogram.clone(),
            color_hex: desc.color_hex.clone(),
            tier: desc.tier,
            tier_label: desc.tier.display_label().to_string(),
            wire_protocol: desc.wire_protocol.as_str().to_string(),
            billing_hint: desc.billing_hint.clone(),
            is_local: desc.is_local,
            current_rating: state.current_rating,
            rating_classification: state.current_rating.classification().to_string(),
            grade_category: state.current_rating.grade_category().to_string(),
            rating_definition: state.current_rating.definition().to_string(),
            status: state.status,
            outlook: state.outlook,
            creditwatch: state.creditwatch,
            active_creditwatch_case_id: state.active_creditwatch_case_id.clone(),
            authority: state.authority,
            committee_override: state.committee_override,
            algorithmic_indicated_rating: assessment.indicated_rating,
            algorithmic_indicated_outlook: assessment.indicated_outlook,
            methodology_version: state.methodology_version.clone(),
            evidence_sufficiency: assessment.sufficiency,
            observation_window_start_ms: assessment.telemetry.window_start_ms,
            observation_window_end_ms: assessment.telemetry.window_end_ms,
            observed_turns: assessment.telemetry.turns,
            active_models_count: assessment.telemetry.active_models_count,
            catalog_models_count: desc.models.len(),
            distinct_time_buckets: assessment.telemetry.distinct_time_buckets,
            rating_rationale: build_opinion_rationale_paragraphs(&assessment, &state),
            principal_strengths: assessment.principal_strengths.clone(),
            principal_weaknesses: assessment.principal_weaknesses.clone(),
            key_credit_risks: assessment.key_credit_risks.clone(),
            upgrade_triggers: assessment.upgrade_triggers.clone(),
            downgrade_triggers: assessment.downgrade_triggers.clone(),
            analytical_assumptions: assessment.analytical_assumptions.clone(),
            evidence_limitations: assessment.evidence_limitations.clone(),
            pillars: assessment.pillars.clone(),
            behavioral_penalty: assessment.behavioral_penalty.clone(),
            transport_forensics: assessment.telemetry.to_transport_forensics(),
            structural_caps_applied: assessment.structural_caps_applied.clone(),
            separation: default_separation_note(),
            last_decided_at_ms: state.last_decided_at_ms,
            last_reviewed_at_ms: state.last_reviewed_at_ms,
            next_review_due_ms: state.next_review_due_ms,
        };

        let actions = self
            .ledger
            .list_creditwatch_rating_actions(Some(&desc.id), 100);
        let creditwatch_cases = self.ledger.list_creditwatch_cases(Some(&desc.id));
        let publications = self
            .ledger
            .list_creditwatch_publications(Some(&desc.id), 100);

        Ok(ProviderCreditProfileResponse {
            schema: CREDITWATCH_SCHEMA_V1.to_string(),
            generated_at_ms: now_ms,
            opinion,
            actions,
            creditwatch_cases,
            publications,
            external_evidence: ext,
            surveillance_triggers: assessment.triggers,
        })
    }

    pub fn list_actions(&self, provider_id: Option<&str>, limit: usize) -> Vec<RatingActionRecord> {
        let norm = provider_id.map(|p| global_ranking_provider_factory().normalize_provider_id(p));
        self.ledger
            .list_creditwatch_rating_actions(norm.as_deref(), limit)
    }

    pub fn list_cases(&self, provider_id: Option<&str>) -> Vec<CreditWatchCase> {
        let norm = provider_id.map(|p| global_ranking_provider_factory().normalize_provider_id(p));
        self.ledger.list_creditwatch_cases(norm.as_deref())
    }

    pub fn list_publications(
        &self,
        provider_id: Option<&str>,
        limit: usize,
    ) -> Vec<CreditPublication> {
        let norm = provider_id.map(|p| global_ranking_provider_factory().normalize_provider_id(p));
        self.ledger
            .list_creditwatch_publications(norm.as_deref(), limit)
    }

    pub fn get_publication(&self, publication_id: &str) -> Result<CreditPublication, StudioError> {
        self.ledger
            .get_creditwatch_publication(publication_id)
            .ok_or_else(|| {
                StudioError::NotFound(format!("publication '{publication_id}' not found"))
            })
    }

    pub fn comparative_report(&self) -> ComparativeCreditReport {
        self.overview().comparative
    }

    pub fn surveillance_triggers(&self) -> Vec<SurveillanceTrigger> {
        let overview = self.overview();
        overview.surveillance_triggers
    }
}

fn compute_transition_summary(actions: &[RatingActionRecord]) -> CreditTransitionSummary {
    let mut summary = CreditTransitionSummary::default();
    for act in actions {
        match act.action_type {
            RatingActionType::Assigned => summary.total_assignments += 1,
            RatingActionType::Affirmed => summary.total_affirmations += 1,
            RatingActionType::Upgraded => {
                summary.total_upgrades += 1;
                let delta = i32::from(act.new_rating.credit_rank())
                    - i32::from(act.previous_rating.credit_rank());
                summary.net_drift_notches += delta;
                if !act.previous_rating.is_investment_grade()
                    && act.previous_rating != CreditRating::NR
                    && act.new_rating.is_investment_grade()
                {
                    summary.rising_stars_count += 1;
                }
            }
            RatingActionType::Downgraded => {
                summary.total_downgrades += 1;
                let delta = i32::from(act.new_rating.credit_rank())
                    - i32::from(act.previous_rating.credit_rank());
                summary.net_drift_notches += delta;
                if act.previous_rating.is_investment_grade()
                    && !act.new_rating.is_investment_grade()
                {
                    summary.fallen_angels_count += 1;
                }
            }
            RatingActionType::Suspended => summary.total_suspensions += 1,
            RatingActionType::Withdrawn => summary.total_withdrawals += 1,
            RatingActionType::PlacedUnderReview
            | RatingActionType::ResolvedReview
            | RatingActionType::OutlookChanged => {}
        }
    }
    summary
}
