// [LAYER: CORE]
//! Core `CreditWatchService` state, evaluation orchestration, and algorithmic reconciliation.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use chrono::Utc;
use uuid::Uuid;

use crate::core::creditwatch::methodology::{
    aggregate_provider_telemetry, build_methodology_spec, evaluate_provider_credit,
    AlgorithmicProviderAssessment,
};
use crate::core::creditwatch::publications::build_rating_action_report;
use crate::core::telemetry::kernel::TelemetryKernel;
use crate::domain::{
    global_ranking_provider_factory, CreditPublication, CreditRating, CreditWatchDirection,
    DecisionAuthority, ExternalEvidenceRecord, IReleaseLedger, MethodologySpec,
    ProviderRatingState, RankingProviderDescriptor, RatingActionRecord, RatingActionType,
    RatingOutlook, RatingStatus, StudioError, TelemetryEvent, CREDITWATCH_METHODOLOGY_VERSION,
    CREDITWATCH_SCHEMA_V1,
};
use crate::plumbing::{sha256_hex, SharedState};

pub(super) const SEVEN_DAYS_MS: u64 = 7 * 24 * 3_600_000;
pub(super) const MAX_RATIONALE_LEN: usize = 4_000;
pub(super) const MAX_HEADLINE_LEN: usize = 240;
pub(super) const MAX_TRIGGERS: usize = 20;

#[derive(Debug, Clone)]
pub(super) struct CachedOverview {
    pub(super) telemetry_revision: u64,
    pub(super) telemetry_mutation_seq: u64,
    pub(super) telemetry_turns: u64,
    pub(super) telemetry_last_ingest_ms: Option<u64>,
    pub(super) mutation_seq: u64,
    pub(super) overview: crate::domain::CreditWatchOverviewResponse,
}

#[derive(Clone)]
pub struct CreditWatchService {
    pub(super) ledger: Arc<dyn IReleaseLedger>,
    pub(super) telemetry: TelemetryKernel,
    pub(super) reconcile_lock: Arc<Mutex<()>>,
    pub(super) mutation_seq: Arc<AtomicU64>,
    pub(super) overview_cache: SharedState<Option<CachedOverview>>,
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

    pub(super) fn bump_mutation_seq(&self) {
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

    pub(super) fn now_ms() -> u64 {
        Utc::now().timestamp_millis().max(0) as u64
    }

    pub(super) fn resolve_provider_descriptor(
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

    pub(super) fn evaluate_all_providers(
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

    pub(super) fn evaluate_single_provider(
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

    pub(super) fn reconcile_provider_state(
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
    pub(super) fn record_rating_action_internal(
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
}
