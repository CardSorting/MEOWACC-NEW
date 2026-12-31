// [LAYER: UI]
/**
 * Six-pillar deterministic exchange evaluation under `CW-METH-2026.1`.
 * Derives every indicator strictly from verified `ProviderExchangeEntry` telemetry
 * and analyst-logged external evidence.
 */

import type { ProviderExchangeEntry } from '../rankings/marketTypes';
import type {
  BehavioralPenaltyAssessment,
  CreditRatingCode,
  CreditWatchDirection,
  EvidenceSufficiency,
  ExternalEvidenceRecord,
  PillarAssessment,
  PillarId,
  ProviderCreditOpinion,
  ProviderRegistryEntry,
  RatingOutlook,
  SurveillanceTrigger,
} from './types';
import {
  CW_METHODOLOGY_VERSION,
  DEFAULT_SEPARATION_NOTE,
  RATING_CLASSIFICATIONS,
  RATING_DEFINITIONS,
  bandFromScore,
  computeRatingRank,
  downgradeNotches,
  gradeCategory,
  severityWeight,
  tierLabel,
} from './fallbackCatalog';

export function evaluateExchangeLocally(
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
  if (p1Score < 36 && computeRatingRank(rating) > computeRatingRank('D')) {
    rating = 'D';
    caps.push('Weakest-Link Floor: Impaired Operational Reliability caps rating at D');
  } else if (p1Score < 50 && computeRatingRank(rating) > computeRatingRank('CCC')) {
    rating = 'CCC';
    caps.push('Weakest-Link Floor: Weak Operational Reliability caps rating at CCC');
  } else if (p1Score < 65 && computeRatingRank(rating) > computeRatingRank('BB')) {
    rating = 'BB';
    caps.push('Weakest-Link Floor: Constrained Operational Reliability caps rating at BB');
  }
  if (hasMaterialPricing && computeRatingRank(rating) > computeRatingRank('BB')) {
    rating = 'BB';
    caps.push('Commercial Integrity Ceiling: Material pricing discrepancy caps rating at BB');
  }
  if (hasGovBreach && computeRatingRank(rating) > computeRatingRank('BBB')) {
    rating = 'BBB';
    caps.push('Platform Governance Ceiling: Breaking API/governance event caps rating at BBB');
  }
  if (sufficiency === 'preliminary' && computeRatingRank(rating) > computeRatingRank('BBB')) {
    rating = 'BBB';
    caps.push(`Evidence Sufficiency Cap: ${turns} observed turns (< 20) caps rating at BBB`);
  } else if (sufficiency === 'moderate' && computeRatingRank(rating) > computeRatingRank('A')) {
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
          detail:
            ex.failure_waste_tax_pct != null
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
