// [LAYER: CORE]
//! **MEOW/ACC CreditWatch** — Independent Provider Ratings Agency orchestrator.
//!
//! Coordinates six-pillar non-linear credit evaluation (`CW-METH-2026.1`),
//! Rating Committee actions, independent CreditWatch surveillance, external evidence
//! dockets, and auditable institutional publications.

pub mod methodology;
pub mod publications;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use chrono::Utc;
use uuid::Uuid;

use crate::core::creditwatch::methodology::{
    aggregate_provider_telemetry, build_methodology_spec, collect_unique_triggers,
    default_separation_note, evaluate_provider_credit, AlgorithmicProviderAssessment,
};
use crate::core::creditwatch::publications::{
    build_comparative_credit_report, build_comparative_publication, build_creditwatch_bulletin,
    build_opinion_rationale_paragraphs, build_periodic_credit_review_publication,
    build_rating_action_report,
};
use crate::core::telemetry_kernel::TelemetryKernel;
use crate::domain::{
    global_ranking_provider_factory, AgencyDistributionStats, CommitteeActionRequest,
    ComparativeCreditReport, CreditPublication, CreditRating, CreditTransitionSummary,
    CreditWatchCase, CreditWatchCaseStatus, CreditWatchDirection, CreditWatchOverviewResponse,
    DecisionAuthority, ExternalEvidenceRecord, IReleaseLedger, MethodologySpec, PillarId,
    PlaceCreditWatchRequest, ProviderCreditOpinion, ProviderCreditProfileResponse,
    ProviderRatingState, ProviderRegistryEntry, RankingProviderDescriptor, RatingActionRecord,
    RatingActionType, RatingOutlook, RatingStatus, ReleaseOverrideRequest,
    ResolveCreditWatchRequest, ResolveExternalEvidenceRequest, RunPeriodicReviewRequest,
    StudioError, SubmitExternalEvidenceRequest, SurveillanceTrigger, TelemetryEvent,
    CREDITWATCH_AGENCY_NAME, CREDITWATCH_METHODOLOGY_VERSION, CREDITWATCH_MOTTO,
    CREDITWATCH_SCHEMA_V1,
};
use crate::plumbing::{sha256_hex, SharedState};

const SEVEN_DAYS_MS: u64 = 7 * 24 * 3_600_000;
const MAX_RATIONALE_LEN: usize = 4_000;
const MAX_HEADLINE_LEN: usize = 240;
const MAX_TRIGGERS: usize = 20;

#[derive(Debug, Clone)]
struct CachedOverview {
    telemetry_revision: u64,
    telemetry_mutation_seq: u64,
    telemetry_turns: u64,
    telemetry_last_ingest_ms: Option<u64>,
    mutation_seq: u64,
    overview: CreditWatchOverviewResponse,
}

#[derive(Clone)]
pub struct CreditWatchService {
    ledger: Arc<dyn IReleaseLedger>,
    telemetry: TelemetryKernel,
    reconcile_lock: Arc<Mutex<()>>,
    mutation_seq: Arc<AtomicU64>,
    overview_cache: SharedState<Option<CachedOverview>>,
}

impl CreditWatchService {
    pub fn new(ledger: Arc<dyn IReleaseLedger>, telemetry: TelemetryKernel) -> Self {
        Self {
            ledger,
            telemetry,
            reconcile_lock: Arc::new(Mutex::new(())),
            mutation_seq: Arc::new(AtomicU64::new(1)),
            overview_cache: SharedState::new(None),
        }
    }

    fn bump_mutation_seq(&self) {
        self.mutation_seq.fetch_add(1, Ordering::AcqRel);
        *self.overview_cache.write() = None;
    }

    pub fn etag_seed(&self, route: &str) -> String {
        let sched = self.telemetry.schedule_metadata();
        let tmseq = self.telemetry.mutation_seq();
        let mseq = self.mutation_seq.load(Ordering::Acquire);
        format!(
            "{CREDITWATCH_SCHEMA_V1}:{route}:m{mseq}:tm{tmseq}:r{}:t{}:i{}",
            sched.revision,
            sched.observed_turns,
            sched.last_ingest_at_ms.unwrap_or(0)
        )
    }

    pub fn methodology(&self) -> MethodologySpec {
        build_methodology_spec()
    }

    fn now_ms() -> u64 {
        Utc::now().timestamp_millis().max(0) as u64
    }

    fn resolve_provider_descriptor(
        &self,
        raw_id: &str,
    ) -> Result<RankingProviderDescriptor, StudioError> {
        let factory = global_ranking_provider_factory();
        let norm = factory.normalize_provider_id(raw_id);
        factory
            .catalog()
            .into_iter()
            .find(|d| d.id.eq_ignore_ascii_case(&norm) || d.id.eq_ignore_ascii_case(raw_id.trim()))
            .filter(|d| d.id != "custom")
            .ok_or_else(|| {
                StudioError::NotFound(format!("unknown provider identifier: {}", raw_id.trim()))
            })
    }

    fn evaluate_all_providers(
        &self,
        auto_reconcile: bool,
    ) -> (
        Vec<(AlgorithmicProviderAssessment, ProviderRatingState)>,
        u64,
    ) {
        let now_ms = Self::now_ms();
        let factory = global_ranking_provider_factory();
        let all_events: Vec<TelemetryEvent> =
            self.telemetry.merged_events_since(None).unwrap_or_default();
        let total_turns = all_events.len() as u64;

        let mut events_by_provider: HashMap<String, Vec<&TelemetryEvent>> = HashMap::new();
        let mut failover_by_failed_primary: HashMap<String, Vec<&TelemetryEvent>> = HashMap::new();
        for ev in &all_events {
            let norm = factory.normalize_provider_id(&ev.provider);
            if ev.provider_credit.provider_failover_triggered {
                if let Some(ref raw_fp) = ev.provider_credit.failed_primary_provider {
                    let norm_fp = factory.normalize_provider_id(raw_fp);
                    if !norm_fp.is_empty() && !norm_fp.eq_ignore_ascii_case(&norm) {
                        failover_by_failed_primary
                            .entry(norm_fp)
                            .or_default()
                            .push(ev);
                    }
                }
            }
            events_by_provider.entry(norm).or_default().push(ev);
        }

        let all_ext = self.ledger.list_creditwatch_external_evidence(None);
        let mut ext_by_provider: HashMap<String, Vec<ExternalEvidenceRecord>> = HashMap::new();
        for item in all_ext {
            ext_by_provider
                .entry(item.provider_id.to_ascii_lowercase())
                .or_default()
                .push(item);
        }

        let stored_states: HashMap<String, ProviderRatingState> = self
            .ledger
            .list_creditwatch_provider_states()
            .into_iter()
            .map(|s| (s.provider_id.to_ascii_lowercase(), s))
            .collect();

        let catalog: Vec<RankingProviderDescriptor> = factory
            .catalog()
            .into_iter()
            .filter(|d| d.id != "custom")
            .collect();

        let mut results: Vec<(AlgorithmicProviderAssessment, ProviderRatingState)> =
            Vec::with_capacity(catalog.len());

        for desc in catalog {
            let pid_lower = desc.id.to_ascii_lowercase();
            let p_events = events_by_provider
                .get(&desc.id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let p_failover_attributed = failover_by_failed_primary
                .get(&desc.id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let p_ext = ext_by_provider
                .get(&pid_lower)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let existing = stored_states.get(&pid_lower).cloned();
            let existing_cw = existing
                .as_ref()
                .map(|s| s.creditwatch)
                .unwrap_or(CreditWatchDirection::None);

            let telemetry_ev =
                aggregate_provider_telemetry(&desc.id, p_events, p_failover_attributed);
            let assessment =
                evaluate_provider_credit(&desc, telemetry_ev, p_ext, existing_cw, now_ms);

            let state =
                self.reconcile_provider_state(&assessment, p_ext, existing, auto_reconcile, now_ms);
            results.push((assessment, state));
        }

        // Sort rated providers ahead of NR, by credit rank descending then observed turns descending
        results.sort_by(|(a, sa), (b, sb)| {
            let ra = sa.current_rating != CreditRating::NR;
            let rb = sb.current_rating != CreditRating::NR;
            rb.cmp(&ra)
                .then(
                    sb.current_rating
                        .credit_rank()
                        .cmp(&sa.current_rating.credit_rank()),
                )
                .then(b.telemetry.turns.cmp(&a.telemetry.turns))
                .then(a.provider.display_name.cmp(&b.provider.display_name))
        });

        (results, total_turns)
    }

    fn reconcile_provider_state(
        &self,
        assessment: &AlgorithmicProviderAssessment,
        ext_evidence: &[ExternalEvidenceRecord],
        existing: Option<ProviderRatingState>,
        auto_reconcile: bool,
        now_ms: u64,
    ) -> ProviderRatingState {
        match existing {
            Some(mut state) => {
                // Respect Rating Committee overrides, Suspensions, and Withdrawals — never silently overwrite
                if state.committee_override
                    || matches!(
                        state.status,
                        RatingStatus::Suspended | RatingStatus::Withdrawn
                    )
                {
                    return state;
                }

                // Algorithmic surveillance reconciliation if indicated rating shifted
                if auto_reconcile && assessment.indicated_rating != state.current_rating {
                    let prev_rating = state.current_rating;
                    let prev_outlook = state.outlook;
                    let new_rating = assessment.indicated_rating;
                    let new_outlook = assessment.indicated_outlook;

                    let action_type =
                        if prev_rating == CreditRating::NR && new_rating != CreditRating::NR {
                            RatingActionType::Assigned
                        } else if new_rating == CreditRating::NR {
                            RatingActionType::Withdrawn
                        } else if new_rating.credit_rank() > prev_rating.credit_rank() {
                            RatingActionType::Upgraded
                        } else {
                            RatingActionType::Downgraded
                        };

                    let rationale = format!(
                        "Automated surveillance reconciliation detected a structural shift under {} across {} observed turns (verified ship rate {:.1}%, tail ratio {}, deduplicated behavioral penalty -{} notch(es)).",
                        CREDITWATCH_METHODOLOGY_VERSION,
                        assessment.telemetry.turns,
                        assessment.telemetry.verified_ship_rate * 100.0,
                        assessment
                            .telemetry
                            .tail_ratio
                            .map(|r| format!("{r:.2}x"))
                            .unwrap_or_else(|| "N/A".to_string()),
                        assessment.behavioral_penalty.deduplicated_notch_penalty
                    );

                    if let Ok((_, _, updated)) = self.record_rating_action_internal(
                        assessment,
                        ext_evidence,
                        &state,
                        action_type,
                        DecisionAuthority::AlgorithmicSurveillance,
                        "MEOW/ACC Quantitative Credit Engine (Automated)",
                        prev_rating,
                        new_rating,
                        prev_outlook,
                        new_outlook,
                        state.creditwatch,
                        false,
                        &rationale,
                        vec!["Algorithmic surveillance telemetry reconciliation".to_string()],
                        None,
                        now_ms,
                    ) {
                        return updated;
                    }
                } else if auto_reconcile && state.outlook != assessment.indicated_outlook {
                    state.outlook = assessment.indicated_outlook;
                    state.observed_turns_at_decision = assessment.telemetry.turns;
                    state.evidence_sufficiency = assessment.sufficiency;
                    state.last_reviewed_at_ms = now_ms;
                    let _ = self.ledger.save_creditwatch_provider_state(state.clone());
                }

                state
            }
            None => {
                let default_state = ProviderRatingState {
                    provider_id: assessment.provider.id.clone(),
                    current_rating: CreditRating::NR,
                    status: RatingStatus::NotRated,
                    outlook: RatingOutlook::NotMeaningful,
                    creditwatch: CreditWatchDirection::None,
                    active_creditwatch_case_id: None,
                    authority: DecisionAuthority::AlgorithmicSurveillance,
                    committee_override: false,
                    methodology_version: CREDITWATCH_METHODOLOGY_VERSION.to_string(),
                    last_action_id: None,
                    last_action_type: None,
                    last_decided_at_ms: now_ms,
                    last_reviewed_at_ms: now_ms,
                    next_review_due_ms: now_ms.saturating_add(SEVEN_DAYS_MS),
                    observation_window_start_ms: assessment.telemetry.window_start_ms,
                    observation_window_end_ms: assessment.telemetry.window_end_ms,
                    observed_turns_at_decision: assessment.telemetry.turns,
                    evidence_sufficiency: assessment.sufficiency,
                    analyst_notes: None,
                };

                // Automatically assign initial rating via Algorithmic Engine when sufficient evidence exists
                if auto_reconcile && assessment.indicated_rating != CreditRating::NR {
                    let rationale = format!(
                        "Initial algorithmic credit rating assigned after {} crossed the minimum evidence sufficiency threshold with {} verified HEAV3NS-MICRO turn(s) across {} chronological bucket(s).",
                        assessment.provider.display_name,
                        assessment.telemetry.turns,
                        assessment.telemetry.distinct_time_buckets
                    );
                    if let Ok((_, _, assigned)) = self.record_rating_action_internal(
                        assessment,
                        ext_evidence,
                        &default_state,
                        RatingActionType::Assigned,
                        DecisionAuthority::AlgorithmicSurveillance,
                        "MEOW/ACC Quantitative Credit Engine (Automated)",
                        CreditRating::NR,
                        assessment.indicated_rating,
                        RatingOutlook::NotMeaningful,
                        assessment.indicated_outlook,
                        CreditWatchDirection::None,
                        false,
                        &rationale,
                        vec![
                            "Initial evidence sufficiency threshold satisfied (>= 5 turns)"
                                .to_string(),
                        ],
                        None,
                        now_ms,
                    ) {
                        return assigned;
                    }
                }

                default_state
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn record_rating_action_internal(
        &self,
        assessment: &AlgorithmicProviderAssessment,
        ext_evidence: &[ExternalEvidenceRecord],
        prior_state: &ProviderRatingState,
        action_type: RatingActionType,
        authority: DecisionAuthority,
        committee_chair: &str,
        previous_rating: CreditRating,
        new_rating: CreditRating,
        previous_outlook: RatingOutlook,
        new_outlook: RatingOutlook,
        creditwatch_direction: CreditWatchDirection,
        committee_override: bool,
        rationale: &str,
        triggering_events: Vec<String>,
        analyst_notes: Option<String>,
        now_ms: u64,
    ) -> Result<(RatingActionRecord, CreditPublication, ProviderRatingState), StudioError> {
        let action_id = format!("cwa-{}", Uuid::new_v4().simple());
        let publication_id = format!("cwp-{}", Uuid::new_v4().simple());

        let supporting_evidence = assessment
            .pillars
            .iter()
            .flat_map(|p| p.evidence.iter().cloned())
            .collect::<Vec<_>>();

        let digest_seed = format!(
            "{}:{}:{}:{}:{}:{}:{}:{}",
            action_id,
            assessment.provider.id,
            action_type.label(),
            previous_rating.as_str(),
            new_rating.as_str(),
            new_outlook.label(),
            assessment.telemetry.turns,
            now_ms
        );
        let record_sha256 = sha256_hex(digest_seed.as_bytes());

        let confidence_assessment = format!(
            "{} ({} observed turns across {} chronological bucket(s); {} active external evidence filings).",
            assessment.sufficiency.label(),
            assessment.telemetry.turns,
            assessment.telemetry.distinct_time_buckets,
            ext_evidence.iter().filter(|e| e.active).count()
        );

        let action = RatingActionRecord {
            action_id: action_id.clone(),
            provider_id: assessment.provider.id.clone(),
            provider_display_name: assessment.provider.display_name.clone(),
            action_type,
            authority,
            committee_chair: committee_chair.to_string(),
            methodology_version: CREDITWATCH_METHODOLOGY_VERSION.to_string(),
            previous_rating,
            new_rating,
            previous_outlook,
            new_outlook,
            creditwatch_direction,
            analytical_rationale: rationale.to_string(),
            supporting_evidence,
            triggering_events,
            observation_window_start_ms: assessment.telemetry.window_start_ms,
            observation_window_end_ms: assessment.telemetry.window_end_ms,
            observed_turns: assessment.telemetry.turns,
            evidence_sufficiency: assessment.sufficiency,
            confidence_assessment,
            decided_at_ms: now_ms,
            publication_id: publication_id.clone(),
            record_sha256,
        };

        let publication = build_rating_action_report(
            publication_id,
            &action,
            assessment,
            ext_evidence,
            rationale,
        );

        let status = match action_type {
            RatingActionType::Suspended => RatingStatus::Suspended,
            RatingActionType::Withdrawn => RatingStatus::Withdrawn,
            _ if new_rating == CreditRating::NR => RatingStatus::NotRated,
            _ => RatingStatus::Active,
        };

        let next_state = ProviderRatingState {
            provider_id: assessment.provider.id.clone(),
            current_rating: new_rating,
            status,
            outlook: new_outlook,
            creditwatch: creditwatch_direction,
            active_creditwatch_case_id: prior_state.active_creditwatch_case_id.clone(),
            authority,
            committee_override,
            methodology_version: CREDITWATCH_METHODOLOGY_VERSION.to_string(),
            last_action_id: Some(action_id),
            last_action_type: Some(action_type),
            last_decided_at_ms: now_ms,
            last_reviewed_at_ms: now_ms,
            next_review_due_ms: now_ms.saturating_add(SEVEN_DAYS_MS),
            observation_window_start_ms: assessment.telemetry.window_start_ms,
            observation_window_end_ms: assessment.telemetry.window_end_ms,
            observed_turns_at_decision: assessment.telemetry.turns,
            evidence_sufficiency: assessment.sufficiency,
            analyst_notes: analyst_notes.or_else(|| prior_state.analyst_notes.clone()),
        };

        self.ledger.save_creditwatch_rating_action(action.clone())?;
        self.ledger
            .save_creditwatch_publication(publication.clone())?;
        self.ledger
            .save_creditwatch_provider_state(next_state.clone())?;
        self.bump_mutation_seq();

        Ok((action, publication, next_state))
    }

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

    fn evaluate_single_provider(
        &self,
        desc: &RankingProviderDescriptor,
        auto_reconcile: bool,
        now_ms: u64,
    ) -> (
        AlgorithmicProviderAssessment,
        ProviderRatingState,
        Vec<ExternalEvidenceRecord>,
    ) {
        let factory = global_ranking_provider_factory();
        let all_events = self.telemetry.merged_events_since(None).unwrap_or_default();
        let p_events: Vec<&TelemetryEvent> = all_events
            .iter()
            .filter(|ev| {
                factory
                    .normalize_provider_id(&ev.provider)
                    .eq_ignore_ascii_case(&desc.id)
            })
            .collect();
        let p_failover_attributed: Vec<&TelemetryEvent> = all_events
            .iter()
            .filter(|ev| {
                ev.provider_credit.provider_failover_triggered
                    && ev
                        .provider_credit
                        .failed_primary_provider
                        .as_deref()
                        .is_some_and(|fp| {
                            let norm_fp = factory.normalize_provider_id(fp);
                            let norm_ev = factory.normalize_provider_id(&ev.provider);
                            norm_fp.eq_ignore_ascii_case(&desc.id)
                                && !norm_ev.eq_ignore_ascii_case(&desc.id)
                        })
            })
            .collect();
        let ext = self
            .ledger
            .list_creditwatch_external_evidence(Some(&desc.id));
        let existing = self.ledger.get_creditwatch_provider_state(&desc.id);
        let existing_cw = existing
            .as_ref()
            .map(|s| s.creditwatch)
            .unwrap_or(CreditWatchDirection::None);

        let telemetry_ev =
            aggregate_provider_telemetry(&desc.id, &p_events, &p_failover_attributed);
        let assessment = evaluate_provider_credit(desc, telemetry_ev, &ext, existing_cw, now_ms);
        let state =
            self.reconcile_provider_state(&assessment, &ext, existing, auto_reconcile, now_ms);
        (assessment, state, ext)
    }

    pub fn convene_committee_action(
        &self,
        req: CommitteeActionRequest,
    ) -> Result<(RatingActionRecord, CreditPublication, ProviderRatingState), StudioError> {
        let now_ms = Self::now_ms();
        let desc = self.resolve_provider_descriptor(&req.provider_id)?;
        let action_type = RatingActionType::parse_code(&req.action_type).ok_or_else(|| {
            StudioError::BadRequest(format!(
                "invalid action_type '{}'; expected assigned|affirmed|upgraded|downgraded|outlook_changed|suspended|withdrawn",
                req.action_type
            ))
        })?;
        if matches!(
            action_type,
            RatingActionType::PlacedUnderReview | RatingActionType::ResolvedReview
        ) {
            return Err(StudioError::BadRequest(
                "use CreditWatch endpoints to place or resolve CreditWatch reviews independently of rating actions"
                    .to_string(),
            ));
        }

        let rationale = req.rationale.trim();
        if rationale.len() < 12 || rationale.len() > MAX_RATIONALE_LEN {
            return Err(StudioError::BadRequest(format!(
                "analytical rationale must be between 12 and {MAX_RATIONALE_LEN} characters"
            )));
        }
        if req.triggering_events.len() > MAX_TRIGGERS {
            return Err(StudioError::BadRequest(format!(
                "triggering_events may contain at most {MAX_TRIGGERS} entries"
            )));
        }

        let (assessment, prior_state, ext) = self.evaluate_single_provider(&desc, false, now_ms);
        let prev_rating = prior_state.current_rating;
        let prev_outlook = prior_state.outlook;

        let new_rating = match action_type {
            RatingActionType::Affirmed | RatingActionType::OutlookChanged => {
                if prev_rating == CreditRating::NR {
                    return Err(StudioError::BadRequest(
                        "cannot affirm or revise outlook on an unrated (NR) provider; issue an Assigned action first"
                            .to_string(),
                    ));
                }
                prev_rating
            }
            RatingActionType::Withdrawn => CreditRating::NR,
            RatingActionType::Suspended => {
                if prev_rating == CreditRating::NR {
                    return Err(StudioError::BadRequest(
                        "cannot suspend an unrated (NR) provider".to_string(),
                    ));
                }
                if let Some(ref r) = req.new_rating {
                    CreditRating::parse_code(r).ok_or_else(|| {
                        StudioError::BadRequest(format!("invalid rating code '{r}'"))
                    })?
                } else {
                    prev_rating
                }
            }
            RatingActionType::Assigned => {
                let raw = req.new_rating.as_deref().ok_or_else(|| {
                    StudioError::BadRequest(
                        "new_rating is required for Assigned action".to_string(),
                    )
                })?;
                let parsed = CreditRating::parse_code(raw).ok_or_else(|| {
                    StudioError::BadRequest(format!("invalid rating code '{raw}'"))
                })?;
                if parsed == CreditRating::NR {
                    return Err(StudioError::BadRequest(
                        "cannot assign NR; use Withdrawn to remove an active rating".to_string(),
                    ));
                }
                parsed
            }
            RatingActionType::Upgraded => {
                if prev_rating == CreditRating::NR {
                    return Err(StudioError::BadRequest(
                        "cannot upgrade an unrated (NR) provider; assign an initial rating first"
                            .to_string(),
                    ));
                }
                let raw = req.new_rating.as_deref().ok_or_else(|| {
                    StudioError::BadRequest(
                        "new_rating is required for Upgraded action".to_string(),
                    )
                })?;
                let parsed = CreditRating::parse_code(raw).ok_or_else(|| {
                    StudioError::BadRequest(format!("invalid rating code '{raw}'"))
                })?;
                if parsed.credit_rank() <= prev_rating.credit_rank() {
                    return Err(StudioError::BadRequest(format!(
                        "upgrade target '{}' must rank strictly higher than current rating '{}'",
                        parsed.as_str(),
                        prev_rating.as_str()
                    )));
                }
                parsed
            }
            RatingActionType::Downgraded => {
                if prev_rating == CreditRating::NR {
                    return Err(StudioError::BadRequest(
                        "cannot downgrade an unrated (NR) provider; assign an initial rating first"
                            .to_string(),
                    ));
                }
                let raw = req.new_rating.as_deref().ok_or_else(|| {
                    StudioError::BadRequest(
                        "new_rating is required for Downgraded action".to_string(),
                    )
                })?;
                let parsed = CreditRating::parse_code(raw).ok_or_else(|| {
                    StudioError::BadRequest(format!("invalid rating code '{raw}'"))
                })?;
                if parsed == CreditRating::NR || parsed.credit_rank() >= prev_rating.credit_rank() {
                    return Err(StudioError::BadRequest(format!(
                        "downgrade target '{}' must rank strictly lower than current rating '{}'",
                        parsed.as_str(),
                        prev_rating.as_str()
                    )));
                }
                parsed
            }
            RatingActionType::PlacedUnderReview | RatingActionType::ResolvedReview => {
                unreachable!()
            }
        };

        let new_outlook = if matches!(
            action_type,
            RatingActionType::Withdrawn | RatingActionType::Suspended
        ) || matches!(new_rating, CreditRating::NR | CreditRating::D)
        {
            RatingOutlook::NotMeaningful
        } else if let Some(ref raw_o) = req.new_outlook {
            RatingOutlook::parse_code(raw_o).ok_or_else(|| {
                StudioError::BadRequest(format!(
                    "invalid outlook '{raw_o}'; expected positive|stable|negative|not_meaningful"
                ))
            })?
        } else if prev_outlook == RatingOutlook::NotMeaningful {
            RatingOutlook::Stable
        } else {
            prev_outlook
        };

        let chair = req
            .committee_chair
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Chief Cat Economist — Sovereign Rating Committee");

        let triggers = if req.triggering_events.is_empty() {
            vec![format!(
                "Formal Rating Committee deliberation ({})",
                action_type.label()
            )]
        } else {
            req.triggering_events
        };

        self.record_rating_action_internal(
            &assessment,
            &ext,
            &prior_state,
            action_type,
            DecisionAuthority::RatingCommittee,
            chair,
            prev_rating,
            new_rating,
            prev_outlook,
            new_outlook,
            prior_state.creditwatch,
            true,
            rationale,
            triggers,
            req.analyst_notes,
            now_ms,
        )
    }

    /// Places a provider on CreditWatch Positive, Negative, or Developing WITHOUT mutating its rating.
    pub fn place_on_creditwatch(
        &self,
        req: PlaceCreditWatchRequest,
    ) -> Result<(CreditWatchCase, CreditPublication, ProviderRatingState), StudioError> {
        let now_ms = Self::now_ms();
        let desc = self.resolve_provider_descriptor(&req.provider_id)?;
        let direction = CreditWatchDirection::parse_code(&req.direction).ok_or_else(|| {
            StudioError::BadRequest(format!(
                "invalid CreditWatch direction '{}'; expected positive|negative|developing",
                req.direction
            ))
        })?;
        if direction == CreditWatchDirection::None {
            return Err(StudioError::BadRequest(
                "CreditWatch placement requires direction positive, negative, or developing"
                    .to_string(),
            ));
        }
        let basis = req.analytical_basis.trim();
        if basis.len() < 10 {
            return Err(StudioError::BadRequest(
                "analytical_basis must be at least 10 characters".to_string(),
            ));
        }

        let (assessment, mut state, _) = self.evaluate_single_provider(&desc, true, now_ms);

        // Close any prior active case cleanly if re-designated
        if let Some(prev_case_id) = state.active_creditwatch_case_id.clone() {
            if let Some(mut prev_case) = self.ledger.get_creditwatch_case(&prev_case_id) {
                if prev_case.status == CreditWatchCaseStatus::Active {
                    prev_case.status = CreditWatchCaseStatus::Resolved;
                    prev_case.resolved_at_ms = Some(now_ms);
                    prev_case.resolution_summary = Some(format!(
                        "Superseded by new {} placement.",
                        direction.label()
                    ));
                    let _ = self.ledger.save_creditwatch_case(prev_case);
                }
            }
        }

        let case_id = format!("cw-case-{}", Uuid::new_v4().simple());
        let bulletin_id = format!("cwb-{}", Uuid::new_v4().simple());
        let authority = if req
            .initiated_by
            .as_deref()
            .is_some_and(|s| s.to_ascii_lowercase().contains("algorithmic"))
        {
            DecisionAuthority::AlgorithmicSurveillance
        } else {
            DecisionAuthority::RatingCommittee
        };

        let triggers = if req.trigger_events.is_empty() {
            vec![format!("Surveillance desk initiated {}", direction.label())]
        } else {
            req.trigger_events
        };

        let case = CreditWatchCase {
            case_id: case_id.clone(),
            provider_id: desc.id.clone(),
            provider_display_name: desc.display_name.clone(),
            rating_at_placement: state.current_rating,
            direction,
            status: CreditWatchCaseStatus::Active,
            authority,
            placed_at_ms: now_ms,
            resolved_at_ms: None,
            expected_resolution_window: req
                .expected_resolution_window
                .unwrap_or_else(|| "14–30 days".to_string()),
            trigger_events: triggers,
            analytical_basis: basis.to_string(),
            monitoring_criteria: req.monitoring_criteria,
            placement_bulletin_id: bulletin_id.clone(),
            resolution_bulletin_id: None,
            resolution_action_id: None,
            resolution_summary: None,
        };

        let bulletin = build_creditwatch_bulletin(bulletin_id, &case, &assessment, false, now_ms);

        // CreditWatch MUST NOT mutate state.current_rating
        state.creditwatch = direction;
        state.active_creditwatch_case_id = Some(case_id);
        state.last_reviewed_at_ms = now_ms;

        self.ledger.save_creditwatch_case(case.clone())?;
        self.ledger.save_creditwatch_publication(bulletin.clone())?;
        self.ledger.save_creditwatch_provider_state(state.clone())?;
        self.bump_mutation_seq();

        Ok((case, bulletin, state))
    }

    pub fn resolve_creditwatch(
        &self,
        case_id: &str,
        req: ResolveCreditWatchRequest,
    ) -> Result<
        (
            CreditWatchCase,
            CreditPublication,
            Option<RatingActionRecord>,
        ),
        StudioError,
    > {
        let now_ms = Self::now_ms();
        let mut case = self.ledger.get_creditwatch_case(case_id).ok_or_else(|| {
            StudioError::NotFound(format!("CreditWatch case '{case_id}' not found"))
        })?;
        if case.status == CreditWatchCaseStatus::Resolved {
            return Err(StudioError::Conflict(format!(
                "CreditWatch case '{case_id}' is already resolved"
            )));
        }
        let summary = req.resolution_summary.trim();
        if summary.len() < 10 {
            return Err(StudioError::BadRequest(
                "resolution_summary must be at least 10 characters".to_string(),
            ));
        }

        let desc = self.resolve_provider_descriptor(&case.provider_id)?;
        let (assessment, mut state, _) = self.evaluate_single_provider(&desc, false, now_ms);

        // Clear CreditWatch first so any linked Rating Action sees cleared surveillance status
        state.creditwatch = CreditWatchDirection::None;
        state.active_creditwatch_case_id = None;
        state.last_reviewed_at_ms = now_ms;
        self.ledger.save_creditwatch_provider_state(state)?;

        let mut linked_action: Option<RatingActionRecord> = None;
        if let Some(action_str) = req
            .resulting_action_type
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("none"))
        {
            let (action_rec, _, _) = self.convene_committee_action(CommitteeActionRequest {
                provider_id: desc.id.clone(),
                action_type: action_str.to_string(),
                new_rating: req.resulting_rating.clone(),
                new_outlook: req.resulting_outlook.clone(),
                committee_chair: req.committee_chair.clone(),
                rationale: summary.to_string(),
                triggering_events: vec![format!("Resolution of CreditWatch case {}", case.case_id)],
                analyst_notes: None,
            })?;
            case.resolution_action_id = Some(action_rec.action_id.clone());
            linked_action = Some(action_rec);
        }

        let res_bulletin_id = format!("cwb-{}", Uuid::new_v4().simple());
        case.status = CreditWatchCaseStatus::Resolved;
        case.resolved_at_ms = Some(now_ms);
        case.resolution_summary = Some(summary.to_string());
        case.resolution_bulletin_id = Some(res_bulletin_id.clone());

        let bulletin =
            build_creditwatch_bulletin(res_bulletin_id, &case, &assessment, true, now_ms);

        self.ledger.save_creditwatch_case(case.clone())?;
        self.ledger.save_creditwatch_publication(bulletin.clone())?;
        self.bump_mutation_seq();

        Ok((case, bulletin, linked_action))
    }

    pub fn submit_external_evidence(
        &self,
        req: SubmitExternalEvidenceRequest,
    ) -> Result<ExternalEvidenceRecord, StudioError> {
        let now_ms = Self::now_ms();
        let desc = self.resolve_provider_descriptor(&req.provider_id)?;
        let pillar = PillarId::parse_code(&req.pillar).ok_or_else(|| {
            StudioError::BadRequest(format!(
                "invalid pillar '{}'; expected operational_reliability|execution_consistency|infrastructure_resilience|commercial_integrity|platform_governance|behavioral_risk",
                req.pillar
            ))
        })?;
        let headline = req.headline.trim();
        let detail = req.detail.trim();
        let category = req.category.trim();
        if category.is_empty() || category.len() > 80 {
            return Err(StudioError::BadRequest(
                "external evidence requires a non-empty category (<= 80 chars)".to_string(),
            ));
        }
        if headline.len() < 6 || headline.len() > MAX_HEADLINE_LEN {
            return Err(StudioError::BadRequest(format!(
                "external evidence headline must be 6..={MAX_HEADLINE_LEN} characters"
            )));
        }
        if detail.len() < 10 || detail.len() > MAX_RATIONALE_LEN {
            return Err(StudioError::BadRequest(format!(
                "external evidence detail must be 10..={MAX_RATIONALE_LEN} characters"
            )));
        }
        let severity = match req.severity.trim().to_ascii_lowercase().as_str() {
            "critical" | "high" | "medium" | "low" => req.severity.trim().to_ascii_lowercase(),
            other => {
                return Err(StudioError::BadRequest(format!(
                    "invalid severity '{other}'; expected low|medium|high|critical"
                )))
            }
        };

        let item = ExternalEvidenceRecord {
            evidence_id: format!("cwe-{}", Uuid::new_v4().simple()),
            provider_id: desc.id,
            pillar,
            category: category.to_string(),
            severity,
            headline: headline.to_string(),
            detail: detail.to_string(),
            source_reference: req
                .source_reference
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Analyst Desk Docket Verification")
                .to_string(),
            submitted_by: req
                .submitted_by
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("CreditWatch Surveillance Analyst")
                .to_string(),
            observed_at_ms: now_ms,
            recorded_at_ms: now_ms,
            active: true,
            resolved_at_ms: None,
            resolution_note: None,
        };

        self.ledger
            .save_creditwatch_external_evidence(item.clone())?;
        self.bump_mutation_seq();
        Ok(item)
    }

    /// Marks an external evidence filing remediated/inactive while preserving the immutable audit trail.
    pub fn resolve_external_evidence(
        &self,
        evidence_id: &str,
        req: ResolveExternalEvidenceRequest,
    ) -> Result<ExternalEvidenceRecord, StudioError> {
        let note = req.resolution_note.trim();
        if note.len() < 8 || note.len() > MAX_RATIONALE_LEN {
            return Err(StudioError::BadRequest(format!(
                "resolution_note must be between 8 and {MAX_RATIONALE_LEN} characters"
            )));
        }
        let now_ms = Self::now_ms();
        let full_note = match req
            .resolved_by
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(by) => format!("{note} (Verified by {by})"),
            None => note.to_string(),
        };
        let updated = self
            .ledger
            .resolve_creditwatch_external_evidence(evidence_id, full_note, now_ms)?
            .ok_or_else(|| {
                StudioError::NotFound(format!("external evidence '{evidence_id}' not found"))
            })?;
        self.bump_mutation_seq();
        Ok(updated)
    }

    /// Formally returns a committee-overridden provider to algorithmic surveillance governance.
    pub fn release_committee_override(
        &self,
        req: ReleaseOverrideRequest,
    ) -> Result<(RatingActionRecord, CreditPublication, ProviderRatingState), StudioError> {
        let now_ms = Self::now_ms();
        let desc = self.resolve_provider_descriptor(&req.provider_id)?;
        let _reconcile_guard = self
            .reconcile_lock
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let (assessment, prior_state, ext) = self.evaluate_single_provider(&desc, false, now_ms);

        let prev_rating = prior_state.current_rating;
        let next_rating = assessment.indicated_rating;
        let next_outlook = assessment.indicated_outlook;
        let action_type = if next_rating == CreditRating::NR {
            RatingActionType::Withdrawn
        } else if prev_rating == CreditRating::NR {
            RatingActionType::Assigned
        } else if next_rating.credit_rank() > prev_rating.credit_rank() {
            RatingActionType::Upgraded
        } else if next_rating.credit_rank() < prev_rating.credit_rank() {
            RatingActionType::Downgraded
        } else {
            RatingActionType::Affirmed
        };

        let chair = req
            .committee_chair
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("MEOW/ACC CreditWatch Rating Committee");
        let rationale = req
            .rationale
            .as_deref()
            .map(str::trim)
            .filter(|s| s.len() >= 10)
            .unwrap_or("Committee formally released manual override and realigned standing rating with CW-METH-2026.1 algorithmic surveillance.");

        self.record_rating_action_internal(
            &assessment,
            &ext,
            &prior_state,
            action_type,
            DecisionAuthority::AlgorithmicSurveillance,
            chair,
            prev_rating,
            next_rating,
            prior_state.outlook,
            next_outlook,
            prior_state.creditwatch,
            false,
            rationale,
            vec!["Committee override released; algorithmic surveillance restored".to_string()],
            None,
            now_ms,
        )
    }

    /// Publishes an auditable, SHA-256-sealed Comparative Credit Analysis into the wire archive.
    pub fn publish_comparative_analysis(
        &self,
        author: Option<&str>,
    ) -> Result<CreditPublication, StudioError> {
        let now_ms = Self::now_ms();
        let report = self.comparative_report();
        let author_name = author
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("MEOW/ACC Comparative Credit Research Desk");
        let pub_id = format!("cwc-{}", Uuid::new_v4().simple());
        let publication = build_comparative_publication(pub_id, &report, author_name, now_ms);
        self.ledger
            .save_creditwatch_publication(publication.clone())?;
        self.bump_mutation_seq();
        Ok(publication)
    }

    pub fn run_periodic_review(
        &self,
        req: RunPeriodicReviewRequest,
    ) -> Result<(CreditPublication, usize), StudioError> {
        let now_ms = Self::now_ms();
        let reviewer = req
            .reviewer
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("MEOW/ACC Surveillance Desk");
        let apply = req.apply_algorithmic_actions.unwrap_or(true);
        let prior_actions_count = self.ledger.list_creditwatch_rating_actions(None, 500).len();

        let publication_id = format!("cwr-{}", Uuid::new_v4().simple());

        let (publication, new_actions_count) = if let Some(ref raw_pid) = req.provider_id {
            let desc = self.resolve_provider_descriptor(raw_pid)?;
            let (assessment, state, _) = self.evaluate_single_provider(&desc, apply, now_ms);
            let after_count = self.ledger.list_creditwatch_rating_actions(None, 500).len();
            let delta = after_count.saturating_sub(prior_actions_count);
            let rated = usize::from(state.current_rating != CreditRating::NR);
            let nr = 1usize.saturating_sub(rated);
            let pub_doc = build_periodic_credit_review_publication(
                publication_id,
                reviewer,
                Some(&assessment),
                rated,
                nr,
                delta,
                assessment.triggers.len(),
                now_ms,
            );
            (pub_doc, delta)
        } else {
            let (evaluated, _) = self.evaluate_all_providers(apply);
            let after_count = self.ledger.list_creditwatch_rating_actions(None, 500).len();
            let delta = after_count.saturating_sub(prior_actions_count);
            let rated = evaluated
                .iter()
                .filter(|(_, st)| st.current_rating != CreditRating::NR)
                .count();
            let nr = evaluated.len().saturating_sub(rated);
            let assessments_only: Vec<AlgorithmicProviderAssessment> =
                evaluated.iter().map(|(a, _)| a.clone()).collect();
            let triggers = collect_unique_triggers(&assessments_only);
            let pub_doc = build_periodic_credit_review_publication(
                publication_id,
                reviewer,
                None,
                rated,
                nr,
                delta,
                triggers.len(),
                now_ms,
            );
            (pub_doc, delta)
        };

        self.ledger
            .save_creditwatch_publication(publication.clone())?;
        self.bump_mutation_seq();
        Ok((publication, new_actions_count))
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
