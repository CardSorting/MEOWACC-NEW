// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import type { CanonicalModelAsset } from '../../rankings/marketTypes';
import {
  formatCompactTokens,
  formatLatencyMs,
  formatUsdPrice,
} from '../../rankings/tokenomics';

function humanizeBottleneck(kind: string): { label: string; tip: string } {
  switch (kind) {
    case 'llm_wait':
      return {
        label: 'Model Wait (LLM Latency)',
        tip: 'Trim oversized prompt context or warm prefix cache to reduce wall-clock inference wait.',
      };
    case 'tool_exec':
      return {
        label: 'Tool Execution',
        tip: 'Batch file reads and parallelize independent tool calls across DAG rounds.',
      };
    case 'approval_wait':
      return {
        label: 'Human Approval Wait',
        tip: 'Shift low-risk read/edit steps to Accept-Edits posture to eliminate idle stalls.',
      };
    case 'cas_overhead':
      return {
        label: 'CAS Snapshot & Undo',
        tip: 'Break broad speculative edits into smaller verified checkpoints.',
      };
    default:
      return {
        label: 'Balanced Execution',
        tip: 'No single stage dominates wall-clock; gains come from higher KV-cache prefix reuse.',
      };
  }
}

/**
 * Chapter 1: Executive Model Thesis Banner ("The 10-Second Read").
 * Synthesizes rank, archetype, confidence, real verified lines shipped, and actionable takeaway.
 */
export function ModelVerdictBanner({
  asset,
  totalObservedAssets,
  fleetMedianP50Ms,
}: {
  asset: CanonicalModelAsset;
  totalObservedAssets: number;
  fleetMedianP50Ms: number;
}) {
  const yieldPct =
    asset.raw_token_volume > 0
      ? (asset.verified_token_cap / asset.raw_token_volume) * 100
      : 0;
  const tokensPerShip =
    asset.completed_turns > 0
      ? Math.round(asset.raw_token_volume / asset.completed_turns)
      : null;
  const tailRatio =
    asset.p50_ms > 0 && asset.p95_ms > 0 ? asset.p95_ms / asset.p50_ms : null;
  const bottleneck = humanizeBottleneck(asset.dominant_bottleneck);

  // Anatomy of One Average Turn (human-scale pedagogy)
  const turnsDenom = Math.max(1, asset.turns);
  const avgFreshPerTurn = Math.round(asset.fresh_prompt_tokens / turnsDenom);
  const avgCachedPerTurn = Math.round(asset.cached_prompt_tokens / turnsDenom);
  const avgOutPerTurn = Math.round(asset.completion_tokens / turnsDenom);
  const avgTotalPerTurn = Math.max(1, avgFreshPerTurn + avgCachedPerTurn + avgOutPerTurn);
  const readWriteRatio =
    asset.completion_tokens > 0
      ? (asset.fresh_prompt_tokens + asset.cached_prompt_tokens) / asset.completion_tokens
      : 0;
  const linesPerVerifiedShip =
    asset.completed_turns > 0 && asset.verified_lines_changed > 0
      ? Math.round(asset.verified_lines_changed / asset.completed_turns)
      : null;

  return (
    <section
      id="chapter-thesis"
      className="cmc-plate cmc-story-verdict cmc-story-anchor"
      aria-label="Model executive thesis"
    >
      <div className="cmc-story-verdict__top">
        <div className="cmc-story-verdict__badges">
          <span className="cmc-tag cmc-tag--local">{asset.archetype}</span>
          <span className="cmc-tag">
            {asset.confidence_tier} · {Math.round(asset.sample_confidence * 100)}% conf ({asset.turns}{' '}
            turns)
          </span>
          <span className="cmc-tag cmc-tag--venues">
            #{asset.rank_verified_cap} of {Math.max(1, totalObservedAssets)} ·{' '}
            {asset.verified_cap_share_pct.toFixed(1)}% fleet cap
          </span>
        </div>
        <span className="cmc-cell-sub">
          Exact Metering {Math.round(asset.exact_token_metering_rate * 100)}%
        </span>
      </div>

      <p className="cmc-story-verdict__prose">
        <strong>{asset.display_name}</strong> ships{' '}
        <strong style={{ color: '#5ce67e' }}>
          {(asset.verified_ship_rate * 100).toFixed(1)}%
        </strong>{' '}
        of coding turns ({asset.completed_turns}/{asset.turns} verified
        {asset.verified_lines_changed > 0
          ? ` · ${asset.verified_lines_changed.toLocaleString()} verified lines`
          : ''}
        ) on{' '}
        <strong>
          {asset.billing_mode === 'subscription'
            ? 'a flat Subscription Seat'
            : asset.is_local
              ? 'Local $0 Sovereign hardware'
              : asset.best_unit_ship_cost_usd != null
                ? `${formatUsdPrice(asset.best_unit_ship_cost_usd, 'metered')} per verified ship`
                : asset.billing_badge}
        </strong>
        . {asset.take_home}
      </p>

      <div className="cmc-story-kpi-strip">
        <div className="cmc-story-kpi">
          <span className="cmc-story-kpi__label">Verified Cap Yield</span>
          <strong className="cmc-story-kpi__val">{yieldPct.toFixed(1)}%</strong>
          <small className="cmc-story-kpi__why">
            {formatCompactTokens(asset.verified_token_cap)} vTOK kept from{' '}
            {formatCompactTokens(asset.raw_token_volume)} raw
          </small>
        </div>

        <div className="cmc-story-kpi">
          <span className="cmc-story-kpi__label">Code Output Efficiency</span>
          <strong className="cmc-story-kpi__val">
            {asset.tokens_per_verified_line != null
              ? `${Math.round(asset.tokens_per_verified_line).toLocaleString()} tok/ln`
              : tokensPerShip != null
                ? `${formatCompactTokens(tokensPerShip)}/ship`
                : '—'}
          </strong>
          <small className="cmc-story-kpi__why">
            {asset.verified_lines_changed > 0
              ? `${asset.verified_lines_changed.toLocaleString()} verified lines shipped`
              : 'Measured across completed turns'}
          </small>
        </div>

        <div className="cmc-story-kpi">
          <span className="cmc-story-kpi__label">KV-Cache &amp; Prefix</span>
          <strong className="cmc-story-kpi__val">
            {(asset.kv_cache_hit_rate * 100).toFixed(1)}% hit
          </strong>
          <small className="cmc-story-kpi__why">
            {Math.round(asset.kv_prefix_stability_rate * 100)}% prefix stability across turns
          </small>
        </div>

        <div className="cmc-story-kpi">
          <span className="cmc-story-kpi__label">Bottleneck &amp; Tail</span>
          <strong className="cmc-story-kpi__val">{bottleneck.label.split(' ')[0]}</strong>
          <small className="cmc-story-kpi__why">
            {formatLatencyMs(asset.p50_ms)} p50
            {tailRatio != null ? ` · ${tailRatio.toFixed(1)}× p95 tail` : ''}
            {fleetMedianP50Ms > 0 ? ` (fleet ${formatLatencyMs(fleetMedianP50Ms)})` : ''}
          </small>
        </div>
      </div>

      {/* Anatomy of One Average Coding Turn */}
      <div className="cmc-turn-anatomy">
        <div className="cmc-turn-anatomy__head">
          <span>
            Anatomy of One Average Turn ({formatCompactTokens(avgTotalPerTurn)} tok/turn
            {readWriteRatio > 0 ? ` · ${readWriteRatio.toFixed(0)}:1 prompt-to-output` : ''})
          </span>
          {linesPerVerifiedShip != null && (
            <strong>~{linesPerVerifiedShip.toLocaleString()} verified lines / ship</strong>
          )}
        </div>
        <div
          className="cmc-turn-anatomy__bar"
          role="img"
          aria-label={`Average turn: ${formatCompactTokens(avgCachedPerTurn)} cached prompt, ${formatCompactTokens(avgFreshPerTurn)} fresh prompt, ${formatCompactTokens(avgOutPerTurn)} completion tokens`}
        >
          {avgCachedPerTurn > 0 && (
            <span
              style={{
                width: `${(avgCachedPerTurn / avgTotalPerTurn) * 100}%`,
                background: '#30d158',
              }}
              title={`Cached prompt: ${formatCompactTokens(avgCachedPerTurn)} tok/turn`}
            />
          )}
          {avgFreshPerTurn > 0 && (
            <span
              style={{
                width: `${(avgFreshPerTurn / avgTotalPerTurn) * 100}%`,
                background: '#4c73ff',
              }}
              title={`Fresh prompt: ${formatCompactTokens(avgFreshPerTurn)} tok/turn`}
            />
          )}
          {avgOutPerTurn > 0 && (
            <span
              style={{
                width: `${Math.max(2.5, (avgOutPerTurn / avgTotalPerTurn) * 100)}%`,
                background: '#ff4fa3',
              }}
              title={`Completion output: ${formatCompactTokens(avgOutPerTurn)} tok/turn`}
            />
          )}
        </div>
        <div className="cmc-turn-anatomy__legend">
          <span>
            <i style={{ background: '#30d158' }} /> Cached Input{' '}
            <strong>{formatCompactTokens(avgCachedPerTurn)}</strong>
          </span>
          <span>
            <i style={{ background: '#4c73ff' }} /> Fresh Input{' '}
            <strong>{formatCompactTokens(avgFreshPerTurn)}</strong>
          </span>
          <span>
            <i style={{ background: '#ff4fa3' }} /> Output{' '}
            <strong>{formatCompactTokens(avgOutPerTurn)}</strong>
          </span>
        </div>
      </div>
    </section>
  );
}

/**
 * Chapter 2: Interactive Valuation Waterfall Bridge ("How Raw Tokens Become Verified Token Cap").
 * Teaches MEOW/ACC's signature Verified Token Cap formula visually with the model's exact live numbers.
 */
export function TokenomicsValuationWaterfall({
  asset,
}: {
  asset: CanonicalModelAsset;
}) {
  const [activeStep, setActiveStep] = useState<number>(3);

  const steps = useMemo(() => {
    const raw = Math.max(1, asset.raw_token_volume);
    const hasVenues = asset.venues.length > 0;
    const shippedTokens = hasVenues
      ? Math.min(
          raw,
          Math.round(
            asset.venues.reduce(
              (acc, v) => acc + v.raw_token_volume * Math.min(1, Math.max(0, v.verified_ship_rate)),
              0,
            ),
          ),
        )
      : Math.round(raw * asset.verified_ship_rate);
    const shipDiscount = Math.max(0, raw - shippedTokens);
    const verifiedCap = asset.verified_token_cap;
    const velMult =
      shippedTokens > 0 && verifiedCap > 0
        ? verifiedCap / shippedTokens
        : 0.5 + 0.5 * (Math.min(100, Math.max(0, asset.zenith_velocity_score)) / 100);
    const velDiscount = Math.max(0, shippedTokens - verifiedCap);
    const effectiveShipPct = (shippedTokens / raw) * 100;

    return [
      {
        idx: 0,
        short: '1. Raw Volume',
        displayValue: `${formatCompactTokens(raw)} tok`,
        subValue: '100% baseline',
        pctOfRaw: 100,
        color: '#4c73ff',
        headline: `${formatCompactTokens(raw)} total prompt + completion tokens processed`,
        lesson:
          'Naive leaderboards rank solely by raw tokens, which rewards verbose retry loops and unshipped thrashing.',
      },
      {
        idx: 1,
        short: '2. Ship-Rate Gate',
        displayValue: `${formatCompactTokens(shippedTokens)} tok`,
        subValue: `−${formatCompactTokens(shipDiscount)} unshipped`,
        pctOfRaw: effectiveShipPct,
        color: '#38bdf8',
        headline: `${formatCompactTokens(shippedTokens)} tokens survived the ${effectiveShipPct.toFixed(1)}% token-weighted verified ship gate (−${formatCompactTokens(shipDiscount)} unshipped)`,
        lesson:
          asset.failure_waste_tax_pct != null
            ? `${asset.failure_waste_tax_pct.toFixed(1)}% of turns failed CI gates, errored, or triggered CAS undo rollbacks and are stripped from market cap.`
            : 'Tokens burned on failed CI gates or CAS rollbacks are stripped before ranking.',
      },
      {
        idx: 2,
        short: '3. Velocity Weight',
        displayValue: `×${velMult.toFixed(2)} mult`,
        subValue: `−${formatCompactTokens(velDiscount)} drag`,
        pctOfRaw: Math.max(18, velMult * 100),
        color: '#ffb340',
        headline: `×${velMult.toFixed(3)} execution velocity multiplier (−${formatCompactTokens(velDiscount)} latency/cache discount)`,
        lesson: `Velocity score (${asset.zenith_velocity_score.toFixed(1)}/100) maps to a 0.50×–1.00× discipline multiplier so fast, cache-warm models outrank slow burners.`,
      },
      {
        idx: 3,
        short: '4. Verified Cap',
        displayValue: `${formatCompactTokens(verifiedCap)} vTOK`,
        subValue: `${((verifiedCap / raw) * 100).toFixed(1)}% retained`,
        pctOfRaw: (verifiedCap / raw) * 100,
        color: '#30d158',
        headline: `${formatCompactTokens(verifiedCap)} vTOK final Verified Token Cap (#${asset.rank_verified_cap} · ${asset.verified_cap_share_pct.toFixed(1)}% fleet share)`,
        lesson:
          asset.cap_inversion_delta > 0
            ? `Cap Inversion: climbs +${asset.cap_inversion_delta} ranks above its Raw Volume rank (#${asset.rank_raw_cap}).`
            : asset.cap_inversion_delta < 0
              ? `Cap Inversion: drops ${asset.cap_inversion_delta} ranks below its Raw Volume rank (#${asset.rank_raw_cap}).`
              : `Aligned at #${asset.rank_verified_cap} under both Verified Cap and Raw Volume.`,
      },
    ];
  }, [asset]);

  const focused = steps[activeStep] ?? steps[3];

  return (
    <section
      id="chapter-waterfall"
      className="cmc-plate cmc-story-anchor"
      aria-label="How Verified Token Cap is calculated"
    >
      <div className="cmc-plate__head">
        <div>
          <h2 className="cmc-plate__title">
            How Raw Tokens Become Verified Token Cap (vTOK)
          </h2>
          <p className="cmc-story-sub">
            Click or hover any step in the valuation bridge to see where {asset.display_name} keeps
            or loses effective market cap.
          </p>
        </div>
        <span className="cmc-plate__badge cmc-plate__badge--up">
          {((asset.verified_token_cap / Math.max(1, asset.raw_token_volume)) * 100).toFixed(1)}%
          Retained
        </span>
      </div>

      <div className="cmc-waterfall-grid" role="list">
        {steps.map((s) => {
          const isFocused = s.idx === activeStep;
          return (
            <button
              key={s.short}
              type="button"
              className={`cmc-waterfall-step ${isFocused ? 'is-active' : ''}`}
              onMouseEnter={() => setActiveStep(s.idx)}
              onFocus={() => setActiveStep(s.idx)}
              onClick={() => setActiveStep(s.idx)}
            >
              <span className="cmc-waterfall-step__head">{s.short}</span>
              <div className="cmc-waterfall-step__bar-wrap">
                <div
                  className="cmc-waterfall-step__bar"
                  style={{
                    height: `${Math.max(12, Math.min(100, s.pctOfRaw))}%`,
                    background: s.color,
                  }}
                />
              </div>
              <strong className="cmc-waterfall-step__val">{s.displayValue}</strong>
              <small className="cmc-waterfall-step__pct">{s.subValue}</small>
            </button>
          );
        })}
      </div>

      <div className="cmc-story-callout" style={{ borderLeftColor: focused.color }}>
        <strong>{focused.headline}</strong>
        <p>{focused.lesson}</p>
      </div>
    </section>
  );
}

/**
 * Chapter 3: 5-Pillar Velocity Score Dissection + Automated Biggest-Lever Coaching Callout.
 */
export function VelocityPillarDissection({
  asset,
  fleetAssets,
}: {
  asset: CanonicalModelAsset;
  fleetAssets: CanonicalModelAsset[];
}) {
  const sb = asset.score_breakdown;

  const pillars = useMemo(() => {
    const fleetAvg = (pick: (a: CanonicalModelAsset) => number) =>
      fleetAssets.length > 0
        ? fleetAssets.reduce((s, a) => s + pick(a), 0) / fleetAssets.length
        : 0;

    return [
      {
        id: 'ship',
        label: 'Verified Ship Reliability',
        pts: sb.verified_ship_pts,
        max: 35,
        fleetPts: fleetAvg((a) => a.score_breakdown.verified_ship_pts),
        color: '#30d158',
        detail: `${(asset.verified_ship_rate * 100).toFixed(1)}% of turns completed cleanly without CI failure or CAS rollback.`,
        lever: 'Tighten prompt specs or enable incremental checkpoints to raise first-pass ship rate.',
      },
      {
        id: 'cache',
        label: 'KV-Cache Discipline',
        pts: sb.cache_discipline_pts,
        max: 20,
        fleetPts: fleetAvg((a) => a.score_breakdown.cache_discipline_pts),
        color: '#ff4fa3',
        detail: `${(asset.kv_cache_hit_rate * 100).toFixed(1)}% prompt-cache hit rate with ${Math.round(asset.kv_prefix_stability_rate * 100)}% prefix stability.`,
        lever: 'Keep system instructions & repo map pinned at the top of the prompt to capture higher KV-cache reuse.',
      },
      {
        id: 'speed',
        label: 'Wall-Clock Responsiveness',
        pts: sb.responsiveness_pts,
        max: 20,
        fleetPts: fleetAvg((a) => a.score_breakdown.responsiveness_pts),
        color: '#ffb340',
        detail: `${formatLatencyMs(asset.p50_ms)} median turn time (${formatLatencyMs(asset.p95_ms)} p95 tail).`,
        lever: 'Trim cold context window payload or route quick edits to a lower-latency peer model.',
      },
      {
        id: 'dag',
        label: 'DAG Tool Parallelism',
        pts: sb.dag_parallelism_pts,
        max: 15,
        fleetPts: fleetAvg((a) => a.score_breakdown.dag_parallelism_pts),
        color: '#4c73ff',
        detail: 'Measures concurrent file reads and parallel tool execution across multi-step turns.',
        lever: 'Encourage batched read-only inspection calls before writing diffs.',
      },
      {
        id: 'hygiene',
        label: 'Low-Friction Hygiene',
        pts: sb.low_friction_pts,
        max: 15,
        fleetPts: fleetAvg((a) => a.score_breakdown.low_friction_pts),
        color: '#38bdf8',
        detail: 'Low approval stalls, retries, and stale-file collisions per 100 turns.',
        lever: 'Maintain clean workspace git state and pre-approved safe read commands.',
      },
    ];
  }, [asset, fleetAssets, sb]);

  const biggestOpportunity = useMemo(() => {
    return [...pillars].sort((a, b) => b.max - b.pts - (a.max - a.pts))[0];
  }, [pillars]);

  return (
    <section
      id="chapter-anatomy"
      className="cmc-plate cmc-story-anchor"
      aria-label="5-Pillar Velocity Score Dissection"
    >
      <div className="cmc-plate__head">
        <div>
          <h2 className="cmc-plate__title">
            5-Pillar Velocity Anatomy ({asset.zenith_velocity_score.toFixed(1)} / 100)
          </h2>
          <p className="cmc-story-sub">
            Filled bar shows {asset.display_name}; white vertical tick marks the observed fleet
            average.
          </p>
        </div>
        <span className="cmc-plate__badge cmc-plate__badge--neutral">
          Biggest Gap: {biggestOpportunity.label.split(' ')[0]}
        </span>
      </div>

      <div className="cmc-dissection-list">
        {pillars.map((p) => {
          const pct = Math.min(100, Math.max(0, (p.pts / p.max) * 100));
          const fleetPct = Math.min(100, Math.max(0, (p.fleetPts / p.max) * 100));
          const headroom = Math.max(0, p.max - p.pts);
          return (
            <div key={p.id} className="cmc-dissection-row">
              <div className="cmc-dissection-row__head">
                <span className="cmc-dissection-row__title">{p.label}</span>
                <span className="cmc-dissection-row__pts">
                  <strong>{p.pts.toFixed(1)}</strong> / {p.max} pts
                  {headroom >= 4 && <small> (+{headroom.toFixed(1)} headroom)</small>}
                </span>
              </div>
              <div className="cmc-dissection-track">
                <div
                  className="cmc-dissection-fill"
                  style={{ width: `${pct}%`, background: p.color }}
                />
                {fleetAssets.length > 1 && (
                  <span
                    className="cmc-dissection-fleet-pin"
                    style={{ left: `${fleetPct}%` }}
                    title={`Fleet average: ${p.fleetPts.toFixed(1)} / ${p.max} pts`}
                  />
                )}
              </div>
              <p className="cmc-dissection-row__detail">{p.detail}</p>
            </div>
          );
        })}
      </div>

      <div className="cmc-story-callout" style={{ borderLeftColor: biggestOpportunity.color }}>
        <strong>
          Highest-ROI Optimization Lever (+{(biggestOpportunity.max - biggestOpportunity.pts).toFixed(1)}{' '}
          pts available in {biggestOpportunity.label})
        </strong>
        <p>{biggestOpportunity.lever}</p>
      </div>
    </section>
  );
}

/**
 * Chapter 4: 40-Turn Engineering Workday Simulation & Latency Envelope Visual.
 */
export function WorkdayAndLatencyStory({
  asset,
  fleetAssets,
}: {
  asset: CanonicalModelAsset;
  fleetAssets: CanonicalModelAsset[];
}) {
  const wd = asset.workday_40_turns;
  const shipped = Math.min(40, Math.max(0, Math.round(wd.expected_shipped_turns)));
  const unshipped = Math.max(0, 40 - shipped);
  const maxLatencyScale = Math.max(
    asset.p95_ms || asset.p50_ms || 10_000,
    ...fleetAssets.map((a) => a.p95_ms || a.p50_ms),
    10_000,
  );
  const p50Pct = Math.min(100, (asset.p50_ms / maxLatencyScale) * 100);
  const p95Pct = Math.min(100, (Math.max(asset.p95_ms, asset.p50_ms) / maxLatencyScale) * 100);
  const fastestPeer = [...fleetAssets]
    .filter((a) => a.p50_ms > 0)
    .sort((a, b) => a.p50_ms - b.p50_ms)[0];

  return (
    <section
      id="chapter-workday"
      className="cmc-plate cmc-story-anchor"
      aria-label="40-Turn Workday and Latency Envelope"
    >
      <div className="cmc-plate__head">
        <div>
          <h2 className="cmc-plate__title">
            What a 40-Turn Coding Day Feels Like on {asset.display_name}
          </h2>
          <p className="cmc-story-sub">
            Translates raw ship rate and p50/p95 latency into tangible developer outcomes over a
            standard 40-turn workday.
          </p>
        </div>
        <span className="cmc-plate__badge cmc-plate__badge--up">
          {shipped} / 40 Verified Ships
        </span>
      </div>

      {/* 40-Turn Visual Waffle Strip */}
      <div className="cmc-waffle" role="img" aria-label={`${shipped} verified shipped turns and ${unshipped} retry or unshipped turns out of 40`}>
        {Array.from({ length: 40 }, (_, i) => (
          <span
            key={i}
            className={`cmc-waffle__cell ${i < shipped ? 'is-shipped' : 'is-retry'}`}
          />
        ))}
      </div>

      <div className="cmc-waffle-legend">
        <span>
          <i style={{ background: '#30d158' }} /> {shipped} Verified Ships
        </span>
        <span>
          <i style={{ background: '#ff5c7c' }} /> {unshipped} Retries / Unshipped
        </span>
        <span>
          Total Wait: <strong>{wd.total_wait_minutes.toFixed(1)} min / day</strong>
        </span>
        <span>
          Interruptions: <strong>{wd.expected_interruptions}</strong>
        </span>
      </div>

      {/* Latency p50 -> p95 Whisker Range */}
      <div className="cmc-whisker-box">
        <div className="cmc-whisker-head">
          <span>Turn Latency Envelope (Median p50 → Worst-Case p95 Tail)</span>
          <strong>
            {formatLatencyMs(asset.p50_ms)} → {formatLatencyMs(asset.p95_ms)}
          </strong>
        </div>
        <div className="cmc-whisker-track">
          <div
            className="cmc-whisker-range"
            style={{
              left: `${Math.max(1, p50Pct)}%`,
              width: `${Math.max(2, p95Pct - p50Pct)}%`,
            }}
          />
          <span
            className="cmc-whisker-dot cmc-whisker-dot--p50"
            style={{ left: `${Math.max(1, p50Pct)}%` }}
            title={`Median p50: ${formatLatencyMs(asset.p50_ms)}`}
          />
          <span
            className="cmc-whisker-dot cmc-whisker-dot--p95"
            style={{ left: `${Math.min(99, p95Pct)}%` }}
            title={`Tail p95: ${formatLatencyMs(asset.p95_ms)}`}
          />
        </div>
        <div className="cmc-plate__foot" style={{ marginTop: 4 }}>
          <span>
            Median p50 <strong>{formatLatencyMs(asset.p50_ms)}</strong>
          </span>
          <span>
            Tail p95 <strong>{formatLatencyMs(asset.p95_ms)}</strong>
          </span>
          {fastestPeer && fastestPeer.slug !== asset.slug && (
            <span>
              Fastest peer:{' '}
              <Link
                href={`/models/${fastestPeer.slug}`}
                style={{ color: '#ff8bc3', textDecoration: 'none', fontWeight: 700 }}
              >
                {fastestPeer.display_name} ({formatLatencyMs(fastestPeer.p50_ms)})
              </Link>
            </span>
          )}
        </div>
      </div>
    </section>
  );
}
