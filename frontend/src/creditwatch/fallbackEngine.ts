// [LAYER: UI]
/**
 * Deterministic client-side mirror of `CW-METH-2026.1` used ONLY when the live Rust backend
 * (`/api/creditwatch/v1/*`) is unreachable (e.g., static export / offline preview).
 *
 * Strictly derives every metric from verified `ProviderExchangeEntry` telemetry in the active
 * GLXB market snapshot — never fabricates provider telemetry.
 */

import type { MarketSnapshotResponse } from '../rankings/marketTypes';
import type {
  CommitteeActionPayload,
  CreditPublication,
  CreditRatingCode,
  CreditWatchCase,
  CreditWatchDirection,
  CreditWatchOverviewResponse,
  DecisionAuthority,
  ExternalEvidenceRecord,
  PlaceCreditWatchPayload,
  ProviderCreditProfileResponse,
  ProviderRegistryEntry,
  RatingActionRecord,
  RatingActionType,
  RatingOutlook,
  RatingStatus,
  ResolveCreditWatchPayload,
  RunPeriodicReviewPayload,
  SubmitExternalEvidencePayload,
  SurveillanceTrigger,
} from './types';
import {
  CW_AGENCY_NAME,
  CW_METHODOLOGY_VERSION,
  CW_MOTTO,
  RATING_CLASSIFICATIONS,
  RATING_DEFINITIONS,
  buildStaticMethodologySpec,
  computeRatingRank,
  gradeCategory,
  pseudoDigest,
} from './fallbackCatalog';
import { evaluateExchangeLocally } from './fallbackScoring';
import {
  buildComparativeReport,
  buildEightParagraphLocalReport,
  computeLocalTransitions,
} from './fallbackReports';

export function ratingRank(code: CreditRatingCode): number {
  return computeRatingRank(code);
}

export interface LocalCreditWatchOverlay {
  states: Record<
    string,
    {
      current_rating: CreditRatingCode;
      status: RatingStatus;
      outlook: RatingOutlook;
      creditwatch: CreditWatchDirection;
      active_creditwatch_case_id: string | null;
      authority: DecisionAuthority;
      committee_override: boolean;
      last_action_type: RatingActionType | null;
      last_decided_at_ms: number;
    }
  >;
  actions: RatingActionRecord[];
  cases: CreditWatchCase[];
  publications: CreditPublication[];
  externalEvidence: ExternalEvidenceRecord[];
}

export function emptyLocalOverlay(): LocalCreditWatchOverlay {
  return {
    states: {},
    actions: [],
    cases: [],
    publications: [],
    externalEvidence: [],
  };
}

export function synthesizeLocalCreditWatchOverview(
  market: MarketSnapshotResponse,
  overlay: LocalCreditWatchOverlay,
): {
  overview: CreditWatchOverviewResponse;
  profilesById: Record<string, ProviderCreditProfileResponse>;
} {
  const nowMs = market.schedule?.published_at_ms || Date.now();
  const registry: ProviderRegistryEntry[] = [];
  const triggers: SurveillanceTrigger[] = [];
  const profilesById: Record<string, ProviderCreditProfileResponse> = {};
  const autoActions: RatingActionRecord[] = [];
  const autoPubs: CreditPublication[] = [];

  for (const ex of market.exchanges) {
    const ext = overlay.externalEvidence.filter((e) => e.provider_id === ex.id);
    const st = overlay.states[ex.id];
    const activeCw = st?.creditwatch ?? 'none';
    const evaluated = evaluateExchangeLocally(ex, ext, nowMs, activeCw);

    if (st) {
      evaluated.opinion.current_rating = st.current_rating;
      evaluated.opinion.rating_classification = RATING_CLASSIFICATIONS[st.current_rating];
      evaluated.opinion.grade_category = gradeCategory(st.current_rating);
      evaluated.opinion.rating_definition = RATING_DEFINITIONS[st.current_rating];
      evaluated.opinion.status = st.status;
      evaluated.opinion.outlook = st.outlook;
      evaluated.opinion.creditwatch = st.creditwatch;
      evaluated.opinion.active_creditwatch_case_id = st.active_creditwatch_case_id;
      evaluated.opinion.authority = st.authority;
      evaluated.opinion.committee_override = st.committee_override;
      evaluated.opinion.last_decided_at_ms = st.last_decided_at_ms;

      evaluated.registry.current_rating = st.current_rating;
      evaluated.registry.rating_classification = RATING_CLASSIFICATIONS[st.current_rating];
      evaluated.registry.grade_category = gradeCategory(st.current_rating);
      evaluated.registry.status = st.status;
      evaluated.registry.outlook = st.outlook;
      evaluated.registry.creditwatch = st.creditwatch;
      evaluated.registry.authority = st.authority;
      evaluated.registry.committee_override = st.committee_override;
      evaluated.registry.last_action_type = st.last_action_type;
      evaluated.registry.last_decided_at_ms = st.last_decided_at_ms;
    } else if (evaluated.opinion.current_rating !== 'NR') {
      const actionId = `cwa-init-${ex.id}`;
      const pubId = `cwp-init-${ex.id}`;
      const rec: RatingActionRecord = {
        action_id: actionId,
        provider_id: ex.id,
        provider_display_name: ex.display_name,
        action_type: 'assigned',
        authority: 'algorithmic_surveillance',
        committee_chair: 'MEOW/ACC Quantitative Credit Engine (Automated)',
        methodology_version: CW_METHODOLOGY_VERSION,
        previous_rating: 'NR',
        new_rating: evaluated.opinion.current_rating,
        previous_outlook: 'not_meaningful',
        new_outlook: evaluated.opinion.outlook,
        creditwatch_direction: 'none',
        analytical_rationale: evaluated.registry.headline_rationale,
        supporting_evidence: evaluated.opinion.pillars.flatMap((p) => p.evidence),
        triggering_events: ['Initial evidence sufficiency threshold satisfied (>= 5 turns)'],
        observation_window_start_ms: evaluated.opinion.observation_window_start_ms,
        observation_window_end_ms: evaluated.opinion.observation_window_end_ms,
        observed_turns: evaluated.opinion.observed_turns,
        evidence_sufficiency: evaluated.opinion.evidence_sufficiency,
        confidence_assessment: `${evaluated.opinion.evidence_sufficiency} (${evaluated.opinion.observed_turns} turns)`,
        decided_at_ms: nowMs,
        publication_id: pubId,
        record_sha256: pseudoDigest(`${actionId}:${ex.id}:${evaluated.opinion.current_rating}`),
      };
      autoActions.push(rec);
      autoPubs.push(buildEightParagraphLocalReport(pubId, rec, evaluated.opinion));
    }

    registry.push(evaluated.registry);
    triggers.push(...evaluated.triggers);

    const pActions = [
      ...overlay.actions.filter((a) => a.provider_id === ex.id),
      ...autoActions.filter((a) => a.provider_id === ex.id),
    ].sort((a, b) => b.decided_at_ms - a.decided_at_ms);
    const pCases = overlay.cases.filter((c) => c.provider_id === ex.id);
    const pPubs = [
      ...overlay.publications.filter((p) => p.provider_id === ex.id),
      ...autoPubs.filter((p) => p.provider_id === ex.id),
    ].sort((a, b) => b.published_at_ms - a.published_at_ms);

    profilesById[ex.id] = {
      schema: 'meowacc.creditwatch/v1',
      generated_at_ms: nowMs,
      opinion: evaluated.opinion,
      actions: pActions,
      creditwatch_cases: pCases,
      publications: pPubs,
      external_evidence: ext,
      surveillance_triggers: evaluated.triggers,
    };
  }

  registry.sort((a, b) => {
    const ra = a.current_rating !== 'NR' ? 1 : 0;
    const rb = b.current_rating !== 'NR' ? 1 : 0;
    return (
      rb - ra ||
      computeRatingRank(b.current_rating) - computeRatingRank(a.current_rating) ||
      b.observed_turns - a.observed_turns ||
      a.display_name.localeCompare(b.display_name)
    );
  });

  const allActions = [...overlay.actions, ...autoActions].sort(
    (a, b) => b.decided_at_ms - a.decided_at_ms,
  );
  const allPubs = [...overlay.publications, ...autoPubs].sort(
    (a, b) => b.published_at_ms - a.published_at_ms,
  );
  const activeCw = overlay.cases.filter((c) => c.status === 'active');
  const resolvedCw = overlay.cases.filter((c) => c.status === 'resolved');

  const countsMap = new Map<string, number>();
  for (const code of ['AAA', 'AA', 'A', 'BBB', 'BB', 'B', 'CCC', 'CC', 'C', 'D', 'NR']) {
    countsMap.set(code, 0);
  }
  for (const r of registry) {
    countsMap.set(r.current_rating, (countsMap.get(r.current_rating) ?? 0) + 1);
  }

  const comparative = buildComparativeReport(registry, profilesById, market.exchanges, nowMs);

  const overview: CreditWatchOverviewResponse = {
    schema: 'meowacc.creditwatch/v1',
    agency_name: CW_AGENCY_NAME,
    motto: CW_MOTTO,
    methodology_version: CW_METHODOLOGY_VERSION,
    generated_at_ms: nowMs,
    observed_turns_total: market.global.total_turns,
    stats: {
      total_providers: registry.length,
      rated_providers: registry.filter((r) => r.current_rating !== 'NR').length,
      investment_grade_count: registry.filter((r) => computeRatingRank(r.current_rating) >= 7)
        .length,
      speculative_grade_count: registry.filter(
        (r) =>
          computeRatingRank(r.current_rating) >= 2 && computeRatingRank(r.current_rating) <= 6,
      ).length,
      default_count: registry.filter((r) => r.current_rating === 'D').length,
      not_rated_count: registry.filter((r) => r.current_rating === 'NR').length,
      active_creditwatch_count: activeCw.length,
      positive_outlook_count: registry.filter((r) => r.outlook === 'positive').length,
      negative_outlook_count: registry.filter((r) => r.outlook === 'negative').length,
      total_rating_actions: allActions.length,
      total_publications: allPubs.length,
      external_evidence_count: overlay.externalEvidence.filter((e) => e.active).length,
      surveillance_triggers_count: triggers.length,
      rating_counts: Array.from(countsMap.entries()),
      transitions: computeLocalTransitions(allActions),
    },
    registry,
    active_creditwatch: activeCw,
    resolved_creditwatch: resolvedCw,
    recent_actions: allActions,
    publications: allPubs,
    surveillance_triggers: triggers,
    external_evidence: overlay.externalEvidence,
    comparative,
    methodology: buildStaticMethodologySpec(),
  };

  return { overview, profilesById };
}

export function applyLocalCommitteeAction(
  overlay: LocalCreditWatchOverlay,
  profile: ProviderCreditProfileResponse,
  payload: CommitteeActionPayload,
): { next: LocalCreditWatchOverlay; action: RatingActionRecord; publication: CreditPublication } {
  const nowMs = Date.now();
  const prev = profile.opinion.current_rating;
  const prevOutlook = profile.opinion.outlook;
  let nextRating: CreditRatingCode = payload.new_rating ?? prev;
  let status: RatingStatus = 'active';
  if (payload.action_type === 'withdrawn') {
    nextRating = 'NR';
    status = 'withdrawn';
  } else if (payload.action_type === 'suspended') {
    status = 'suspended';
  } else if (payload.action_type === 'affirmed' || payload.action_type === 'outlook_changed') {
    nextRating = prev;
  }

  const nextOutlook: RatingOutlook =
    status === 'withdrawn' || status === 'suspended' || nextRating === 'NR' || nextRating === 'D'
      ? 'not_meaningful'
      : payload.new_outlook ?? (prevOutlook === 'not_meaningful' ? 'stable' : prevOutlook);

  const actionId = `cwa-local-${nowMs.toString(36)}`;
  const pubId = `cwp-local-${nowMs.toString(36)}`;
  const action: RatingActionRecord = {
    action_id: actionId,
    provider_id: profile.opinion.provider_id,
    provider_display_name: profile.opinion.display_name,
    action_type: payload.action_type,
    authority: 'rating_committee',
    committee_chair: payload.committee_chair?.trim() || 'EGG, Chief Cat Economist',
    methodology_version: CW_METHODOLOGY_VERSION,
    previous_rating: prev,
    new_rating: nextRating,
    previous_outlook: prevOutlook,
    new_outlook: nextOutlook,
    creditwatch_direction: profile.opinion.creditwatch,
    analytical_rationale: payload.rationale.trim(),
    supporting_evidence: profile.opinion.pillars.flatMap((p) => p.evidence),
    triggering_events: payload.triggering_events?.length
      ? payload.triggering_events
      : [`Committee ${payload.action_type} deliberation`],
    observation_window_start_ms: profile.opinion.observation_window_start_ms,
    observation_window_end_ms: profile.opinion.observation_window_end_ms,
    observed_turns: profile.opinion.observed_turns,
    evidence_sufficiency: profile.opinion.evidence_sufficiency,
    confidence_assessment: `${profile.opinion.evidence_sufficiency} (${profile.opinion.observed_turns} turns)`,
    decided_at_ms: nowMs,
    publication_id: pubId,
    record_sha256: pseudoDigest(`${actionId}:${nextRating}:${nowMs}`),
  };

  const publication = buildEightParagraphLocalReport(pubId, action, {
    ...profile.opinion,
    current_rating: nextRating,
    outlook: nextOutlook,
  });

  const next: LocalCreditWatchOverlay = {
    ...overlay,
    states: {
      ...overlay.states,
      [profile.opinion.provider_id]: {
        current_rating: nextRating,
        status,
        outlook: nextOutlook,
        creditwatch: profile.opinion.creditwatch,
        active_creditwatch_case_id: profile.opinion.active_creditwatch_case_id,
        authority: 'rating_committee',
        committee_override: true,
        last_action_type: payload.action_type,
        last_decided_at_ms: nowMs,
      },
    },
    actions: [action, ...overlay.actions],
    publications: [publication, ...overlay.publications],
  };

  return { next, action, publication };
}

export function applyLocalPlaceCreditWatch(
  overlay: LocalCreditWatchOverlay,
  profile: ProviderCreditProfileResponse,
  payload: PlaceCreditWatchPayload,
): { next: LocalCreditWatchOverlay; cwCase: CreditWatchCase; bulletin: CreditPublication } {
  const nowMs = Date.now();
  const caseId = `cw-case-local-${nowMs.toString(36)}`;
  const pubId = `cwb-local-${nowMs.toString(36)}`;
  const cwCase: CreditWatchCase = {
    case_id: caseId,
    provider_id: profile.opinion.provider_id,
    provider_display_name: profile.opinion.display_name,
    rating_at_placement: profile.opinion.current_rating,
    direction: payload.direction,
    status: 'active',
    authority: 'rating_committee',
    placed_at_ms: nowMs,
    resolved_at_ms: null,
    expected_resolution_window: payload.expected_resolution_window || '14–30 days',
    trigger_events: payload.trigger_events?.length
      ? payload.trigger_events
      : [`Surveillance desk placed CreditWatch ${payload.direction}`],
    analytical_basis: payload.analytical_basis.trim(),
    monitoring_criteria: payload.monitoring_criteria ?? [],
    placement_bulletin_id: pubId,
    resolution_bulletin_id: null,
    resolution_action_id: null,
    resolution_summary: null,
  };

  const bulletin: CreditPublication = {
    publication_id: pubId,
    kind: 'credit_watch_bulletin',
    provider_id: profile.opinion.provider_id,
    provider_display_name: profile.opinion.display_name,
    title: `CreditWatch Placement Bulletin: ${profile.opinion.display_name} Placed on CreditWatch ${payload.direction.toUpperCase()} — Rating '${profile.opinion.current_rating}' Unchanged`,
    subtitle: `Surveillance Case ${caseId} · ${CW_METHODOLOGY_VERSION}`,
    dateline: `NEW YORK / MEOW-HQ (${new Date(nowMs).toISOString().slice(0, 16).replace('T', ' ')} UTC) — ${CW_AGENCY_NAME}`,
    published_at_ms: nowMs,
    methodology_version: CW_METHODOLOGY_VERSION,
    authority: 'rating_committee',
    rating_at_publication: profile.opinion.current_rating,
    previous_rating: profile.opinion.current_rating,
    outlook_at_publication: profile.opinion.outlook,
    creditwatch_at_publication: payload.direction,
    related_action_id: null,
    related_case_id: caseId,
    summary: `Placed ${profile.opinion.display_name} ('${profile.opinion.current_rating}') on CreditWatch ${payload.direction} without altering current rating.`,
    paragraphs: [
      {
        heading: '1. CreditWatch Placement Notice (Rating Unchanged)',
        body: `${CW_AGENCY_NAME} placed ${profile.opinion.display_name} ('${profile.opinion.current_rating}') on CreditWatch ${payload.direction}. Placement does not automatically alter the standing rating.`,
        origin: 'analyst_judgment',
      },
      {
        heading: '2. Surveillance Basis & Triggers',
        body: `${payload.analytical_basis.trim()} Triggers: ${cwCase.trigger_events.join('; ')}.`,
        origin: 'analyst_judgment',
      },
    ],
    key_metrics: profile.opinion.pillars.flatMap((p) => p.evidence.slice(0, 1)),
    disclosures: ['CreditWatch placement is independent of rating changes.'],
    document_sha256: pseudoDigest(`${pubId}:${caseId}`),
  };

  const next: LocalCreditWatchOverlay = {
    ...overlay,
    states: {
      ...overlay.states,
      [profile.opinion.provider_id]: {
        current_rating: profile.opinion.current_rating,
        status: profile.opinion.status,
        outlook: profile.opinion.outlook,
        creditwatch: payload.direction,
        active_creditwatch_case_id: caseId,
        authority: profile.opinion.authority,
        committee_override: profile.opinion.committee_override,
        last_action_type: overlay.states[profile.opinion.provider_id]?.last_action_type ?? null,
        last_decided_at_ms: profile.opinion.last_decided_at_ms,
      },
    },
    cases: [cwCase, ...overlay.cases],
    publications: [bulletin, ...overlay.publications],
  };

  return { next, cwCase, bulletin };
}

export function applyLocalResolveCreditWatch(
  overlay: LocalCreditWatchOverlay,
  caseId: string,
  profile: ProviderCreditProfileResponse,
  payload: ResolveCreditWatchPayload,
): { next: LocalCreditWatchOverlay; bulletin: CreditPublication } {
  const nowMs = Date.now();
  const target = overlay.cases.find((c) => c.case_id === caseId);
  let nextOverlay: LocalCreditWatchOverlay = {
    ...overlay,
    states: {
      ...overlay.states,
      [profile.opinion.provider_id]: {
        current_rating: profile.opinion.current_rating,
        status: profile.opinion.status,
        outlook: profile.opinion.outlook,
        creditwatch: 'none',
        active_creditwatch_case_id: null,
        authority: profile.opinion.authority,
        committee_override: profile.opinion.committee_override,
        last_action_type: overlay.states[profile.opinion.provider_id]?.last_action_type ?? null,
        last_decided_at_ms: profile.opinion.last_decided_at_ms,
      },
    },
  };

  let linkedActionId: string | null = null;
  if (payload.resulting_action_type && payload.resulting_action_type !== 'none') {
    const res = applyLocalCommitteeAction(
      nextOverlay,
      { ...profile, opinion: { ...profile.opinion, creditwatch: 'none' } },
      {
        provider_id: profile.opinion.provider_id,
        action_type: payload.resulting_action_type as RatingActionType,
        new_rating: payload.resulting_rating,
        new_outlook: payload.resulting_outlook,
        committee_chair: payload.committee_chair,
        rationale: payload.resolution_summary,
        triggering_events: [`Resolution of CreditWatch case ${caseId}`],
      },
    );
    nextOverlay = res.next;
    linkedActionId = res.action.action_id;
  }

  const pubId = `cwb-res-${nowMs.toString(36)}`;
  const bulletin: CreditPublication = {
    publication_id: pubId,
    kind: 'credit_watch_bulletin',
    provider_id: profile.opinion.provider_id,
    provider_display_name: profile.opinion.display_name,
    title: `CreditWatch Resolution Bulletin: ${profile.opinion.display_name} Removed from Surveillance`,
    subtitle: `Surveillance Case ${caseId} Resolved · ${CW_METHODOLOGY_VERSION}`,
    dateline: `NEW YORK / MEOW-HQ (${new Date(nowMs).toISOString().slice(0, 16).replace('T', ' ')} UTC) — ${CW_AGENCY_NAME}`,
    published_at_ms: nowMs,
    methodology_version: CW_METHODOLOGY_VERSION,
    authority: 'rating_committee',
    rating_at_publication: payload.resulting_rating ?? profile.opinion.current_rating,
    previous_rating: profile.opinion.current_rating,
    outlook_at_publication: payload.resulting_outlook ?? profile.opinion.outlook,
    creditwatch_at_publication: 'none',
    related_action_id: linkedActionId,
    related_case_id: caseId,
    summary: payload.resolution_summary,
    paragraphs: [
      {
        heading: '1. CreditWatch Resolution Summary',
        body: `Surveillance case ${caseId} (${target?.direction ?? 'active'}) has been formally resolved: ${payload.resolution_summary}`,
        origin: 'analyst_judgment',
      },
    ],
    key_metrics: [],
    disclosures: ['CreditWatch review closed and archived.'],
    document_sha256: pseudoDigest(`${pubId}:${caseId}:resolved`),
  };

  nextOverlay = {
    ...nextOverlay,
    cases: nextOverlay.cases.map((c) =>
      c.case_id === caseId
        ? {
            ...c,
            status: 'resolved',
            resolved_at_ms: nowMs,
            resolution_summary: payload.resolution_summary,
            resolution_bulletin_id: pubId,
            resolution_action_id: linkedActionId,
          }
        : c,
    ),
    publications: [bulletin, ...nextOverlay.publications],
  };

  return { next: nextOverlay, bulletin };
}

export function applyLocalExternalEvidence(
  overlay: LocalCreditWatchOverlay,
  payload: SubmitExternalEvidencePayload,
): { next: LocalCreditWatchOverlay; evidence: ExternalEvidenceRecord } {
  const nowMs = Date.now();
  const evidence: ExternalEvidenceRecord = {
    evidence_id: `cwe-local-${nowMs.toString(36)}`,
    provider_id: payload.provider_id,
    pillar: payload.pillar,
    category: payload.category.trim(),
    severity: payload.severity,
    headline: payload.headline.trim(),
    detail: payload.detail.trim(),
    source_reference: payload.source_reference?.trim() || 'Analyst Desk Verification',
    submitted_by: payload.submitted_by?.trim() || 'CreditWatch Surveillance Analyst',
    observed_at_ms: nowMs,
    recorded_at_ms: nowMs,
    active: true,
  };

  return {
    next: { ...overlay, externalEvidence: [evidence, ...overlay.externalEvidence] },
    evidence,
  };
}

export function applyLocalPeriodicReview(
  overlay: LocalCreditWatchOverlay,
  overview: CreditWatchOverviewResponse,
  payload: RunPeriodicReviewPayload,
): { next: LocalCreditWatchOverlay; publication: CreditPublication } {
  const nowMs = Date.now();
  const pubId = `cwr-local-${nowMs.toString(36)}`;
  const reviewer = payload.reviewer?.trim() || 'MEOW/ACC Surveillance Desk';
  const publication: CreditPublication = {
    publication_id: pubId,
    kind: 'periodic_credit_review',
    provider_id: payload.provider_id ?? null,
    provider_display_name: payload.provider_id
      ? overview.registry.find((r) => r.provider_id === payload.provider_id)?.display_name ?? null
      : null,
    title: payload.provider_id
      ? `Periodic Credit Review: ${payload.provider_id}`
      : `Fleet Periodic Credit Review: ${overview.stats.rated_providers} Rated, ${overview.stats.not_rated_count} NR`,
    subtitle: `Scheduled Surveillance Review · Reviewer: ${reviewer} · ${CW_METHODOLOGY_VERSION}`,
    dateline: `NEW YORK / MEOW-HQ (${new Date(nowMs).toISOString().slice(0, 16).replace('T', ' ')} UTC) — ${CW_AGENCY_NAME}`,
    published_at_ms: nowMs,
    methodology_version: CW_METHODOLOGY_VERSION,
    authority: 'algorithmic_surveillance',
    rating_at_publication: null,
    previous_rating: null,
    outlook_at_publication: null,
    creditwatch_at_publication: null,
    related_action_id: null,
    related_case_id: null,
    summary: `Periodic credit review completed by ${reviewer} across ${overview.stats.total_providers} tracked providers.`,
    paragraphs: [
      {
        heading: '1. Review Scope & Surveillance Findings',
        body: `Audited ${overview.stats.rated_providers} rated provider(s) and ${overview.stats.not_rated_count} NR catalog venue(s) with ${overview.stats.surveillance_triggers_count} active surveillance trigger(s).`,
        origin: 'algorithmic_conclusion',
      },
    ],
    key_metrics: [],
    disclosures: ['Generated from verified GLXB telemetry receipts in local preview mode.'],
    document_sha256: pseudoDigest(`${pubId}:${nowMs}`),
  };

  return {
    next: { ...overlay, publications: [publication, ...overlay.publications] },
    publication,
  };
}

export function applyLocalResolveExternalEvidence(
  overlay: LocalCreditWatchOverlay,
  evidenceId: string,
  resolutionNote: string,
): LocalCreditWatchOverlay {
  const nowMs = Date.now();
  return {
    ...overlay,
    externalEvidence: overlay.externalEvidence.map((e) =>
      e.evidence_id === evidenceId
        ? { ...e, active: false, resolved_at_ms: nowMs, resolution_note: resolutionNote }
        : e,
    ),
  };
}

export function applyLocalReleaseOverride(
  overlay: LocalCreditWatchOverlay,
  profile: ProviderCreditProfileResponse,
  chair?: string,
  rationale?: string,
): { next: LocalCreditWatchOverlay; publication: CreditPublication } {
  const nextStates = { ...overlay.states };
  delete nextStates[profile.opinion.provider_id];
  const indicated = profile.opinion.algorithmic_indicated_rating;
  const prev = profile.opinion.current_rating;
  const actionType: RatingActionType =
    indicated === 'NR'
      ? 'withdrawn'
      : prev === 'NR'
        ? 'assigned'
        : computeRatingRank(indicated) > computeRatingRank(prev)
          ? 'upgraded'
          : computeRatingRank(indicated) < computeRatingRank(prev)
            ? 'downgraded'
            : 'affirmed';
  const res = applyLocalCommitteeAction(
    { ...overlay, states: nextStates },
    profile,
    {
      provider_id: profile.opinion.provider_id,
      action_type: actionType,
      new_rating: indicated,
      new_outlook: profile.opinion.algorithmic_indicated_outlook,
      committee_chair: chair || 'MEOW/ACC CreditWatch Rating Committee',
      rationale:
        rationale ||
        'Committee formally released manual override and restored algorithmic surveillance governance.',
      triggering_events: ['Committee override released'],
    },
  );
  delete res.next.states[profile.opinion.provider_id];
  return { next: res.next, publication: res.publication };
}

export function applyLocalPublishComparative(
  overlay: LocalCreditWatchOverlay,
  overview: CreditWatchOverviewResponse,
  author?: string,
): { next: LocalCreditWatchOverlay; publication: CreditPublication } {
  const nowMs = Date.now();
  const pubId = `cwc-local-${nowMs.toString(36)}`;
  const report = overview.comparative;
  const publication: CreditPublication = {
    publication_id: pubId,
    kind: 'comparative_credit_analysis',
    provider_id: null,
    provider_display_name: null,
    title: `${report.title} (${report.peers.length} Rated Peers)`,
    subtitle: `Cross-Provider Peer Credit Study · Author: ${author || 'MEOW/ACC Comparative Research Desk'} · ${CW_METHODOLOGY_VERSION}`,
    dateline: `NEW YORK / MEOW-HQ (${new Date(nowMs).toISOString().slice(0, 16).replace('T', ' ')} UTC) — ${CW_AGENCY_NAME}`,
    published_at_ms: nowMs,
    methodology_version: CW_METHODOLOGY_VERSION,
    authority: 'rating_committee',
    rating_at_publication: null,
    previous_rating: null,
    outlook_at_publication: null,
    creditwatch_at_publication: null,
    related_action_id: null,
    related_case_id: null,
    summary: report.executive_summary,
    paragraphs: [
      {
        heading: '1. Comparative Executive Summary',
        body: report.executive_summary,
        origin: 'derived_indicator',
      },
      {
        heading: '2. Cross-Provider Key Findings',
        body: report.key_findings.join(' '),
        origin: 'derived_indicator',
      },
      ...report.methodology_paragraphs,
    ],
    key_metrics: report.peers.slice(0, 10).map((peer) => ({
      origin: 'derived_indicator',
      pillar: peer.strongest_pillar,
      label: `${peer.display_name} (${peer.current_rating})`,
      value: `${(peer.verified_ship_rate * 100).toFixed(1)}% ship · ${peer.p50_ms}ms p50`,
      detail: peer.differentiating_driver,
      observed_at_ms: nowMs,
    })),
    disclosures: [
      'Comparative Credit Analysis evaluates relative creditworthiness independently of vTOK.',
    ],
    document_sha256: pseudoDigest(`${pubId}:${report.peers.length}:${nowMs}`),
  };

  return {
    next: { ...overlay, publications: [publication, ...overlay.publications] },
    publication,
  };
}
