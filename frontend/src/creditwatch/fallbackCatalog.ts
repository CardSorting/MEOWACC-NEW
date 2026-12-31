// [LAYER: UI]
/**
 * Institutional rating scale catalog, methodology specification, and deterministic
 * helper primitives shared by the client-side `CW-METH-2026.1` fallback modules.
 */

import type {
  AnalyticalSeparationNote,
  CreditRatingCode,
  MethodologySpec,
  PillarBand,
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

export function computeRatingRank(code: CreditRatingCode): number {
  return RATING_RANKS[code] ?? 0;
}

export function gradeCategory(code: CreditRatingCode): string {
  if (code === 'NR') return 'Not Rated';
  if (code === 'D') return 'Default';
  return computeRatingRank(code) >= 7 ? 'Investment Grade' : 'Speculative Grade';
}

export function downgradeNotches(code: CreditRatingCode, notches: number): CreditRatingCode {
  if (code === 'NR') return 'NR';
  const next = Math.max(1, computeRatingRank(code) - notches);
  return RANK_TO_RATING[next] ?? 'D';
}

export function bandFromScore(score: number): PillarBand {
  if (score >= 88) return 'prime';
  if (score >= 76) return 'strong';
  if (score >= 63) return 'adequate';
  if (score >= 50) return 'constrained';
  if (score >= 36) return 'weak';
  return 'impaired';
}

export function pseudoDigest(seed: string): string {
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

export function tierLabel(tier: string): string {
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

export function severityWeight(sev: string): number {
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
      credit_rank: computeRatingRank(code),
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
