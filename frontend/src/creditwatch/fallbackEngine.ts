// [LAYER: UI]
/**
 * Deterministic client-side mirror of `CW-METH-2026.1` used ONLY when the live Rust backend
 * (`/api/creditwatch/v1/*`) is unreachable (e.g., static export / offline preview).
 *
 * Strictly derives every metric from verified `ProviderExchangeEntry` telemetry in the active
 * GLXB market snapshot — never fabricates provider telemetry.
 */

import type { MarketSnapshotResponse, ProviderExchangeEntry } from '@/rankings/marketTypes';
import type {
  AnalyticalSeparationNote,
  BehavioralPenaltyAssessment,
  CommitteeActionPayload,
  ComparativeCreditReport,
  ComparativePeerRow,
  CreditPublication,
  CreditRatingCode,
  CreditWatchCase,
  CreditWatchDirection,
  CreditWatchOverviewResponse,
  DecisionAuthority,
  EvidenceItem,
  EvidenceSufficiency,
  ExternalEvidenceRecord,
  MethodologySpec,
  PillarAssessment,
  PillarBand,
  PillarId,
  PlaceCreditWatchPayload,
  ProviderCreditOpinion,
  ProviderCreditProfileResponse,
  ProviderRegistryEntry,
  PublicationParagraph,
  RatingActionRecord,
  RatingActionType,
  RatingOutlook,
  RatingStatus,
  ResolveCreditWatchPayload,
  RunPeriodicReviewPayload,
  SubmitExternalEvidencePayload,
  SurveillanceTrigger,
} from './types';

export const CW_METHODOLOGY_VERSION = 'CW-METH-2026.1';
export const CW_AGENCY_NAME = 'MEOW/ACC CreditWatch';
export const CW_MOTTO = 'We rate the providers that power your bags.';

const RATING_RANKS: Record<CreditRatingCode, number> = {
  AAA: 10,
  AA: 9,
  A: 8,
  BBB: 7,
  BB: 6,
  B: 5,
  CCC: 4,
  CC: 3,
  C: 2,
  D: 1,
  NR: 0,
};

const RANK_TO_RATING: CreditRatingCode[] = [
  'NR',
  'D',
  'C',
  'CC',
  'CCC',
  'B',
  'BB',
  'BBB',
  'A',
  'AA',
  'AAA',
];

export const RATING_CLASSIFICATIONS: Record<CreditRatingCode, string> = {
  AAA: 'Prime',
  AA: 'Very Strong',
  A: 'Strong',
  BBB: 'Adequate',
  BB: 'Speculative',
  B: 'Highly Speculative',
  CCC: 'Substantial Risk',
  CC: 'Very High Risk',
  C: 'Near Default',
  D: 'Default',
  NR: 'Not Rated',
};

export const RATING_DEFINITIONS: Record<CreditRatingCode, string> = {
  AAA: 'Prime institutional creditworthiness. Sustained operational reliability, disciplined tail-latency predictability, resilient multi-bucket continuity, transparent commercial metering, and exemplary platform governance backed by high-sufficiency evidence.',
  AA: 'Very Strong capacity to honor operational and commercial inference commitments. Differs from Prime peers only by minor residual latency dispersion, slight concentration exposure, or narrower evidence depth.',
  A: 'Strong credit standing with proven delivery reliability, though measurably more sensitive to upstream load shifts, tail-latency bursts, or periodic governance changes than AA/AAA institutions.',
  BBB: 'Adequate capacity to fulfill baseline inference obligations; lowest investment-grade tier. Adverse workload surges, cache prefix drift, or unresolved commercial/governance frictions could impair standing.',
  BB: 'Speculative grade. Less vulnerable in the immediate term than lower-rated venues, but faces persistent execution variance, elevated retry friction, or material commercial/governance uncertainties.',
  B: 'Highly Speculative. Operational delivery persists, yet narrow reliability margins, pronounced latency swings, or recurring anomalies create heightened vulnerability to service impairment.',
  CCC: 'Substantial Credit Risk. Currently vulnerable to sustained execution breakdown and dependent upon favorable infrastructure conditions or unverified operational remediation.',
  CC: 'Very High Risk. Severe structural weakness across reliability, behavioral predictability, or commercial integrity; high likelihood of practical execution default.',
  C: 'Near Default. Imminent operational or contractual breakdown characterized by chronic failure loops, extreme uncontained volatility, or unresolved breaking disruptions.',
  D: 'Default. Confirmed operational or commercial default observed within the active surveillance window, including prolonged delivery collapse or confirmed breach of core service commitments.',
  NR: 'Not Rated. Insufficient verifiable evidence within the observation window, active withdrawal, or pending initial CreditWatch intake. Absence of observed failures never establishes creditworthiness.',
};

export function ratingRank(code: CreditRatingCode): number {
  return RATING_RANKS[code] ?? 0;
}

export function gradeCategory(code: CreditRatingCode): string {
  if (code === 'NR') return 'Not Rated';
  if (code === 'D') return 'Default';
  return ratingRank(code) >= 7 ? 'Investment Grade' : 'Speculative Grade';
}

function downgradeNotches(code: CreditRatingCode, notches: number): CreditRatingCode {
  if (code === 'NR') return 'NR';
  const next = Math.max(1, ratingRank(code) - notches);
  return RANK_TO_RATING[next] ?? 'D';
}

function bandFromScore(score: number): PillarBand {
  if (score >= 88) return 'prime';
  if (score >= 76) return 'strong';
  if (score >= 63) return 'adequate';
  if (score >= 50) return 'constrained';
  if (score >= 36) return 'weak';
  return 'impaired';
}

function pseudoDigest(seed: string): string {
  let h1 = 0x811c9dc5;
  let h2 = 0x9e3779b9;
  for (let i = 0; i < seed.length; i++) {
    const ch = seed.charCodeAt(i);
    h1 = Math.imul(h1 ^ ch, 0x01000193) >>> 0;
    h2 = Math.imul(h2 ^ (ch + i), 0x85ebca6b) >>> 0;
  }
  return (
    h1.toString(16).padStart(8, '0') +
    h2.toString(16).padStart(8, '0') +
    ((h1 ^ h2) >>> 0).toString(16).padStart(8, '0') +
    (Math.imul(h1, 31) >>> 0).toString(16).padStart(8, '0')
  );
}

export const DEFAULT_SEPARATION_NOTE: AnalyticalSeparationNote = {
  creditworthiness:
    'MEOW/ACC CreditWatch Rating (AAA–D, NR): Institutional opinion on a provider’s structural capacity to reliably honor operational, behavioral, governance, and commercial inference commitments over time.',
  operational_performance:
    'Raw Telemetry & Latency Benchmarks (p50/p95 ms, TTFT, KV-cache hit %): Direct runtime measurements. Telemetry is evidence feeding credit analysis, not a credit rating itself.',
  market_sentiment:
    'Velocity Sentiment Index & Momentum Deltas: Short-horizon adoption momentum and fleet flow dynamics across MEOW/ACC market tapes.',
  economic_productivity:
    'Verified Token Cap (vTOK) & Unit Ship Cost ($/ship): Verified engineering output economics. Existing MEOW/ACC tokenomics and vTOK calculations remain strictly independent of credit ratings.',
};

export function buildStaticMethodologySpec(): MethodologySpec {
  return {
    agency_name: CW_AGENCY_NAME,
    motto: CW_MOTTO,
    version: CW_METHODOLOGY_VERSION,
    effective_date: '2026-12-12',
    thesis:
      'AI inference providers should be subject to ongoing institutional credit assessment based on their ability to consistently deliver, maintain service integrity, manage operational risk, and honor their economic commitments.',
    governance_statement:
      'Ratings represent formal institutional credit opinions, never raw telemetry scores. Telemetry is evidence; CW-METH-2026.1 interprets evidence; the resulting credit rating, outlook, and CreditWatch status are independently maintained and auditable.',
    rating_scale: (
      ['AAA', 'AA', 'A', 'BBB', 'BB', 'B', 'CCC', 'CC', 'C', 'D', 'NR'] as CreditRatingCode[]
    ).map((code) => ({
      code,
      classification: RATING_CLASSIFICATIONS[code],
      grade_category: gradeCategory(code),
      credit_rank: ratingRank(code),
      definition: RATING_DEFINITIONS[code],
    })),
    pillars: [
      {
        pillar: 'operational_reliability',
        numeral: 'I',
        title: 'Operational Reliability',
        mandate:
          'Evaluates historical delivery completion, incident frequency and severity, retry overhead, failure clustering, and verified recovery across observation periods.',
        indicators: [
          'Observed verified turn completion and ship rate',
          'Hard failure, cancellation, and transactional rollback density',
          'Retry amplification per turn and degraded bucket duration',
          'Post-incident recovery trajectory across chronological buckets',
        ],
        interaction_rule:
          'Primary structural floor: Impaired Operational Reliability (<36) caps creditworthiness at C/D regardless of low cost or median speed.',
      },
      {
        pillar: 'execution_consistency',
        numeral: 'II',
        title: 'Execution Consistency',
        mandate:
          'Assesses latency distributions, tail-latency ratios (p95/p50), time-to-first-token stability, and cross-bucket variance under production workloads.',
        indicators: [
          'Latency distribution (p50, p95, p99) and tail expansion ratio',
          'Cross-bucket latency coefficient of variation (CV)',
          'TTFT p50/p95 spread across interactive and autonomous turns',
        ],
        interaction_rule:
          'Interacts non-linearly with Behavioral Risk: fast median speed cannot compensate for severe tail whipsaws.',
      },
      {
        pillar: 'infrastructure_resilience',
        numeral: 'III',
        title: 'Infrastructure Resilience',
        mandate:
          'Measures capacity continuity, KV-cache prefix stability, model concentration exposure, and operational fragility under concurrent workloads.',
        indicators: [
          'KV-cache prefix stability and warm-cache hit discipline',
          'Active model diversification vs single-model concentration risk',
          'Degradation resilience across multi-round tool workloads',
        ],
        interaction_rule:
          'Constrains Prime eligibility when a venue relies on a single model endpoint or exhibits persistent prefix drift.',
      },
      {
        pillar: 'commercial_integrity',
        numeral: 'IV',
        title: 'Commercial Integrity',
        mandate:
          'Examines exact token metering discipline, failure waste tax imposed on buyers, billing transparency, and documented pricing or SLA discrepancies.',
        indicators: [
          'Exact provider-reported token metering rate vs estimated fallback',
          'Failure waste tax (% of spend consumed by non-shipped turns)',
          'External evidence ledger of pricing discrepancies or billing disputes',
        ],
        interaction_rule:
          'Local/Self-Hosted ($0/tok) runtimes carry zero vendor billing counterparty risk; confirmed cloud pricing discrepancies cap ratings at BB.',
      },
      {
        pillar: 'platform_governance',
        numeral: 'V',
        title: 'Platform Governance',
        mandate:
          'Tracks wire-protocol stability, undocumented breaking API changes, versioning discipline, documentation provenance, and operational communication integrity.',
        indicators: [
          'Canonical wire dialect stability and schema conformance',
          'Catalog versioning clarity and published documentation integrity',
          'External evidence ledger of breaking API changes or silent regressions',
        ],
        interaction_rule:
          'Material unannounced breaking API events impose a governance ceiling (<= BBB) and trigger CreditWatch surveillance.',
      },
      {
        pillar: 'behavioral_risk',
        numeral: 'VI',
        title: 'Behavioral Risk',
        mandate:
          'Captures unexplained performance regime shifts, extreme latency swings, repeated anomalous behavior, and persistent divergence from established baselines.',
        indicators: [
          'Severity, frequency, duration, materiality, and recovery of anomalies',
          'Structural weakness vs isolated incident classification',
          'Anti-double-counting correlation dampener separating outage side-effects from standalone volatility',
        ],
        interaction_rule:
          'Applies non-linear notch deductions (0–3 notches) after structural anchoring so volatile providers rate below steadier peers.',
      },
    ],
    non_linear_rules: [
      'No Simple Six-Pillar Averaging: Credit ratings synthesize archetype-specific structural anchors, weakest-link floors, sufficiency caps, and behavioral notch deductions.',
      'Evidence Sufficiency Gate: Fewer than 5 observed turns mandates NR (Not Rated); 5–19 turns caps at BBB; 20–49 turns or single bucket caps at A. Lack of failures never proves AAA.',
      'Weakest-Link Structural Floors: Impaired Operational Reliability (<36) caps at C/D; Weak (<50) caps at CCC; Constrained (<65) caps at BB.',
      'CreditWatch Independence: Placing a provider on CreditWatch Positive, Negative, or Developing never automatically changes its current rating.',
    ],
    behavioral_penalty_rules: [
      'Predictability Premium: A steady 300ms provider outrates an erratic 100ms–8,000ms provider even at identical averages.',
      'Five-Factor Calibration: Incorporates Severity, Frequency, Duration, Materiality, and Recovery.',
      'Anti-Double-Counting Correlation Guard: Latency spikes overlapping directly with Pillar I failure bursts are deduplicated so a single outage is never penalized twice.',
    ],
    evidence_integrity_rules: [
      'Zero Manufactured Evidence: Every metric traces to zero-PII HEAV3NS-MICRO receipts, derived statistical indicators, logged external evidence, or labeled analyst judgment.',
      'Five-Class Provenance Tagging: Directly Observed Telemetry, Derived Analytical Indicator, External Evidence, Analyst Judgment, Algorithmically Generated Conclusion.',
      'Reproducible Audit Trail: Every rating action preserves observation bounds, methodology version, authority, and a SHA-256 verification digest.',
    ],
    separation_of_concepts: DEFAULT_SEPARATION_NOTE,
  };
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

function tierLabel(tier: string): string {
  switch (tier) {
    case 'flagship':
      return 'Direct Model Labs';
    case 'subscription_hub':
      return 'Subscription Engines';
    case 'fast_router':
      return 'Fast & Multi-Model Hubs';
    default:
      return 'Local & Self-Hosted';
  }
}

function severityWeight(sev: string): number {
  switch (sev.toLowerCase()) {
    case 'critical':
      return 26;
    case 'high':
      return 16;
    case 'medium':
      return 9;
    default:
      return 4;
  }
}

function evaluateExchangeLocally(
  ex: ProviderExchangeEntry,
  extItems: ExternalEvidenceRecord[],
  nowMs: number,
  activeCw: CreditWatchDirection,
): {
  opinion: ProviderCreditOpinion;
  registry: ProviderRegistryEntry;
  triggers: SurveillanceTrigger[];
} {
  const activeExt = extItems.filter((e) => e.active);
  const extFor = (p: PillarId) => activeExt.filter((e) => e.pillar === p);
  const turns = ex.turns;
  const buckets = ex.chart_series?.length ?? (turns > 0 ? 1 : 0);

  const sufficiency: EvidenceSufficiency =
    turns < 5
      ? 'insufficient'
      : turns < 20
        ? 'preliminary'
        : turns < 50 || buckets < 2
          ? 'moderate'
          : 'high';

  const weightedP95 =
    ex.listed_models.length > 0
      ? Math.round(
          ex.listed_models.reduce((acc, m) => acc + m.p95_ms * Math.max(m.turns, 1), 0) /
            Math.max(
              ex.listed_models.reduce((acc, m) => acc + Math.max(m.turns, 1), 0),
              1,
            ),
        )
      : ex.median_p50_ms;

  const tailRatio = ex.median_p50_ms > 0 ? weightedP95 / ex.median_p50_ms : null;

  const bucketLatencies = (ex.chart_series ?? []).map((pt) => pt.p50_ms).filter((v) => v > 0);
  let bucketCv: number | null = null;
  if (bucketLatencies.length >= 2) {
    const mean = bucketLatencies.reduce((a, b) => a + b, 0) / bucketLatencies.length;
    if (mean > 1) {
      const variance =
        bucketLatencies.reduce((acc, v) => acc + (v - mean) ** 2, 0) / bucketLatencies.length;
      bucketCv = Math.sqrt(variance) / mean;
    }
  }

  const exactMetering =
    ex.listed_models.length > 0
      ? ex.listed_models.reduce(
          (acc, m) => acc + m.exact_token_metering_rate * Math.max(m.turns, 1),
          0,
        ) /
        Math.max(
          ex.listed_models.reduce((acc, m) => acc + Math.max(m.turns, 1), 0),
          1,
        )
      : 0;

  const prefixStability =
    ex.listed_models.length > 0
      ? ex.listed_models.reduce(
          (acc, m) => acc + m.kv_prefix_stability_rate * Math.max(m.turns, 1),
          0,
        ) /
        Math.max(
          ex.listed_models.reduce((acc, m) => acc + Math.max(m.turns, 1), 0),
          1,
        )
      : 0;

  if (sufficiency === 'insufficient') {
    const unassessedPillars: PillarAssessment[] = (
      [
        ['operational_reliability', 'I', 'Operational Reliability'],
        ['execution_consistency', 'II', 'Execution Consistency'],
        ['infrastructure_resilience', 'III', 'Infrastructure Resilience'],
        ['commercial_integrity', 'IV', 'Commercial Integrity'],
        ['platform_governance', 'V', 'Platform Governance'],
        ['behavioral_risk', 'VI', 'Behavioral Risk'],
      ] as Array<[PillarId, string, string]>
    ).map(([pillar, numeral, title]) => {
      const pe = extFor(pillar);
      return {
        pillar,
        numeral,
        title,
        band: pe.length > 0 ? 'constrained' : 'unassessed',
        signal_score: null,
        primary_origin: pe.length > 0 ? 'external_evidence' : 'algorithmic_conclusion',
        contextual_role: 'Awaiting minimum 5-turn evidence gate',
        summary:
          pe.length > 0
            ? `${title} has ${pe.length} external evidence notice(s) awaiting live telemetry corroboration.`
            : `${title} remains unassessed pending verifiable HEAV3NS-MICRO turn receipts.`,
        key_observations:
          pe.length > 0
            ? pe.map((e) => `[${e.severity.toUpperCase()}] ${e.headline}`)
            : ['No sufficient live telemetry receipts within the active surveillance window.'],
        limitations: ['Requires >= 5 observed turns to exit NR evidence gate.'],
        evidence: pe.map((e) => ({
          origin: 'external_evidence',
          pillar,
          label: e.category,
          value: e.severity.toUpperCase(),
          detail: e.headline,
          observed_at_ms: e.observed_at_ms,
        })),
      };
    });

    const penalty: BehavioralPenaltyAssessment = {
      severity: 'unassessed',
      frequency_count: 0,
      duration_buckets: 0,
      materiality: 'none',
      recovery_status: 'unobserved',
      classification: 'insufficient_evidence',
      raw_notch_penalty: 0,
      deduplicated_notch_penalty: 0,
      correlation_dedup_note:
        'Behavioral volatility assessment deferred until minimum 5-turn observation window is established.',
      latency_tail_ratio: tailRatio,
      bucket_latency_cv: bucketCv,
      ship_rate_swing_pct: null,
      drivers: [],
    };

    const headline = `${ex.display_name} is classified NR (Not Rated) under ${CW_METHODOLOGY_VERSION} due to insufficient observed execution receipts (${turns} turns).`;

    const opinion: ProviderCreditOpinion = {
      provider_id: ex.id,
      display_name: ex.display_name,
      monogram: ex.monogram,
      color_hex: ex.color_hex,
      tier: ex.tier,
      tier_label: tierLabel(ex.tier),
      wire_protocol: ex.wire_protocol,
      billing_hint: ex.billing_hint,
      is_local: ex.is_local,
      current_rating: 'NR',
      rating_classification: 'Not Rated',
      grade_category: 'Not Rated',
      rating_definition: RATING_DEFINITIONS.NR,
      status: 'not_rated',
      outlook: 'not_meaningful',
      creditwatch: activeCw,
      active_creditwatch_case_id: null,
      authority: 'algorithmic_surveillance',
      committee_override: false,
      algorithmic_indicated_rating: 'NR',
      algorithmic_indicated_outlook: 'not_meaningful',
      methodology_version: CW_METHODOLOGY_VERSION,
      evidence_sufficiency: 'insufficient',
      observation_window_start_ms: ex.chart_series?.[0]?.ts_ms ?? null,
      observation_window_end_ms: ex.chart_series?.[ex.chart_series.length - 1]?.ts_ms ?? null,
      observed_turns: turns,
      active_models_count: ex.active_models_count,
      catalog_models_count: ex.catalog_models_count,
      distinct_time_buckets: buckets,
      rating_rationale: [
        {
          heading: 'Institutional Credit Thesis',
          body: headline,
          origin: 'algorithmic_conclusion',
        },
      ],
      principal_strengths: [
        `Registered in MEOW/ACC Provider Factory (${ex.catalog_models_count} catalog models; ${ex.wire_protocol}).`,
      ],
      principal_weaknesses: [
        'No statistically defensible live execution history in active surveillance window.',
      ],
      key_credit_risks: [
        'Unverified operational continuity and tail-latency behavior under production coding workloads.',
      ],
      upgrade_triggers: [
        'Accumulate >= 5 verified HEAV3NS-MICRO turns across multiple observation windows to initiate formal rating assignment.',
      ],
      downgrade_triggers: ['Not applicable while classified NR.'],
      analytical_assumptions: [
        `Catalog profile (${ex.billing_hint}, wire dialect ${ex.wire_protocol}) verified via MEOW/ACC Factory registry.`,
      ],
      evidence_limitations: [
        `Observed sample contains ${turns} turns (< 5 minimum evidence threshold). Absence of observed failures never establishes creditworthiness.`,
      ],
      pillars: unassessedPillars,
      behavioral_penalty: penalty,
      structural_caps_applied: ['NR Evidence Sufficiency Gate (< 5 observed turns)'],
      separation: DEFAULT_SEPARATION_NOTE,
      last_decided_at_ms: nowMs,
      last_reviewed_at_ms: nowMs,
      next_review_due_ms: nowMs + 7 * 86_400_000,
    };

    const registry: ProviderRegistryEntry = {
      provider_id: ex.id,
      display_name: ex.display_name,
      monogram: ex.monogram,
      color_hex: ex.color_hex,
      tier: ex.tier,
      tier_label: tierLabel(ex.tier),
      wire_protocol: ex.wire_protocol,
      billing_hint: ex.billing_hint,
      is_local: ex.is_local,
      observed_live: ex.observed_live,
      current_rating: 'NR',
      rating_classification: 'Not Rated',
      grade_category: 'Not Rated',
      status: 'not_rated',
      outlook: 'not_meaningful',
      creditwatch: activeCw,
      authority: 'algorithmic_surveillance',
      committee_override: false,
      algorithmic_indicated_rating: 'NR',
      evidence_sufficiency: 'insufficient',
      observed_turns: turns,
      active_models_count: ex.active_models_count,
      catalog_models_count: ex.catalog_models_count,
      behavioral_notch_penalty: 0,
      pillar_bands: unassessedPillars.map((p) => [p.pillar, p.band]),
      external_evidence_count: activeExt.length,
      active_triggers_count: 0,
      last_action_type: null,
      last_decided_at_ms: nowMs,
      headline_rationale: headline,
    };

    return { opinion, registry, triggers: [] };
  }

  // Scored six-pillar assessment for live observed providers
  const p1ExtDrag = extFor('operational_reliability').reduce(
    (s, e) => s + severityWeight(e.severity),
    0,
  );
  const p1Score = Math.max(0, Math.min(100, ex.verified_ship_rate * 100 - p1ExtDrag));

  const tr = tailRatio ?? 1.6;
  const cv = bucketCv ?? 0.18;
  const p2ExtDrag = extFor('execution_consistency').reduce(
    (s, e) => s + severityWeight(e.severity),
    0,
  );
  const p2Score = Math.max(
    0,
    Math.min(
      100,
      96 -
        Math.min(46, Math.max(0, tr - 1.8) * 11.0) -
        Math.min(34, Math.max(0, cv - 0.22) * 46) -
        (weightedP95 > 30000 ? 14 : weightedP95 > 18000 ? 8 : weightedP95 > 10000 ? 3 : 0) -
        p2ExtDrag,
    ),
  );

  const p3ExtDrag = extFor('infrastructure_resilience').reduce(
    (s, e) => s + severityWeight(e.severity),
    0,
  );
  const concPenalty =
    ex.active_models_count <= 1 && ex.catalog_models_count >= 2 && turns >= 25 ? 4 : 0;
  const p3Score = Math.max(
    0,
    Math.min(
      100,
      56 +
        prefixStability * 26 +
        Math.min(14, ex.avg_kv_cache_hit_rate * 16) +
        (buckets >= 4 ? 8 : buckets >= 2 ? 4 : 0) -
        concPenalty -
        p3ExtDrag,
    ),
  );

  const p4Ext = extFor('commercial_integrity');
  const p4ExtDrag = p4Ext.reduce((s, e) => s + severityWeight(e.severity), 0);
  const hasMaterialPricing = p4Ext.some((e) => ['high', 'critical'].includes(e.severity));
  const wasteTax = ex.failure_waste_tax_pct ?? 0;
  const isUnmeteredCloud = !ex.is_local && (ex.metered_usd_total ?? 0) <= 0.0001;
  const p4Score = ex.is_local
    ? Math.max(0, Math.min(100, 86 + exactMetering * 8 - p4ExtDrag))
    : isUnmeteredCloud
      ? Math.max(0, Math.min(82, 54 + exactMetering * 26 - p4ExtDrag))
      : Math.max(
          0,
          Math.min(100, 56 + exactMetering * 34 - Math.min(30, wasteTax * 0.75) - p4ExtDrag),
        );

  const p5Ext = extFor('platform_governance');
  const p5ExtDrag = p5Ext.reduce((s, e) => s + severityWeight(e.severity), 0);
  const hasGovBreach = p5Ext.some((e) => ['high', 'critical'].includes(e.severity));
  // Earn governance standing strictly from observed wire fidelity & delivery stability;
  // never award free points for documentation links.
  const p5Score = Math.max(
    0,
    Math.min(100, 56 + exactMetering * 12 + ex.verified_ship_rate * 12 - p5ExtDrag),
  );

  let rawPenalty = 0;
  const drivers: string[] = [];
  if (tr >= 6.0) {
    rawPenalty += 2;
    drivers.push(`Severe latency tail whipsaw: p95/p50 at ${tr.toFixed(2)}x.`);
  } else if (tr >= 3.6) {
    rawPenalty += 1;
    drivers.push(`Elevated tail latency expansion: p95/p50 at ${tr.toFixed(2)}x.`);
  }
  if (bucketCv !== null && bucketCv >= 0.42 && buckets >= 2) {
    rawPenalty += bucketCv >= 0.7 && buckets >= 3 ? 2 : 1;
    drivers.push(`Cross-period latency instability (CV ${bucketCv.toFixed(2)}).`);
  }
  const dedupPenalty = Math.min(3, rawPenalty);
  const p6Score = Math.max(
    0,
    Math.min(100, 92 - dedupPenalty * 20 - Math.min(18, Math.max(0, tr - 2.0) * 5)),
  );

  const coreAnchor =
    ex.tier === 'flagship'
      ? p1Score * 0.34 + p2Score * 0.22 + p3Score * 0.16 + p4Score * 0.12 + p5Score * 0.16
      : ex.tier === 'fast_router'
        ? p1Score * 0.28 + p2Score * 0.26 + p3Score * 0.18 + p4Score * 0.18 + p5Score * 0.1
        : ex.tier === 'subscription_hub'
          ? p1Score * 0.32 + p2Score * 0.28 + p3Score * 0.16 + p4Score * 0.1 + p5Score * 0.14
          : p1Score * 0.42 + p2Score * 0.3 + p3Score * 0.2 + p5Score * 0.08;

  let rating: CreditRatingCode =
    coreAnchor >= 90 && p1Score >= 92 && p2Score >= 85 && p3Score >= 76 && p4Score >= 82
      ? 'AAA'
      : coreAnchor >= 83 && p1Score >= 85 && p2Score >= 76
        ? 'AA'
        : coreAnchor >= 75 && p1Score >= 78
          ? 'A'
          : coreAnchor >= 67 && p1Score >= 68
            ? 'BBB'
            : coreAnchor >= 58
              ? 'BB'
              : coreAnchor >= 48
                ? 'B'
                : coreAnchor >= 38
                  ? 'CCC'
                  : coreAnchor >= 28
                    ? 'CC'
                    : coreAnchor >= 18
                      ? 'C'
                      : 'D';

  const caps: string[] = [];
  if (dedupPenalty > 0) {
    rating = downgradeNotches(rating, dedupPenalty);
    caps.push(`Behavioral Volatility Penalty: -${dedupPenalty} notch(es)`);
  }
  if (p1Score < 36 && ratingRank(rating) > ratingRank('D')) {
    rating = 'D';
    caps.push('Weakest-Link Floor: Impaired Operational Reliability caps rating at D');
  } else if (p1Score < 50 && ratingRank(rating) > ratingRank('CCC')) {
    rating = 'CCC';
    caps.push('Weakest-Link Floor: Weak Operational Reliability caps rating at CCC');
  } else if (p1Score < 65 && ratingRank(rating) > ratingRank('BB')) {
    rating = 'BB';
    caps.push('Weakest-Link Floor: Constrained Operational Reliability caps rating at BB');
  }
  if (hasMaterialPricing && ratingRank(rating) > ratingRank('BB')) {
    rating = 'BB';
    caps.push('Commercial Integrity Ceiling: Material pricing discrepancy caps rating at BB');
  }
  if (hasGovBreach && ratingRank(rating) > ratingRank('BBB')) {
    rating = 'BBB';
    caps.push('Platform Governance Ceiling: Breaking API/governance event caps rating at BBB');
  }
  if (sufficiency === 'preliminary' && ratingRank(rating) > ratingRank('BBB')) {
    rating = 'BBB';
    caps.push(`Evidence Sufficiency Cap: ${turns} observed turns (< 20) caps rating at BBB`);
  } else if (sufficiency === 'moderate' && ratingRank(rating) > ratingRank('A')) {
    rating = 'A';
    caps.push(
      `Evidence Sufficiency Cap: Moderate observation depth (${turns} turns, ${buckets} buckets) caps rating at A`,
    );
  }

  const outlook: RatingOutlook =
    rating === 'D'
      ? 'not_meaningful'
      : dedupPenalty >= 2 || hasMaterialPricing || hasGovBreach
        ? 'negative'
        : p1Score >= 86 && p2Score >= 80 && sufficiency !== 'high' && rating !== 'AAA'
          ? 'positive'
          : 'stable';

  const verifiedShipped = ex.verified_shipped_turns ?? ex.completed_turns;
  const pillars: PillarAssessment[] = [
    {
      pillar: 'operational_reliability',
      numeral: 'I',
      title: 'Operational Reliability',
      band: bandFromScore(p1Score),
      signal_score: Math.round(p1Score * 10) / 10,
      primary_origin: 'observed_telemetry',
      contextual_role: 'Primary Structural Floor',
      summary: `Sustained ${(ex.verified_ship_rate * 100).toFixed(1)}% verified completion across ${turns} turns.`,
      key_observations: [
        `Verified ship rate: ${(ex.verified_ship_rate * 100).toFixed(1)}% (${verifiedShipped}/${turns} turns).`,
      ],
      limitations: buckets < 3 ? ['Limited longitudinal bucket depth.'] : [],
      evidence: [
        {
          origin: 'observed_telemetry',
          pillar: 'operational_reliability',
          label: 'Verified Ship Rate',
          value: `${(ex.verified_ship_rate * 100).toFixed(1)}%`,
          detail: `${verifiedShipped} verified shipped / ${turns} total turns.`,
          observed_at_ms: nowMs,
        },
      ],
    },
    {
      pillar: 'execution_consistency',
      numeral: 'II',
      title: 'Execution Consistency',
      band: bandFromScore(p2Score),
      signal_score: Math.round(p2Score * 10) / 10,
      primary_origin: 'derived_indicator',
      contextual_role: 'Predictability Anchor',
      summary: `Tail ratio ${tr.toFixed(2)}x (p50 ${ex.median_p50_ms}ms, p95 ${weightedP95}ms).`,
      key_observations: [
        `Observed p50 ${ex.median_p50_ms}ms vs p95 ${weightedP95}ms (${tr.toFixed(2)}x tail ratio).`,
      ],
      limitations: [],
      evidence: [
        {
          origin: 'derived_indicator',
          pillar: 'execution_consistency',
          label: 'Tail Ratio (p95/p50)',
          value: `${tr.toFixed(2)}x`,
          detail: `Median ${ex.median_p50_ms}ms · p95 ${weightedP95}ms.`,
          observed_at_ms: nowMs,
        },
      ],
    },
    {
      pillar: 'infrastructure_resilience',
      numeral: 'III',
      title: 'Infrastructure Resilience',
      band: bandFromScore(p3Score),
      signal_score: Math.round(p3Score * 10) / 10,
      primary_origin: 'derived_indicator',
      contextual_role: 'Capacity & Prefix Discipline',
      summary: `${(prefixStability * 100).toFixed(1)}% KV prefix stability across ${ex.active_models_count} active model(s).`,
      key_observations: [
        `${ex.active_models_count} active model(s) out of ${ex.catalog_models_count} catalog listings; ${(ex.avg_kv_cache_hit_rate * 100).toFixed(1)}% KV cache hit.`,
      ],
      limitations: ['Private vendor GPU cluster topology is inferred from delivery stability.'],
      evidence: [
        {
          origin: 'observed_telemetry',
          pillar: 'infrastructure_resilience',
          label: 'KV Prefix & Cache Reuse',
          value: `${(prefixStability * 100).toFixed(0)}% stable · ${(ex.avg_kv_cache_hit_rate * 100).toFixed(0)}% cache`,
          detail: `${ex.active_models_count} live models observed.`,
          observed_at_ms: nowMs,
        },
      ],
    },
    {
      pillar: 'commercial_integrity',
      numeral: 'IV',
      title: 'Commercial Integrity',
      band: bandFromScore(p4Score),
      signal_score: Math.round(p4Score * 10) / 10,
      primary_origin: p4Ext.length > 0 ? 'external_evidence' : 'observed_telemetry',
      contextual_role: ex.is_local
        ? 'Zero Vendor Counterparty Risk ($0 Local)'
        : 'Metering & Waste Tax Discipline',
      summary: ex.is_local
        ? 'Local sovereign runtime ($0/tok) eliminates vendor billing counterparty risk.'
        : `Exact token metering at ${(exactMetering * 100).toFixed(1)}% with ${p4Ext.length} external commercial filing(s).`,
      key_observations: [
        `Billing structure: ${ex.billing_hint}; exact metering ${(exactMetering * 100).toFixed(1)}%.`,
      ],
      limitations: ['Private enterprise SLA credit terms require external docket filing.'],
      evidence: [
        {
          origin: 'observed_telemetry',
          pillar: 'commercial_integrity',
          label: 'Exact Token Metering',
          value: `${(exactMetering * 100).toFixed(1)}%`,
          detail: ex.failure_waste_tax_pct != null
            ? `Failure waste tax: ${ex.failure_waste_tax_pct.toFixed(1)}%.`
            : `Billing hint: ${ex.billing_hint}.`,
          observed_at_ms: nowMs,
        },
      ],
    },
    {
      pillar: 'platform_governance',
      numeral: 'V',
      title: 'Platform Governance',
      band: bandFromScore(p5Score),
      signal_score: Math.round(p5Score * 10) / 10,
      primary_origin: p5Ext.length > 0 ? 'external_evidence' : 'observed_telemetry',
      contextual_role: 'API & Versioning Stability',
      summary: `Operates on ${ex.wire_protocol} with ${p5Ext.length} active governance filing(s).`,
      key_observations: [`Wire protocol: ${ex.wire_protocol}.`],
      limitations: ['Governance relies on wire conformance plus analyst-logged notices.'],
      evidence: [
        {
          origin: 'observed_telemetry',
          pillar: 'platform_governance',
          label: 'Wire Dialect',
          value: ex.wire_protocol,
          detail: `${p5Ext.length} active external governance notice(s).`,
          observed_at_ms: nowMs,
        },
      ],
    },
    {
      pillar: 'behavioral_risk',
      numeral: 'VI',
      title: 'Behavioral Risk',
      band: bandFromScore(p6Score),
      signal_score: Math.round(p6Score * 10) / 10,
      primary_origin: 'derived_indicator',
      contextual_role: 'Non-Linear Notch Modifier',
      summary: `Applies -${dedupPenalty} deduplicated notch adjustment based on tail dispersion and bucket variance.`,
      key_observations:
        drivers.length > 0
          ? drivers
          : ['No material behavioral volatility anomalies detected within active corridor.'],
      limitations: [],
      evidence: [
        {
          origin: 'derived_indicator',
          pillar: 'behavioral_risk',
          label: 'Behavioral Penalty',
          value: `-${dedupPenalty} notch(es)`,
          detail: `Tail ratio ${tr.toFixed(2)}x · CV ${bucketCv != null ? bucketCv.toFixed(2) : 'N/A'}.`,
          observed_at_ms: nowMs,
        },
      ],
    },
  ];

  const behavioralPenalty: BehavioralPenaltyAssessment = {
    severity: dedupPenalty === 0 ? 'low' : dedupPenalty === 1 ? 'moderate' : 'high',
    frequency_count: drivers.length,
    duration_buckets: buckets,
    materiality: dedupPenalty > 0 ? 'material' : 'contained',
    recovery_status: 'stable',
    classification: dedupPenalty > 0 ? 'elevated_behavioral_variance' : 'predictable_baseline',
    raw_notch_penalty: rawPenalty,
    deduplicated_notch_penalty: dedupPenalty,
    correlation_dedup_note:
      dedupPenalty === 0
        ? 'No behavioral volatility penalty triggered; execution remains within predictable operating corridors.'
        : 'Standalone latency tail dispersion exceeded predictability thresholds.',
    latency_tail_ratio: tailRatio,
    bucket_latency_cv: bucketCv,
    ship_rate_swing_pct: null,
    drivers,
  };

  const headline = `Algorithmic ${CW_METHODOLOGY_VERSION} assessment indicates ${rating} (${RATING_CLASSIFICATIONS[rating]}) with ${outlook} outlook across ${turns} observed turns (${(ex.verified_ship_rate * 100).toFixed(1)}% ship rate, ${tr.toFixed(2)}x tail ratio, -${dedupPenalty} behavioral notch).`;

  const triggers: SurveillanceTrigger[] = [];
  if (dedupPenalty >= 2 || tr >= 4.5) {
    triggers.push({
      trigger_id: `trig:${ex.id}:volatility`,
      provider_id: ex.id,
      provider_display_name: ex.display_name,
      current_rating: rating,
      suggested_creditwatch: 'negative',
      severity: 'high',
      category: 'Sustained Performance Volatility',
      pillar: 'behavioral_risk',
      origin: 'derived_indicator',
      headline: `${ex.display_name} exhibiting elevated latency tail swings (${tr.toFixed(2)}x p95/p50)`,
      detail: `Median ${ex.median_p50_ms}ms vs p95 ${weightedP95}ms imposes -${dedupPenalty} behavioral notch drag.`,
      metric_badge: `${tr.toFixed(2)}x TAIL`,
      already_on_creditwatch: activeCw !== 'none',
      detected_at_ms: nowMs,
    });
  }
  if (hasMaterialPricing || wasteTax >= 20) {
    triggers.push({
      trigger_id: `trig:${ex.id}:commercial`,
      provider_id: ex.id,
      provider_display_name: ex.display_name,
      current_rating: rating,
      suggested_creditwatch: 'negative',
      severity: 'high',
      category: 'Material Pricing or Waste Tax Discrepancy',
      pillar: 'commercial_integrity',
      origin: hasMaterialPricing ? 'external_evidence' : 'derived_indicator',
      headline: `${ex.display_name} flagged for commercial integrity review`,
      detail: `Failure waste tax ${wasteTax.toFixed(1)}% and ${p4Ext.length} commercial docket filing(s).`,
      metric_badge: hasMaterialPricing ? 'PRICING NOTICE' : `${wasteTax.toFixed(0)}% WASTE`,
      already_on_creditwatch: activeCw !== 'none',
      detected_at_ms: nowMs,
    });
  }
  if (hasGovBreach) {
    triggers.push({
      trigger_id: `trig:${ex.id}:governance`,
      provider_id: ex.id,
      provider_display_name: ex.display_name,
      current_rating: rating,
      suggested_creditwatch: 'developing',
      severity: 'high',
      category: 'Significant API or Governance Event',
      pillar: 'platform_governance',
      origin: 'external_evidence',
      headline: `${ex.display_name} has ${p5Ext.length} material platform governance notice(s)`,
      detail: p5Ext[0]?.headline ?? 'Governance review active.',
      metric_badge: 'GOV EVENT',
      already_on_creditwatch: activeCw !== 'none',
      detected_at_ms: nowMs,
    });
  }

  const opinion: ProviderCreditOpinion = {
    provider_id: ex.id,
    display_name: ex.display_name,
    monogram: ex.monogram,
    color_hex: ex.color_hex,
    tier: ex.tier,
    tier_label: tierLabel(ex.tier),
    wire_protocol: ex.wire_protocol,
    billing_hint: ex.billing_hint,
    is_local: ex.is_local,
    current_rating: rating,
    rating_classification: RATING_CLASSIFICATIONS[rating],
    grade_category: gradeCategory(rating),
    rating_definition: RATING_DEFINITIONS[rating],
    status: 'active',
    outlook,
    creditwatch: activeCw,
    active_creditwatch_case_id: null,
    authority: 'algorithmic_surveillance',
    committee_override: false,
    algorithmic_indicated_rating: rating,
    algorithmic_indicated_outlook: outlook,
    methodology_version: CW_METHODOLOGY_VERSION,
    evidence_sufficiency: sufficiency,
    observation_window_start_ms: ex.chart_series?.[0]?.ts_ms ?? null,
    observation_window_end_ms: ex.chart_series?.[ex.chart_series.length - 1]?.ts_ms ?? null,
    observed_turns: turns,
    active_models_count: ex.active_models_count,
    catalog_models_count: ex.catalog_models_count,
    distinct_time_buckets: buckets,
    rating_rationale: [
      { heading: 'Institutional Credit Thesis', body: headline, origin: 'algorithmic_conclusion' },
      {
        heading: 'Operational & Execution Standing',
        body: `Across ${turns} verified turns (${buckets} chronological bucket(s)), ${ex.display_name} achieved ${(ex.verified_ship_rate * 100).toFixed(1)}% verified completion with p50 ${ex.median_p50_ms}ms and p95 ${weightedP95}ms (${tr.toFixed(2)}x tail ratio).`,
        origin: 'observed_telemetry',
      },
      {
        heading: 'Commercial, Governance & Evidence Integrity',
        body: `Operating on ${ex.wire_protocol} (${ex.billing_hint}) with ${(exactMetering * 100).toFixed(1)}% exact token metering fidelity and '${sufficiency}' evidence sufficiency.`,
        origin: 'derived_indicator',
      },
    ],
    principal_strengths: [
      `Verified ship rate of ${(ex.verified_ship_rate * 100).toFixed(1)}% across ${turns} observed turns.`,
      ex.is_local
        ? 'Zero vendor billing counterparty risk ($0/tok local sovereignty).'
        : `Exact token metering fidelity at ${(exactMetering * 100).toFixed(1)}%.`,
    ],
    principal_weaknesses:
      caps.length > 0
        ? caps
        : ['Residual exposure to upstream capacity surges and unannounced model checkpoint revisions.'],
    key_credit_risks: [
      `Latency regime shift beyond ${(tr + 1.2).toFixed(1)}x p95/p50 would incur behavioral notch erosion.`,
      'Unannounced API breaking changes or pricing schedule divergence.',
    ],
    upgrade_triggers: [
      'Maintain >= 92% verified completion, narrow tail dispersion (<= 2.2x p95/p50), and >= 50 turns across multiple observation windows.',
    ],
    downgrade_triggers: [
      'Sustained ship rate below 75%, p95/p50 tail expansion above 4.0x, or confirmed commercial/governance breach.',
    ],
    analytical_assumptions: [
      'Zero-PII HEAV3NS-MICRO receipts are representative of production coding workloads.',
    ],
    evidence_limitations:
      sufficiency !== 'high'
        ? [`Evidence sufficiency is '${sufficiency}' (${turns} turns); higher grades remain capped.`]
        : ['Private vendor balance-sheet liquidity is outside zero-PII telemetry scope.'],
    pillars,
    behavioral_penalty: behavioralPenalty,
    structural_caps_applied: caps,
    separation: DEFAULT_SEPARATION_NOTE,
    last_decided_at_ms: nowMs,
    last_reviewed_at_ms: nowMs,
    next_review_due_ms: nowMs + 7 * 86_400_000,
  };

  const registry: ProviderRegistryEntry = {
    provider_id: ex.id,
    display_name: ex.display_name,
    monogram: ex.monogram,
    color_hex: ex.color_hex,
    tier: ex.tier,
    tier_label: tierLabel(ex.tier),
    wire_protocol: ex.wire_protocol,
    billing_hint: ex.billing_hint,
    is_local: ex.is_local,
    observed_live: ex.observed_live,
    current_rating: rating,
    rating_classification: RATING_CLASSIFICATIONS[rating],
    grade_category: gradeCategory(rating),
    status: 'active',
    outlook,
    creditwatch: activeCw,
    authority: 'algorithmic_surveillance',
    committee_override: false,
    algorithmic_indicated_rating: rating,
    evidence_sufficiency: sufficiency,
    observed_turns: turns,
    active_models_count: ex.active_models_count,
    catalog_models_count: ex.catalog_models_count,
    behavioral_notch_penalty: dedupPenalty,
    pillar_bands: pillars.map((p) => [p.pillar, p.band]),
    external_evidence_count: activeExt.length,
    active_triggers_count: triggers.length,
    last_action_type: 'assigned',
    last_decided_at_ms: nowMs,
    headline_rationale: headline,
  };

  return { opinion, registry, triggers };
}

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
      ratingRank(b.current_rating) - ratingRank(a.current_rating) ||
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

  const ratedPeers: ComparativePeerRow[] = registry
    .filter((r) => r.current_rating !== 'NR')
    .map((r) => {
      const prof = profilesById[r.provider_id]!.opinion;
      const scored = prof.pillars
        .filter((p) => p.signal_score != null)
        .sort((a, b) => (b.signal_score ?? 0) - (a.signal_score ?? 0));
      const ex = market.exchanges.find((e) => e.id === r.provider_id);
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

  const comparative: ComparativeCreditReport = {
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
        ? `Dispersion spans ${ratingRank(ratedPeers[0]!.current_rating) - ratingRank(ratedPeers[ratedPeers.length - 1]!.current_rating)} notch(es) from ${ratedPeers[0]!.current_rating} to ${ratedPeers[ratedPeers.length - 1]!.current_rating}.`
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
      investment_grade_count: registry.filter((r) => ratingRank(r.current_rating) >= 7).length,
      speculative_grade_count: registry.filter(
        (r) => ratingRank(r.current_rating) >= 2 && ratingRank(r.current_rating) <= 6,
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

function computeLocalTransitions(actions: RatingActionRecord[]) {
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
      const pr = ratingRank(act.previous_rating);
      const nr = ratingRank(act.new_rating);
      summary.net_drift_notches += nr - pr;
      if (pr > 0 && pr < 7 && nr >= 7) summary.rising_stars_count += 1;
    } else if (act.action_type === 'downgraded') {
      summary.total_downgrades += 1;
      const pr = ratingRank(act.previous_rating);
      const nr = ratingRank(act.new_rating);
      summary.net_drift_notches += nr - pr;
      if (pr >= 7 && nr < 7) summary.fallen_angels_count += 1;
    }
  }
  return summary;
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
        : ratingRank(indicated) > ratingRank(prev)
          ? 'upgraded'
          : ratingRank(indicated) < ratingRank(prev)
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
