// [LAYER: CORE]
//! Rating Committee governance actions, CreditWatch surveillance placements & resolutions,
//! external evidence docket management, periodic reviews, and comparative publishing.

use uuid::Uuid;

use crate::core::creditwatch::methodology::{
    collect_unique_triggers, AlgorithmicProviderAssessment,
};
use crate::core::creditwatch::publications::{
    build_comparative_publication, build_creditwatch_bulletin,
    build_periodic_credit_review_publication,
};
use crate::core::creditwatch::service::{
    CreditWatchService, MAX_HEADLINE_LEN, MAX_RATIONALE_LEN, MAX_TRIGGERS,
};
use crate::domain::{
    CommitteeActionRequest, CreditPublication, CreditRating, CreditWatchCase,
    CreditWatchCaseStatus, CreditWatchDirection, DecisionAuthority, ExternalEvidenceRecord,
    PillarId, PlaceCreditWatchRequest, ProviderRatingState, RatingActionRecord, RatingActionType,
    RatingOutlook, ReleaseOverrideRequest, ResolveCreditWatchRequest,
    ResolveExternalEvidenceRequest, RunPeriodicReviewRequest, StudioError,
    SubmitExternalEvidenceRequest,
};

impl CreditWatchService {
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
}
