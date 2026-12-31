// [LAYER: UI]
/**
 * Institutional publication builders, comparative peer studies, and transition
 * analytics for the client-side `CW-METH-2026.1` fallback engine.
 */

import type { ProviderExchangeEntry } from '../rankings/marketTypes';
import type {
  ComparativeCreditReport,
  ComparativePeerRow,
  CreditPublication,
  ProviderCreditOpinion,
  ProviderCreditProfileResponse,
  ProviderRegistryEntry,
  PublicationParagraph,
  RatingActionRecord,
} from './types';
import {
  CW_AGENCY_NAME,
  CW_METHODOLOGY_VERSION,
  RATING_CLASSIFICATIONS,
  computeRatingRank,
  pseudoDigest,
} from './fallbackCatalog';

export function buildEightParagraphLocalReport(
  publicationId: string,
  action: RatingActionRecord,
  opinion: ProviderCreditOpinion,
): CreditPublication {
  const nowStr = new Date(action.decided_at_ms).toISOString().slice(0, 16).replace('T', ' ');
  const origin =
    action.authority === 'rating_committee' ? 'analyst_judgment' : 'algorithmic_conclusion';
  const paragraphs: PublicationParagraph[] = [
    {
      heading: '1. Institutional Rating Action & Sovereign Determination',
      body: `${CW_AGENCY_NAME} today recorded a formal '${action.action_type}' rating action on ${opinion.display_name} (${opinion.tier_label}), setting its long-term credit rating at '${action.new_rating}' (${RATING_CLASSIFICATIONS[action.new_rating]}) from '${action.previous_rating}' with a ${action.new_outlook} Rating Outlook. Chaired by ${action.committee_chair} under ${CW_METHODOLOGY_VERSION}. ${action.analytical_rationale}`,
      origin,
    },
    {
      heading: '2. Primary Analytical Drivers & Triggering Events',
      body: `Triggering events: ${action.triggering_events.join('; ') || 'Scheduled credit review'}. Under ${CW_METHODOLOGY_VERSION}, ratings reflect non-linear structural anchoring, weakest-link floors, and behavioral notch deductions rather than arithmetic averaging. ${opinion.structural_caps_applied.join('; ') || 'No structural ceilings overrode the base archetype anchor.'}`,
      origin,
    },
    {
      heading: '3. Pillar I — Operational Reliability & Service Continuity',
      body: `Operational Reliability stands at ${opinion.pillars[0]?.band.toUpperCase() ?? 'UNASSESSED'} across ${opinion.observed_turns} observed HEAV3NS-MICRO turn(s). ${opinion.pillars[0]?.summary ?? ''}`,
      origin: 'observed_telemetry',
    },
    {
      heading: '4. Pillar II — Execution Consistency & Tail-Latency Regime',
      body: `Execution Consistency is assessed as ${opinion.pillars[1]?.band.toUpperCase() ?? 'UNASSESSED'}. ${opinion.pillars[1]?.summary ?? ''} CreditWatch enforces a predictability premium penalizing erratic latency swings over calm operating corridors.`,
      origin: 'derived_indicator',
    },
    {
      heading: '5. Pillar III & VI — Infrastructure Resilience & Behavioral Volatility Penalty',
      body: `Infrastructure Resilience is ${opinion.pillars[2]?.band.toUpperCase() ?? 'UNASSESSED'} (${opinion.pillars[2]?.summary ?? ''}). Behavioral Risk applies -${opinion.behavioral_penalty.deduplicated_notch_penalty} deduplicated notch(es). ${opinion.behavioral_penalty.correlation_dedup_note}`,
      origin: 'derived_indicator',
    },
    {
      heading: '6. Pillar IV & V — Commercial Integrity & Platform Governance',
      body: `Commercial Integrity is ${opinion.pillars[3]?.band.toUpperCase() ?? 'UNASSESSED'} (${opinion.pillars[3]?.summary ?? ''}). Platform Governance is ${opinion.pillars[4]?.band.toUpperCase() ?? 'UNASSESSED'} on wire dialect ${opinion.wire_protocol}.`,
      origin: 'observed_telemetry',
    },
    {
      heading: '7. Rating Outlook, CreditWatch Standing & Rating Catalysts',
      body: `Current CreditWatch status: ${action.creditwatch_direction}. Upside catalysts: ${opinion.upgrade_triggers.join(' ')} Downside catalysts: ${opinion.downgrade_triggers.join(' ')}`,
      origin,
    },
    {
      heading: '8. Evidence Provenance, Analytical Limitations & Institutional Disclosures',
      body: `Evidence sufficiency is '${opinion.evidence_sufficiency}'. Limitations: ${opinion.evidence_limitations.join(' ')} Credit ratings remain analytically separate from operational telemetry, market sentiment, and Verified Token Cap (vTOK). Verification digest: ${action.record_sha256.slice(0, 16)}.`,
      origin: 'algorithmic_conclusion',
    },
  ];

  return {
    publication_id: publicationId,
    kind: 'rating_action_report',
    provider_id: opinion.provider_id,
    provider_display_name: opinion.display_name,
    title: `${CW_AGENCY_NAME}: ${opinion.display_name} ${action.action_type.toUpperCase()} — '${action.previous_rating}' → '${action.new_rating}' (Outlook ${action.new_outlook})`,
    subtitle: `${action.authority === 'rating_committee' ? 'MEOW/ACC CreditWatch Rating Committee' : 'Algorithmically Generated Rating Action'} · ${CW_METHODOLOGY_VERSION}`,
    dateline: `NEW YORK / MEOW-HQ (${nowStr} UTC) — ${CW_AGENCY_NAME}`,
    published_at_ms: action.decided_at_ms,
    methodology_version: CW_METHODOLOGY_VERSION,
    authority: action.authority,
    rating_at_publication: action.new_rating,
    previous_rating: action.previous_rating,
    outlook_at_publication: action.new_outlook,
    creditwatch_at_publication: action.creditwatch_direction,
    related_action_id: action.action_id,
    related_case_id: null,
    summary: `${opinion.display_name} (${action.previous_rating} → ${action.new_rating}, Outlook ${action.new_outlook}). ${action.analytical_rationale}`,
    paragraphs,
    key_metrics: opinion.pillars.flatMap((p) => p.evidence.slice(0, 1)),
    disclosures: [
      `Decision Authority: ${action.authority === 'rating_committee' ? 'Rating Committee' : 'Algorithmic Surveillance Engine'}.`,
      `Methodology: ${CW_METHODOLOGY_VERSION}.`,
    ],
    document_sha256: pseudoDigest(`${publicationId}:${action.action_id}:${action.new_rating}`),
  };
}

export function buildComparativeReport(
  registry: ProviderRegistryEntry[],
  profilesById: Record<string, ProviderCreditProfileResponse>,
  exchanges: ProviderExchangeEntry[],
  nowMs: number,
): ComparativeCreditReport {
  const ratedPeers: ComparativePeerRow[] = registry
    .filter((r) => r.current_rating !== 'NR')
    .map((r) => {
      const prof = profilesById[r.provider_id]!.opinion;
      const scored = prof.pillars
        .filter((p) => p.signal_score != null)
        .sort((a, b) => (b.signal_score ?? 0) - (a.signal_score ?? 0));
      const ex = exchanges.find((e) => e.id === r.provider_id);
      return {
        provider_id: r.provider_id,
        display_name: r.display_name,
        monogram: r.monogram,
        color_hex: r.color_hex,
        tier_label: r.tier_label,
        current_rating: r.current_rating,
        outlook: r.outlook,
        creditwatch: r.creditwatch,
        evidence_sufficiency: r.evidence_sufficiency,
        observed_turns: r.observed_turns,
        verified_ship_rate: ex?.verified_ship_rate ?? 0,
        p50_ms: ex?.median_p50_ms ?? 0,
        p95_ms:
          ex?.listed_models[0]?.p95_ms ??
          Math.round((ex?.median_p50_ms ?? 0) * (prof.behavioral_penalty.latency_tail_ratio ?? 1)),
        tail_ratio: prof.behavioral_penalty.latency_tail_ratio,
        behavioral_notch_penalty: r.behavioral_notch_penalty,
        strongest_pillar: scored[0]?.pillar ?? 'operational_reliability',
        weakest_pillar: scored[scored.length - 1]?.pillar ?? 'behavioral_risk',
        differentiating_driver:
          r.behavioral_notch_penalty > 0
            ? `Penalized -${r.behavioral_notch_penalty} notch(es) for behavioral latency volatility.`
            : prof.structural_caps_applied[0] ?? 'Anchored by verified delivery reliability.',
      };
    });

  return {
    report_id: `cw-comp-local-${Math.floor(nowMs / 1000)}`,
    generated_at_ms: nowMs,
    methodology_version: CW_METHODOLOGY_VERSION,
    title: 'MEOW/ACC CreditWatch — Comparative Inference Provider Credit Analysis',
    executive_summary: `Comparative Credit Analysis across ${ratedPeers.length} rated provider(s) derived from verified GLXB telemetry receipts under ${CW_METHODOLOGY_VERSION}.`,
    key_findings: [
      ratedPeers[0]
        ? `Highest rated venue: ${ratedPeers[0].display_name} at '${ratedPeers[0].current_rating}' (${ratedPeers[0].observed_turns} turns).`
        : 'Awaiting live provider receipts exceeding the 5-turn sufficiency gate.',
      `Strict NR segregation keeps ${registry.filter((r) => r.current_rating === 'NR').length} unobserved venues unrated.`,
    ],
    rating_dispersion_note:
      ratedPeers.length >= 2
        ? `Dispersion spans ${computeRatingRank(ratedPeers[0]!.current_rating) - computeRatingRank(ratedPeers[ratedPeers.length - 1]!.current_rating)} notch(es) from ${ratedPeers[0]!.current_rating} to ${ratedPeers[ratedPeers.length - 1]!.current_rating}.`
        : 'Single or zero rated peers in active window.',
    peers: ratedPeers,
    methodology_paragraphs: [
      {
        heading: 'Predictability Over Headline Throughput',
        body: 'Providers are differentiated by operational continuity, tail-latency discipline, and commercial/governance integrity rather than raw token volume.',
        origin: 'derived_indicator',
      },
    ],
  };
}

export function computeLocalTransitions(actions: RatingActionRecord[]) {
  const summary = {
    total_assignments: 0,
    total_affirmations: 0,
    total_upgrades: 0,
    total_downgrades: 0,
    total_suspensions: 0,
    total_withdrawals: 0,
    rising_stars_count: 0,
    fallen_angels_count: 0,
    net_drift_notches: 0,
  };
  for (const act of actions) {
    if (act.action_type === 'assigned') summary.total_assignments += 1;
    else if (act.action_type === 'affirmed') summary.total_affirmations += 1;
    else if (act.action_type === 'suspended') summary.total_suspensions += 1;
    else if (act.action_type === 'withdrawn') summary.total_withdrawals += 1;
    else if (act.action_type === 'upgraded') {
      summary.total_upgrades += 1;
      const pr = computeRatingRank(act.previous_rating);
      const nr = computeRatingRank(act.new_rating);
      summary.net_drift_notches += nr - pr;
      if (pr > 0 && pr < 7 && nr >= 7) summary.rising_stars_count += 1;
    } else if (act.action_type === 'downgraded') {
      summary.total_downgrades += 1;
      const pr = computeRatingRank(act.previous_rating);
      const nr = computeRatingRank(act.new_rating);
      summary.net_drift_notches += nr - pr;
      if (pr >= 7 && nr < 7) summary.fallen_angels_count += 1;
    }
  }
  return summary;
}
