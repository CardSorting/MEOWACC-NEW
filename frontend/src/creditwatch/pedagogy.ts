// [LAYER: UI]
//! Plain-English pedagogy translator for MEOW/ACC CreditWatch Provider Credit Opinions.
//! Translates structured `CW-METH-2026.1` evidence into a visual, show-not-tell consumer guide
//! (lay terms first, with progressive disclosure to underlying numbers) without fabricating data.

import type {
  CreditRatingCode,
  EvidenceItem,
  PillarAssessment,
  PillarBand,
  PillarId,
  ProviderCreditOpinion,
  ProviderCreditProfileResponse,
  ProviderRegistryEntry,
} from './types';

export interface CreditSpectrumRung {
  code: Exclude<CreditRatingCode, 'NR'>;
  zone: 'investment' | 'speculative' | 'high_risk';
  shortLabel: string;
}

export type GradeVisualTierId = 'prime' | 'solid' | 'speculative' | 'high_risk' | 'nr';

export interface GradeCharacterVisual {
  id: GradeVisualTierId;
  grades: string;
  title: string;
  moodCaption: string;
  src: string;
  alt: string;
  tone: 'good' | 'steady' | 'caution' | 'risk' | 'unassessed';
}

export const GRADE_CHARACTER_TIERS: GradeCharacterVisual[] = [
  {
    id: 'prime',
    grades: 'AAA – AA',
    title: 'Prime & Very Strong',
    moodCaption: 'Confident & stamped — safe primary choice',
    src: '/creditwatch/grades/grade-prime.webp',
    alt: 'MEOW/ACC chibi nekomimi analyst smiling with thumbs up and emerald seal for AAA–AA Prime tier',
    tone: 'good',
  },
  {
    id: 'solid',
    grades: 'A – BBB',
    title: 'Strong & Solid',
    moodCaption: 'Calm & dependable — steady everyday workhorse',
    src: '/creditwatch/grades/grade-solid.webp',
    alt: 'MEOW/ACC chibi nekomimi analyst holding clipboard with checkmark and coffee mug for A–BBB Solid tier',
    tone: 'steady',
  },
  {
    id: 'speculative',
    grades: 'BB – B',
    title: 'Mixed / Speculative',
    moodCaption: 'Squinting at wobbly charts — keep a fallback handy',
    src: '/creditwatch/grades/grade-speculative.webp',
    alt: 'MEOW/ACC chibi nekomimi analyst adjusting glasses over an amber zigzag tablet chart for BB–B Speculative tier',
    tone: 'caution',
  },
  {
    id: 'high_risk',
    grades: 'CCC – D',
    title: 'High Risk / Volatile',
    moodCaption: 'Reaching for the fallback button — risky alone',
    src: '/creditwatch/grades/grade-high-risk.webp',
    alt: 'MEOW/ACC chibi nekomimi analyst reaching for red fallback button amid volatility warnings for CCC–D High Risk tier',
    tone: 'risk',
  },
  {
    id: 'nr',
    grades: 'NR',
    title: 'Not Rated Yet',
    moodCaption: 'Investigating — waiting for at least 5 real runs',
    src: '/creditwatch/grades/grade-nr.webp',
    alt: 'MEOW/ACC chibi nekomimi analyst looking through magnifying glass for NR Not Rated tier',
    tone: 'unassessed',
  },
];

export interface CompactStandingSummary {
  rating: CreditRatingCode;
  classification: string;
  verdictBadge: string;
  verdictTone: 'good' | 'steady' | 'caution' | 'risk' | 'unassessed';
  trendLabel: string;
  plainSummary: string;
  runsCaption: string;
  checks: Array<{
    pillar: PillarId;
    shortLabel: string;
    plainGrade: string;
    tone: 'good' | 'steady' | 'caution' | 'risk' | 'unassessed';
  }>;
}

const COMPACT_PILLAR_LABELS: Record<PillarId, string> = {
  operational_reliability: 'Completion',
  execution_consistency: 'Speed',
  infrastructure_resilience: 'Load',
  commercial_integrity: 'Billing',
  platform_governance: 'API',
  behavioral_risk: 'Consistency',
};

export function buildCompactStandingSummary(
  entry: ProviderRegistryEntry | null,
  displayName: string,
): CompactStandingSummary {
  const rating: CreditRatingCode = entry?.current_rating ?? 'NR';
  const isIG = ['AAA', 'AA', 'A', 'BBB'].includes(rating);
  const isSpec = ['BB', 'B'].includes(rating);
  const isNR = rating === 'NR';

  const verdictTone: CompactStandingSummary['verdictTone'] = isNR
    ? 'unassessed'
    : isIG
      ? 'good'
      : isSpec
        ? 'caution'
        : 'risk';

  const verdictBadge = isNR
    ? 'Not Enough Data Yet'
    : rating === 'AAA' || rating === 'AA'
      ? 'Safe Primary Choice'
      : rating === 'A' || rating === 'BBB'
        ? 'Solid Everyday Choice'
        : isSpec
          ? 'Use With a Fallback'
          : 'High Volatility — Don’t Rely Alone';

  const trendLabel =
    !entry || isNR
      ? 'Awaiting Data'
      : entry.creditwatch !== 'none'
        ? `Under Review (${entry.creditwatch})`
        : entry.outlook === 'negative'
          ? 'Trending Down'
          : entry.outlook === 'positive'
            ? 'Trending Up'
            : 'Steady';

  const bands = entry?.pillar_bands ?? [];
  const strongNames = bands
    .filter(([, b]) => b === 'prime' || b === 'strong')
    .map(([p]) => shortPillarNoun(p));
  const weakNames = bands
    .filter(([, b]) => b === 'weak' || b === 'impaired')
    .map(([p]) => shortPillarNoun(p));

  let plainSummary = plainMeaningForRating(rating);
  if (!isNR && entry) {
    const penaltyNote =
      entry.behavioral_notch_penalty > 0
        ? ` (-${entry.behavioral_notch_penalty} ${entry.behavioral_notch_penalty === 1 ? 'level' : 'levels'} for volatility)`
        : '';
    if (strongNames.length > 0 && weakNames.length > 0) {
      plainSummary = `${displayName} does well on ${strongNames.slice(0, 2).join(' and ')}, but drops to ${rating}${penaltyNote} due to weak ${weakNames.slice(0, 2).join(' and ')}.`;
    } else if (weakNames.length > 0) {
      plainSummary = `Rated ${rating}${penaltyNote} mainly due to ${weakNames.slice(0, 2).join(' and ')}.`;
    } else if (strongNames.length > 0) {
      plainSummary = `Rated ${rating} with strong ${strongNames.slice(0, 3).join(', ')}.`;
    }
  } else {
    plainSummary = `${displayName} needs at least 5 real coding runs before receiving a grade — we refuse to guess.`;
  }

  const runs = entry?.observed_turns ?? 0;
  const runsCaption =
    runs >= 50
      ? `Based on ${runs.toLocaleString()} real runs (High confidence)`
      : runs >= 5
        ? `Based on ${runs.toLocaleString()} real runs`
        : `${runs} real run${runs === 1 ? '' : 's'} recorded so far`;

  const checks = bands.map(([pillar, band]) => {
    const mapped = plainGradeForBand(band);
    return {
      pillar,
      shortLabel: COMPACT_PILLAR_LABELS[pillar],
      plainGrade: mapped.label,
      tone: mapped.tone,
    };
  });

  return {
    rating,
    classification: entry?.rating_classification ?? 'Not Rated',
    verdictBadge,
    verdictTone,
    trendLabel,
    plainSummary,
    runsCaption,
    checks,
  };
}

export function gradeCharacterForRating(rating: CreditRatingCode): GradeCharacterVisual {
  if (rating === 'AAA' || rating === 'AA') return GRADE_CHARACTER_TIERS[0];
  if (rating === 'A' || rating === 'BBB') return GRADE_CHARACTER_TIERS[1];
  if (rating === 'BB' || rating === 'B') return GRADE_CHARACTER_TIERS[2];
  if (rating === 'NR') return GRADE_CHARACTER_TIERS[4];
  return GRADE_CHARACTER_TIERS[3];
}

export const CREDIT_SPECTRUM_RUNGS: CreditSpectrumRung[] = [
  { code: 'AAA', zone: 'investment', shortLabel: 'Best' },
  { code: 'AA', zone: 'investment', shortLabel: 'Very Strong' },
  { code: 'A', zone: 'investment', shortLabel: 'Strong' },
  { code: 'BBB', zone: 'investment', shortLabel: 'Solid' },
  { code: 'BB', zone: 'speculative', shortLabel: 'Mixed' },
  { code: 'B', zone: 'speculative', shortLabel: 'Fragile' },
  { code: 'CCC', zone: 'high_risk', shortLabel: 'High Risk' },
  { code: 'CC', zone: 'high_risk', shortLabel: 'Severe' },
  { code: 'C', zone: 'high_risk', shortLabel: 'Near Failure' },
  { code: 'D', zone: 'high_risk', shortLabel: 'Failing' },
];

const ORDERED_GRADES: Array<Exclude<CreditRatingCode, 'NR'>> = CREDIT_SPECTRUM_RUNGS.map(
  (r) => r.code,
);

export interface RatingJourneyStep {
  label: string;
  badge: string;
  tone: 'neutral' | 'positive' | 'warn' | 'danger';
  caption: string;
}

export interface LayDimensionCard {
  pillar: PillarId;
  question: string;
  formalName: string;
  band: PillarBand;
  plainGrade: string;
  meterPct: number | null;
  tone: 'good' | 'steady' | 'caution' | 'risk' | 'unassessed';
  headlineStat: string;
  layTakeaway: string;
  evidenceRows: Array<{ label: string; value: string; note: string }>;
}

export interface ConsumerDecisionGuide {
  verdictBadge: string;
  verdictTone: 'good' | 'steady' | 'caution' | 'risk' | 'unassessed';
  verdictSummary: string;
  confidenceLabel: string;
  confidenceDetail: string;
  speedLabel: string;
  speedDetail: string;
  speedRatio: number | null;
  trendLabel: string;
  trendDetail: string;
  worksWellWhen: string[];
  watchOutFor: string[];
  upgradePlain: string;
  downgradePlain: string;
}

export function plainGradeForBand(band: PillarBand): {
  label: string;
  tone: 'good' | 'steady' | 'caution' | 'risk' | 'unassessed';
} {
  switch (band) {
    case 'prime':
      return { label: 'Top Tier', tone: 'good' };
    case 'strong':
      return { label: 'Strong', tone: 'good' };
    case 'adequate':
      return { label: 'Solid', tone: 'steady' };
    case 'constrained':
      return { label: 'Uneven', tone: 'caution' };
    case 'weak':
      return { label: 'Weak', tone: 'risk' };
    case 'impaired':
      return { label: 'Critical', tone: 'risk' };
    default:
      return { label: 'Not Tested Yet', tone: 'unassessed' };
  }
}

function shiftGradeUp(
  rating: CreditRatingCode,
  notches: number,
): Exclude<CreditRatingCode, 'NR'> | null {
  if (rating === 'NR') return null;
  const idx = ORDERED_GRADES.indexOf(rating);
  if (idx < 0) return null;
  const targetIdx = Math.max(0, idx - notches);
  return ORDERED_GRADES[targetIdx] ?? rating;
}

export function buildRatingJourney(opinion: ProviderCreditOpinion): RatingJourneyStep[] {
  if (opinion.current_rating === 'NR') {
    return [
      {
        label: 'Real Runs Collected',
        badge: `${opinion.observed_turns} runs`,
        tone: 'neutral',
        caption: 'We require at least 5 real coding runs before issuing a grade.',
      },
      {
        label: 'Evidence Safeguard',
        badge: 'No Guessing',
        tone: 'warn',
        caption: 'Low or zero usage never earns a free passing score.',
      },
      {
        label: 'Current Standing',
        badge: 'NR',
        tone: 'neutral',
        caption: 'Not Rated until enough live runs are recorded.',
      },
    ];
  }

  const bp = opinion.behavioral_penalty;
  const steps: RatingJourneyStep[] = [];
  const penaltyNotches = bp.deduplicated_notch_penalty;

  // Step 1: Where core performance would land before volatility deductions
  const prePenalty =
    penaltyNotches > 0
      ? shiftGradeUp(opinion.algorithmic_indicated_rating, penaltyNotches)
      : opinion.algorithmic_indicated_rating;

  const strongPillars = opinion.pillars
    .filter((p) => p.band === 'prime' || p.band === 'strong')
    .map((p) => shortPillarNoun(p.pillar));
  const weakPillars = opinion.pillars
    .filter((p) => p.band === 'weak' || p.band === 'impaired' || p.band === 'constrained')
    .filter((p) => p.pillar !== 'behavioral_risk')
    .map((p) => shortPillarNoun(p.pillar));

  let baseCaption = 'Scored from real completion rate, speed, uptime, billing, and API stability.';
  if (strongPillars.length > 0 && weakPillars.length > 0) {
    baseCaption = `Strong ${strongPillars.slice(0, 2).join(' & ')}, held back by ${weakPillars.slice(0, 2).join(' & ')}.`;
  } else if (strongPillars.length > 0) {
    baseCaption = `Led by strong ${strongPillars.slice(0, 3).join(', ')}.`;
  } else if (weakPillars.length > 0) {
    baseCaption = `Weighed down by weaker ${weakPillars.slice(0, 2).join(' & ')}.`;
  }

  steps.push({
    label: 'Core Performance',
    badge: prePenalty ?? opinion.current_rating,
    tone:
      prePenalty && ['AAA', 'AA', 'A', 'BBB'].includes(prePenalty)
        ? 'positive'
        : prePenalty && ['BB', 'B'].includes(prePenalty)
          ? 'warn'
          : 'danger',
    caption: baseCaption,
  });

  // Step 2: Deductions, ceilings, or clean pass
  const hasEvidenceCap = opinion.structural_caps_applied.some((c) =>
    c.toLowerCase().includes('evidence sufficiency'),
  );
  const hasGovOrPricingCap = opinion.structural_caps_applied.some(
    (c) => c.toLowerCase().includes('pricing') || c.toLowerCase().includes('governance'),
  );

  if (penaltyNotches > 0) {
    const swingDetail =
      bp.ship_rate_swing_pct != null && bp.ship_rate_swing_pct >= 25
        ? `Success rate swung by ${Math.round(bp.ship_rate_swing_pct)}% across windows`
        : bp.latency_tail_ratio != null && bp.latency_tail_ratio >= 3.0
          ? `Slowest runs took ${bp.latency_tail_ratio.toFixed(1)}× longer than typical`
          : 'Repeated unpredictable swings across time windows';
    steps.push({
      label: 'Predictability Penalty',
      badge: `-${penaltyNotches} ${penaltyNotches === 1 ? 'level' : 'levels'}`,
      tone: penaltyNotches >= 2 ? 'danger' : 'warn',
      caption: `${swingDetail} — unpredictable providers drop below steadier peers.`,
    });
  } else if (hasEvidenceCap) {
    steps.push({
      label: 'Sample-Size Cap',
      badge: `Capped at ${opinion.algorithmic_indicated_rating}`,
      tone: 'warn',
      caption: `Only ${opinion.observed_turns} runs recorded so far — top grades unlock with longer history.`,
    });
  } else if (hasGovOrPricingCap) {
    steps.push({
      label: 'Trust Safeguard',
      badge: 'Cap Active',
      tone: 'danger',
      caption: 'Active billing or breaking-API notice prevents a higher rating until resolved.',
    });
  } else {
    steps.push({
      label: 'Consistency Check',
      badge: 'No Deductions',
      tone: 'positive',
      caption: 'No major volatility swings, billing disputes, or breaking API penalties.',
    });
  }

  // Step 3: Final official rating
  const finalTone = ['AAA', 'AA', 'A', 'BBB'].includes(opinion.current_rating)
    ? 'positive'
    : ['BB', 'B'].includes(opinion.current_rating)
      ? 'warn'
      : 'danger';
  steps.push({
    label: opinion.committee_override ? 'Committee Rating' : 'Official Rating',
    badge: opinion.current_rating,
    tone: finalTone,
    caption: plainMeaningForRating(opinion.current_rating),
  });

  return steps;
}

function shortPillarNoun(pillar: PillarId): string {
  switch (pillar) {
    case 'operational_reliability':
      return 'task completion';
    case 'execution_consistency':
      return 'speed consistency';
    case 'infrastructure_resilience':
      return 'load resilience';
    case 'commercial_integrity':
      return 'honest billing';
    case 'platform_governance':
      return 'API stability';
    case 'behavioral_risk':
      return 'day-to-day predictability';
  }
}

export function plainMeaningForRating(rating: CreditRatingCode): string {
  switch (rating) {
    case 'AAA':
      return 'Gold standard — consistently fast, reliable, and predictable.';
    case 'AA':
      return 'Very dependable for everyday production workloads.';
    case 'A':
      return 'Reliable with only minor speed or capacity hiccups.';
    case 'BBB':
      return 'Solid baseline performance; watch for occasional slowdowns.';
    case 'BB':
      return 'Usable, but noticeable hiccups — keep a fallback ready.';
    case 'B':
      return 'Noticeably unreliable or erratic under real workloads.';
    case 'CCC':
      return 'Substantial risk — big swings in speed or completion make solo use risky.';
    case 'CC':
      return 'Very high risk — frequent disruptions across recent runs.';
    case 'C':
      return 'Severely degraded — failing most reliability checks.';
    case 'D':
      return 'Currently failing to deliver dependable service.';
    case 'NR':
      return 'Not enough live runs yet to issue a fair rating.';
  }
}

function findEvidenceValue(evidence: EvidenceItem[], keyword: string): string | null {
  const low = keyword.toLowerCase();
  const hit = evidence.find((e) => e.label.toLowerCase().includes(low));
  return hit ? hit.value : null;
}

export function buildLayDimensions(opinion: ProviderCreditOpinion): LayDimensionCard[] {
  const bp = opinion.behavioral_penalty;
  const tf = opinion.transport_forensics;

  return opinion.pillars.map((p: PillarAssessment) => {
    const { label: plainGrade, tone } = plainGradeForBand(p.band);
    const meterPct = p.signal_score != null ? Math.round(Math.max(4, Math.min(100, p.signal_score))) : null;

    const evidenceRows = p.evidence.map((ev) => ({
      label: ev.label,
      value: ev.value,
      note: ev.detail,
    }));

    switch (p.pillar) {
      case 'operational_reliability': {
        const shipVal = findEvidenceValue(p.evidence, 'ship');
        const headlineStat = shipVal ? `${shipVal} completed` : meterPct != null ? `${meterPct}/100` : 'Unobserved';
        let layTakeaway = 'Measures whether coding tasks actually finish cleanly without errors or rollbacks.';
        if (p.band === 'prime' || p.band === 'strong') {
          layTakeaway = shipVal
            ? `Finishes the job reliably (${shipVal} of runs completed cleanly without failing).`
            : 'Finishes most coding tasks cleanly with low failure and retry rates.';
        } else if (p.band === 'adequate') {
          layTakeaway = shipVal
            ? `Gets most work done (${shipVal} completed), though occasional retries or failed runs occur.`
            : 'Generally finishes work, with occasional failed runs or retries.';
        } else if (p.band !== 'unassessed') {
          layTakeaway = shipVal
            ? `Struggles to finish reliably (only ${shipVal} completed cleanly) — expect retries or interruptions.`
            : 'Elevated rate of failed runs, cancellations, or rollbacks.';
        }
        return {
          pillar: p.pillar,
          question: 'Does it finish the job?',
          formalName: 'Operational Reliability',
          band: p.band,
          plainGrade,
          meterPct,
          tone,
          headlineStat,
          layTakeaway,
          evidenceRows,
        };
      }

      case 'execution_consistency': {
        const ratio = bp.latency_tail_ratio;
        const p50Val = findEvidenceValue(p.evidence, 'p50') ?? findEvidenceValue(p.evidence, 'median');
        const headlineStat =
          ratio != null
            ? `${ratio.toFixed(1)}× worst vs typical`
            : meterPct != null
              ? `${meterPct}/100`
              : 'Unobserved';
        let layTakeaway = 'Measures how steady response speed feels from one run to the next.';
        if (ratio != null && ratio >= 3.2) {
          layTakeaway = `Speed is uneven — the slowest 5% of runs take ${ratio.toFixed(1)}× longer than a typical run${p50Val ? ` (${p50Val} typical)` : ''}.`;
        } else if (ratio != null && ratio <= 2.2 && p.band !== 'unassessed') {
          layTakeaway = `Steady, predictable response times — even slow runs stay within ${ratio.toFixed(1)}× of typical speed.`;
        } else if (p.band === 'adequate') {
          layTakeaway = `Reasonably steady speed${ratio != null ? ` (${ratio.toFixed(1)}× spread between typical and slow runs)` : ''}, with occasional pauses.`;
        } else if (p.band !== 'unassessed') {
          layTakeaway = 'Noticeable speed variance under real coding workloads.';
        }
        return {
          pillar: p.pillar,
          question: 'Is speed predictable?',
          formalName: 'Execution Consistency',
          band: p.band,
          plainGrade,
          meterPct,
          tone,
          headlineStat,
          layTakeaway,
          evidenceRows,
        };
      }

      case 'infrastructure_resilience': {
        const rateLimits = tf?.rate_limit_hits ?? 0;
        const failovers = tf?.provider_failover_turns ?? 0;
        const headlineStat =
          failovers > 0
            ? `${failovers} failover${failovers === 1 ? '' : 's'}`
            : rateLimits > 0
              ? `${rateLimits} rate-limit hit${rateLimits === 1 ? '' : 's'}`
              : `${opinion.active_models_count} active model${opinion.active_models_count === 1 ? '' : 's'}`;
        let layTakeaway = 'Measures whether capacity, caching, and multi-step tool runs hold up under load.';
        if (failovers > 0) {
          layTakeaway = `Forced ${failovers} automatic failover${failovers === 1 ? '' : 's'} to backup providers when requests failed.`;
        } else if (rateLimits >= 3) {
          layTakeaway = `Hit ${rateLimits} rate-limit slowdowns (HTTP 429) during observed usage.`;
        } else if (p.band === 'prime' || p.band === 'strong') {
          layTakeaway = 'Holds up smoothly under multi-tool coding sessions with stable prompt caching.';
        } else if (p.band === 'adequate') {
          layTakeaway = 'Handles normal workloads fine, though usage is concentrated on few models or cache reuse varies.';
        } else if (p.band !== 'unassessed') {
          layTakeaway = 'Shows strain under load, capacity throttling, or unstable caching.';
        }
        return {
          pillar: p.pillar,
          question: 'Does it hold up under load?',
          formalName: 'Infrastructure Resilience',
          band: p.band,
          plainGrade,
          meterPct,
          tone,
          headlineStat,
          layTakeaway,
          evidenceRows,
        };
      }

      case 'commercial_integrity': {
        const headlineStat = opinion.is_local
          ? '$0 local run'
          : meterPct != null
            ? `${meterPct}/100`
            : 'Unobserved';
        let layTakeaway = 'Measures whether token metering is exact and failed runs do not burn your budget.';
        if (opinion.is_local) {
          layTakeaway = 'Runs locally with zero vendor billing risk or surprise API charges.';
        } else if (p.band === 'prime' || p.band === 'strong') {
          layTakeaway = 'Reports exact token usage transparently with very little spend wasted on failed runs.';
        } else if (p.band === 'adequate') {
          layTakeaway = 'Standard billing transparency, with moderate spend lost on occasional failed attempts.';
        } else if (p.band !== 'unassessed') {
          layTakeaway = 'High wasted spend on failed runs or an active billing/pricing discrepancy on record.';
        }
        return {
          pillar: p.pillar,
          question: 'Is billing honest & fair?',
          formalName: 'Commercial Integrity',
          band: p.band,
          plainGrade,
          meterPct,
          tone,
          headlineStat,
          layTakeaway,
          evidenceRows,
        };
      }

      case 'platform_governance': {
        const contractFaults = tf?.contract_error_hits ?? 0;
        const headlineStat =
          contractFaults > 0
            ? `${contractFaults} API error${contractFaults === 1 ? '' : 's'}`
            : opinion.wire_protocol;
        let layTakeaway = 'Measures whether the API behaves as documented without silent breaking changes.';
        if (contractFaults > 0) {
          layTakeaway = `Returned ${contractFaults} unexpected API format/schema error${contractFaults === 1 ? '' : 's'} during real runs.`;
        } else if (p.band === 'prime' || p.band === 'strong') {
          layTakeaway = 'Clean, well-behaved API with no unannounced breaking changes recorded.';
        } else if (p.band === 'adequate') {
          layTakeaway = 'Generally stable API protocol with standard versioning behavior.';
        } else if (p.band !== 'unassessed') {
          layTakeaway = 'Flagged for API contract errors or an unannounced breaking change notice.';
        }
        return {
          pillar: p.pillar,
          question: 'Is the API stable?',
          formalName: 'Platform Governance',
          band: p.band,
          plainGrade,
          meterPct,
          tone,
          headlineStat,
          layTakeaway,
          evidenceRows,
        };
      }

      case 'behavioral_risk':
      default: {
        const swing = bp.ship_rate_swing_pct;
        const penalty = bp.deduplicated_notch_penalty;
        const headlineStat =
          penalty > 0
            ? `-${penalty} rating level${penalty === 1 ? '' : 's'}`
            : swing != null && swing > 0
              ? `${Math.round(swing)}% swing`
              : meterPct != null
                ? `${meterPct}/100`
                : 'Unobserved';
        let layTakeaway = 'Measures whether quality stays dependable from day to day without sudden mood swings.';
        if (penalty >= 2) {
          layTakeaway =
            swing != null && swing >= 25
              ? `Big day-to-day swings — success rate jumped by ${Math.round(swing)} percentage points between periods, costing -${penalty} rating levels.`
              : `Repeated unpredictable speed or reliability swings across periods, costing -${penalty} rating levels.`;
        } else if (penalty === 1) {
          layTakeaway = 'Occasional unpredictable spikes lowered the rating by 1 level below steadier peers.';
        } else if (p.band === 'prime' || p.band === 'strong') {
          layTakeaway = 'Calm and predictable across time windows — performs the same way day after day.';
        } else if (p.band === 'adequate') {
          layTakeaway = 'Minor fluctuations between sessions, staying within normal bounds.';
        }
        return {
          pillar: p.pillar,
          question: 'Consistent day to day?',
          formalName: 'Behavioral Risk',
          band: p.band,
          plainGrade,
          meterPct,
          tone,
          headlineStat,
          layTakeaway,
          evidenceRows,
        };
      }
    }
  });
}

export function buildConsumerDecisionGuide(
  profile: ProviderCreditProfileResponse,
): ConsumerDecisionGuide {
  const { opinion } = profile;
  const bp = opinion.behavioral_penalty;
  const r = opinion.current_rating;

  const isIG = ['AAA', 'AA', 'A', 'BBB'].includes(r);
  const isSpec = ['BB', 'B'].includes(r);
  const isNR = r === 'NR';

  const verdictTone: ConsumerDecisionGuide['verdictTone'] = isNR
    ? 'unassessed'
    : isIG
      ? 'good'
      : isSpec
        ? 'caution'
        : 'risk';

  const verdictBadge = isNR
    ? 'Not Enough Data Yet'
    : r === 'AAA' || r === 'AA'
      ? 'Safe Primary Choice'
      : r === 'A' || r === 'BBB'
        ? 'Solid Everyday Choice'
        : isSpec
          ? 'Use With a Fallback'
          : 'High Volatility — Don’t Rely Alone';

  const strongDims = opinion.pillars
    .filter((p) => p.band === 'prime' || p.band === 'strong')
    .map((p) => shortPillarNoun(p.pillar));
  const weakDims = opinion.pillars
    .filter((p) => p.band === 'weak' || p.band === 'impaired')
    .map((p) => shortPillarNoun(p.pillar));

  let verdictSummary = plainMeaningForRating(r);
  if (!isNR && strongDims.length > 0 && weakDims.length > 0) {
    verdictSummary = `${opinion.display_name} scores well on ${strongDims.slice(0, 2).join(' and ')}, but its grade drops to ${r} because of weak ${weakDims.slice(0, 2).join(' and ')}.`;
  } else if (!isNR && weakDims.length > 0) {
    verdictSummary = `${opinion.display_name} is rated ${r} (${opinion.rating_classification}) primarily due to ${weakDims.slice(0, 2).join(' and ')}.`;
  } else if (!isNR && strongDims.length > 0) {
    verdictSummary = `${opinion.display_name} earns ${r} (${opinion.rating_classification}) with strong ${strongDims.slice(0, 3).join(', ')}.`;
  }

  // Confidence card
  const confidenceLabel =
    opinion.evidence_sufficiency === 'high'
      ? `High (${opinion.observed_turns.toLocaleString()} runs)`
      : opinion.evidence_sufficiency === 'moderate'
        ? `Medium (${opinion.observed_turns.toLocaleString()} runs)`
        : opinion.evidence_sufficiency === 'preliminary'
          ? `Early (${opinion.observed_turns.toLocaleString()} runs)`
          : `Too Few (${opinion.observed_turns.toLocaleString()} runs)`;
  const confidenceDetail =
    opinion.evidence_sufficiency === 'high'
      ? `Observed across ${opinion.distinct_time_buckets} separate time windows`
      : opinion.evidence_sufficiency === 'insufficient'
        ? 'Needs at least 5 real coding runs before receiving a grade'
        : `Higher grades unlock once 50+ runs span multiple time windows`;

  // Speed steadiness card
  const ratio = bp.latency_tail_ratio;
  const speedLabel =
    ratio == null
      ? 'Not Measured'
      : ratio <= 2.0
        ? `Very Steady (${ratio.toFixed(1)}×)`
        : ratio <= 3.0
          ? `Moderate Swing (${ratio.toFixed(1)}×)`
          : `Big Slowdowns (${ratio.toFixed(1)}×)`;
  const speedDetail =
    ratio == null
      ? 'Awaiting enough timed runs'
      : `Slowest 5% of runs take ${ratio.toFixed(1)}× longer than a typical run`;

  // Trend card
  const trendLabel =
    opinion.creditwatch !== 'none'
      ? `Under Review (${opinion.creditwatch})`
      : opinion.outlook === 'positive'
        ? 'Trending Up'
        : opinion.outlook === 'negative'
          ? 'Trending Down'
          : opinion.outlook === 'stable'
            ? 'Steady'
            : 'No Trend Yet';
  const trendDetail =
    opinion.creditwatch !== 'none'
      ? 'Active CreditWatch review — rating may change soon'
      : opinion.outlook === 'negative'
        ? 'Recent swings or issues put downward pressure on this grade'
        : opinion.outlook === 'positive'
          ? 'Improving performance could push this grade higher'
          : opinion.outlook === 'stable'
            ? 'Likely to hold this grade over the near term'
            : 'Waiting for enough data to establish a trend';

  // Practical "Works Well When" bullets (concise, plain English, grounded in real pillars)
  const worksWellWhen: string[] = [];
  for (const p of opinion.pillars) {
    if (p.band === 'prime' || p.band === 'strong') {
      if (p.pillar === 'operational_reliability') {
        worksWellWhen.push('You need tasks to complete cleanly without frequent hard errors.');
      } else if (p.pillar === 'execution_consistency') {
        worksWellWhen.push('You care about predictable, low-variance response times.');
      } else if (p.pillar === 'commercial_integrity') {
        worksWellWhen.push(
          opinion.is_local
            ? 'You want $0/token local execution with zero API billing exposure.'
            : 'You want exact token metering with minimal spend wasted on failed turns.',
        );
      } else if (p.pillar === 'platform_governance') {
        worksWellWhen.push('You rely on a clean, stable API with no surprise breaking changes.');
      } else if (p.pillar === 'infrastructure_resilience') {
        worksWellWhen.push('You run parallel multi-tool sessions that benefit from stable caching.');
      } else if (p.pillar === 'behavioral_risk') {
        worksWellWhen.push('You want consistent day-to-day performance without sudden drops.');
      }
    }
  }
  if (worksWellWhen.length === 0) {
    worksWellWhen.push(
      isNR
        ? `Available in the catalog (${opinion.catalog_models_count} models) — try on non-critical tasks while more live runs accumulate.`
        : 'Best tested on non-time-sensitive tasks alongside a steadier primary provider.',
    );
  }

  // Practical "Watch Out For" bullets
  const watchOutFor: string[] = [];
  if (bp.deduplicated_notch_penalty >= 2) {
    watchOutFor.push(
      `Performance swings wildly between sessions (-${bp.deduplicated_notch_penalty} rating levels). Configure an automatic fallback provider for critical work.`,
    );
  } else if (bp.deduplicated_notch_penalty === 1) {
    watchOutFor.push('Occasional latency or reliability spikes occur — expect uneven response times.');
  }
  if (ratio != null && ratio >= 3.2) {
    watchOutFor.push(
      `Worst-case runs take ${ratio.toFixed(1)}× longer than typical — interactive workflows may stall unexpectedly.`,
    );
  }
  if (bp.ship_rate_swing_pct != null && bp.ship_rate_swing_pct >= 25) {
    watchOutFor.push(
      `Completion rate shifted by ${Math.round(bp.ship_rate_swing_pct)} percentage points across windows — good days do not guarantee tomorrow.`,
    );
  }
  const tf = opinion.transport_forensics;
  if (tf && tf.provider_failover_turns > 0) {
    watchOutFor.push(
      `Triggered ${tf.provider_failover_turns} failover event${tf.provider_failover_turns === 1 ? '' : 's'} to backup providers during recent outages.`,
    );
  }
  if (tf && tf.rate_limit_hits >= 3) {
    watchOutFor.push(`Hit ${tf.rate_limit_hits} rate-limit slowdowns (HTTP 429) under load.`);
  }
  if (profile.surveillance_triggers.length > 0) {
    watchOutFor.push(
      `${profile.surveillance_triggers.length} active surveillance alert${profile.surveillance_triggers.length === 1 ? '' : 's'} currently flagged on this provider.`,
    );
  }
  if (isNR) {
    watchOutFor.push(
      'Too few live runs have been observed yet — reliability and speed consistency are still unproven.',
    );
  }
  if (watchOutFor.length === 0) {
    watchOutFor.push(
      'No major red flags right now — still monitor for upstream traffic spikes or silent model updates.',
    );
  }

  const upgradePlain = isNR
    ? 'Record at least 5 real coding runs to exit Not Rated and receive an official grade.'
    : bp.deduplicated_notch_penalty > 0
      ? 'Keep speed steady (slowest runs under 2.4× typical) and hold completion above 90% across multiple windows to lift the volatility penalty.'
      : 'Keep completion above 92% with steady speed and zero billing or API incidents across successive windows.';

  const downgradePlain = isNR
    ? 'Not applicable until an initial grade is assigned.'
    : 'Drops further if completion falls below 75%, worst-case slowdowns exceed 4× typical, or a billing/API breach occurs.';

  return {
    verdictBadge,
    verdictTone,
    verdictSummary,
    confidenceLabel,
    confidenceDetail,
    speedLabel,
    speedDetail,
    speedRatio: ratio,
    trendLabel,
    trendDetail,
    worksWellWhen: worksWellWhen.slice(0, 4),
    watchOutFor: watchOutFor.slice(0, 4),
    upgradePlain,
    downgradePlain,
  };
}
