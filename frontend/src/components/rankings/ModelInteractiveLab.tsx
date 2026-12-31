// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import type { CanonicalModelAsset } from '../../rankings/marketTypes';
import { formatCompactTokens, formatLatencyMs } from '../../rankings/tokenomics';

interface RadarAxis {
  id: string;
  label: string;
  short: string;
  max: number;
  extract: (a: CanonicalModelAsset) => number;
}

const RADAR_AXES: RadarAxis[] = [
  {
    id: 'ship',
    label: 'Ship Reliability',
    short: 'Ship %',
    max: 35,
    extract: (a) => a.score_breakdown.verified_ship_pts,
  },
  {
    id: 'cache',
    label: 'KV-Cache',
    short: 'Cache',
    max: 20,
    extract: (a) => a.score_breakdown.cache_discipline_pts,
  },
  {
    id: 'speed',
    label: 'Responsiveness',
    short: 'Speed',
    max: 20,
    extract: (a) => a.score_breakdown.responsiveness_pts,
  },
  {
    id: 'dag',
    label: 'DAG Parallel',
    short: 'DAG',
    max: 15,
    extract: (a) => a.score_breakdown.dag_parallelism_pts,
  },
  {
    id: 'hygiene',
    label: 'Low Friction',
    short: 'Hygiene',
    max: 15,
    extract: (a) => a.score_breakdown.low_friction_pts,
  },
];

function polarPoint(cx: number, cy: number, r: number, axisIdx: number, count: number) {
  const angle = -Math.PI / 2 + (axisIdx * 2 * Math.PI) / count;
  return {
    x: cx + r * Math.cos(angle),
    y: cy + r * Math.sin(angle),
  };
}

function buildPolygonPath(
  values01: number[],
  cx: number,
  cy: number,
  maxR: number,
): string {
  return values01
    .map((v, i) => {
      const pt = polarPoint(cx, cy, Math.max(0.08, Math.min(1, v)) * maxR, i, values01.length);
      return `${i === 0 ? 'M' : 'L'}${pt.x.toFixed(1)},${pt.y.toFixed(1)}`;
    })
    .join(' ') + ' Z';
}

/**
 * Interactive 5-Axis Peer & Fleet Radar Comparison.
 * Overlays the current model against the fleet average and any selectable observed peer.
 */
export function ModelPeerRadarCard({
  asset,
  fleetAssets,
}: {
  asset: CanonicalModelAsset;
  fleetAssets: CanonicalModelAsset[];
}) {
  const peers = useMemo(
    () => fleetAssets.filter((a) => a.slug !== asset.slug),
    [fleetAssets, asset.slug],
  );
  const [selectedPeerSlug, setSelectedPeerSlug] = useState<string>(
    () => peers[0]?.slug ?? '',
  );

  const peer = useMemo(
    () => peers.find((p) => p.slug === selectedPeerSlug) ?? peers[0] ?? null,
    [peers, selectedPeerSlug],
  );

  const cx = 162;
  const cy = 132;
  const maxR = 80;

  const assetFracs = useMemo(
    () => RADAR_AXES.map((ax) => Math.min(1, Math.max(0, ax.extract(asset) / ax.max))),
    [asset],
  );

  const fleetFracs = useMemo(() => {
    if (fleetAssets.length === 0) return RADAR_AXES.map(() => 0.5);
    return RADAR_AXES.map((ax) => {
      const avg =
        fleetAssets.reduce((s, a) => s + ax.extract(a), 0) / fleetAssets.length;
      return Math.min(1, Math.max(0, avg / ax.max));
    });
  }, [fleetAssets]);

  const peerFracs = useMemo(
    () =>
      peer
        ? RADAR_AXES.map((ax) => Math.min(1, Math.max(0, ax.extract(peer) / ax.max)))
        : null,
    [peer],
  );

  const assetPath = buildPolygonPath(assetFracs, cx, cy, maxR);
  const fleetPath = buildPolygonPath(fleetFracs, cx, cy, maxR);
  const peerPath = peerFracs ? buildPolygonPath(peerFracs, cx, cy, maxR) : null;

  return (
    <section className="cmc-plate" aria-label="Fleet Peer Capability Radar">
      <div className="cmc-plate__head">
        <div>
          <h2 className="cmc-plate__title">
            Fleet Capability Shape vs {peer ? peer.display_name : 'Fleet Average'}
          </h2>
          <p className="cmc-story-sub">
            Normalized 0–100% profile across all 5 scoring axes. Select any peer to overlay its
            real telemetry footprint.
          </p>
        </div>
        {peer && (
          <Link
            href={`/compare?a=${asset.slug}&b=${peer.slug}`}
            className="cmc-plate__badge cmc-plate__badge--neutral cmc-plate__badge-link"
          >
            Full Diff →
          </Link>
        )}
      </div>

      {peers.length > 0 && (
        <div className="cmc-radar-peers" role="tablist" aria-label="Overlay peer model">
          <span className="cmc-radar-peers__label">Overlay peer:</span>
          {peers.map((p) => {
            const active = peer?.slug === p.slug;
            return (
              <button
                key={p.slug}
                type="button"
                role="tab"
                aria-selected={active}
                className={`cmc-radar-peer-btn ${active ? 'is-active' : ''}`}
                onClick={() => setSelectedPeerSlug(p.slug)}
              >
                {p.display_name}
                <small>{p.zenith_velocity_score.toFixed(1)}</small>
              </button>
            );
          })}
        </div>
      )}

      <div className="cmc-radar-layout">
        <div className="cmc-radar-svg-wrap">
          <svg
            viewBox="0 0 324 264"
            width="304"
            height="248"
            style={{ overflow: 'visible', maxWidth: '100%', height: 'auto' }}
            role="img"
            aria-label={`${asset.display_name} 5-axis radar chart`}
          >
            {/* Concentric pentagon rings */}
            {[0.25, 0.5, 0.75, 1].map((ring) => (
              <path
                key={ring}
                d={buildPolygonPath(
                  RADAR_AXES.map(() => ring),
                  cx,
                  cy,
                  maxR,
                )}
                fill="none"
                stroke="rgba(169, 185, 255, 0.16)"
                strokeWidth="1"
              />
            ))}

            {/* Spokes and labels */}
            {RADAR_AXES.map((ax, i) => {
              const tip = polarPoint(cx, cy, maxR, i, RADAR_AXES.length);
              const lbl = polarPoint(cx, cy, maxR + 22, i, RADAR_AXES.length);
              const anchor =
                Math.abs(lbl.x - cx) < 12
                  ? 'middle'
                  : lbl.x > cx
                    ? 'start'
                    : 'end';
              return (
                <g key={ax.id}>
                  <line
                    x1={cx}
                    y1={cy}
                    x2={tip.x}
                    y2={tip.y}
                    stroke="rgba(169, 185, 255, 0.16)"
                    strokeWidth="1"
                  />
                  <text
                    x={lbl.x}
                    y={lbl.y + 4}
                    textAnchor={anchor}
                    fill="#d5e0ff"
                    fontSize="11"
                    fontWeight="700"
                    fontFamily="var(--font-mono, 'Red Hat Mono', monospace)"
                  >
                    {ax.short}
                  </text>
                </g>
              );
            })}

            {/* Fleet average dashed polygon */}
            <path
              d={fleetPath}
              fill="none"
              stroke="rgba(255, 255, 255, 0.5)"
              strokeWidth="1.4"
              strokeDasharray="4 3"
            />

            {/* Peer polygon */}
            {peerPath && (
              <path
                d={peerPath}
                fill="rgba(76, 115, 255, 0.16)"
                stroke="#6b8eff"
                strokeWidth="2"
              />
            )}

            {/* Current asset polygon */}
            <path
              d={assetPath}
              fill="rgba(255, 79, 163, 0.24)"
              stroke="#ff62b0"
              strokeWidth="2.4"
            />

            {/* Asset vertices */}
            {assetFracs.map((v, i) => {
              const pt = polarPoint(
                cx,
                cy,
                Math.max(0.08, Math.min(1, v)) * maxR,
                i,
                RADAR_AXES.length,
              );
              return (
                <circle
                  key={i}
                  cx={pt.x}
                  cy={pt.y}
                  r="3.5"
                  fill="#080b14"
                  stroke="#ff62b0"
                  strokeWidth="2"
                />
              );
            })}
          </svg>
        </div>

        <div className="cmc-radar-deltas">
          <div className="cmc-chart-inline-legend" style={{ marginBottom: 6 }}>
            <span>
              <i style={{ background: '#ff62b0' }} /> {asset.display_name}
            </span>
            {peer && (
              <span>
                <i style={{ background: '#6b8eff' }} /> {peer.display_name}
              </span>
            )}
            <span>
              <i style={{ background: 'rgba(255,255,255,0.65)' }} /> Fleet avg
            </span>
          </div>

          {RADAR_AXES.map((ax, i) => {
            const mine = Math.round(assetFracs[i] * 100);
            const comparePct = peerFracs
              ? Math.round(peerFracs[i] * 100)
              : Math.round(fleetFracs[i] * 100);
            const delta = mine - comparePct;
            return (
              <div key={ax.id} className="cmc-radar-delta-row">
                <span className="cmc-radar-delta-row__name">{ax.label}</span>
                <div className="cmc-radar-delta-row__nums">
                  <strong>{mine}%</strong>
                  <span
                    className={`cmc-radar-delta-chip ${
                      delta > 2 ? 'is-up' : delta < -2 ? 'is-down' : ''
                    }`}
                  >
                    {delta >= 0 ? `+${delta}` : delta} pts vs {peer ? peer.ticker : 'fleet'}
                  </span>
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </section>
  );
}

/**
 * Interactive "What-If" Tokenomics Optimization Sandbox (Explorable Explanation).
 * Lets engineers nudge KV-Cache %, p50 latency, and Verified Ship % to see the exact
 * live impact on Velocity Score, Verified Token Cap (vTOK), and 40-turn workday wait saved.
 */
export function ModelWhatIfSimulator({ asset }: { asset: CanonicalModelAsset }) {
  const baseShipPct = Math.round(asset.verified_ship_rate * 1000) / 10;
  const baseCachePct = Math.round(asset.kv_cache_hit_rate * 1000) / 10;
  const baseP50Sec = Math.max(1, Math.round((asset.p50_ms / 1000) * 10) / 10);

  const [targetShipPct, setTargetShipPct] = useState<number>(baseShipPct);
  const [targetCachePct, setTargetCachePct] = useState<number>(baseCachePct);
  const [targetP50Sec, setTargetP50Sec] = useState<number>(baseP50Sec);

  const isModified =
    Math.abs(targetShipPct - baseShipPct) > 0.2 ||
    Math.abs(targetCachePct - baseCachePct) > 0.2 ||
    Math.abs(targetP50Sec - baseP50Sec) > 0.2;

  const sim = useMemo(() => {
    const sb = asset.score_breakdown;
    const baseWaitMin = asset.workday_40_turns.total_wait_minutes;
    const baseShips40 = Math.round(asset.workday_40_turns.expected_shipped_turns);

    if (!isModified) {
      return {
        projectedVelocity: asset.zenith_velocity_score,
        velocityDelta: 0,
        projectedCap: asset.verified_token_cap,
        capDelta: 0,
        projectedYieldPct:
          asset.raw_token_volume > 0
            ? (asset.verified_token_cap / asset.raw_token_volume) * 100
            : 0,
        projectedWaitMin: baseWaitMin,
        waitSavedMin: 0,
        projectedShips40: baseShips40,
        extraShips40: 0,
      };
    }

    // Marginal pillar delta anchored cleanly to the asset's observed baseline points
    const rawShipDelta = ((targetShipPct - baseShipPct) / 100) * 35;
    const clampedShipPts = Math.min(35, Math.max(0, sb.verified_ship_pts + rawShipDelta));
    const shipDeltaPts = clampedShipPts - sb.verified_ship_pts;

    const simCachePts = Math.min(
      20,
      Math.max(
        0,
        sb.cache_discipline_pts + ((targetCachePct - baseCachePct) / 100) * 14,
      ),
    );
    const cacheDeltaPts = simCachePts - sb.cache_discipline_pts;

    const speedScoreFromSec = (sec: number) =>
      Math.min(20, Math.max(0.5, 20 * Math.exp(-Math.max(0, sec - 6) / 28)));
    const speedDeltaPts =
      speedScoreFromSec(targetP50Sec) - speedScoreFromSec(baseP50Sec);

    const projectedVelocity = Math.min(
      100,
      Math.max(
        5,
        asset.zenith_velocity_score + shipDeltaPts + cacheDeltaPts + speedDeltaPts,
      ),
    );
    const velocityDelta = projectedVelocity - asset.zenith_velocity_score;

    const baseVelMult = 0.5 + 0.5 * (asset.zenith_velocity_score / 100);
    const simVelMult = 0.5 + 0.5 * (projectedVelocity / 100);
    const shipRatio = baseShipPct > 0 ? targetShipPct / baseShipPct : 1;
    const projectedCap = Math.min(
      asset.raw_token_volume,
      Math.round(asset.verified_token_cap * shipRatio * (simVelMult / Math.max(0.01, baseVelMult))),
    );
    const capDelta = projectedCap - asset.verified_token_cap;
    const projectedYieldPct =
      asset.raw_token_volume > 0
        ? (projectedCap / asset.raw_token_volume) * 100
        : 0;

    const waitScale = baseP50Sec > 0 ? targetP50Sec / baseP50Sec : 1;
    const projectedWaitMin = Math.max(1, baseWaitMin * waitScale);
    const waitSavedMin = baseWaitMin - projectedWaitMin;
    const projectedShips40 = Math.round((targetShipPct / 100) * 40);
    const extraShips40 = projectedShips40 - baseShips40;

    return {
      projectedVelocity,
      velocityDelta,
      projectedCap,
      capDelta,
      projectedYieldPct,
      projectedWaitMin,
      waitSavedMin,
      projectedShips40,
      extraShips40,
    };
  }, [
    asset,
    baseCachePct,
    baseP50Sec,
    baseShipPct,
    isModified,
    targetCachePct,
    targetP50Sec,
    targetShipPct,
  ]);

  const applyPreset = (kind: 'baseline' | 'cache' | 'fast' | 'zenith') => {
    if (kind === 'baseline') {
      setTargetShipPct(baseShipPct);
      setTargetCachePct(baseCachePct);
      setTargetP50Sec(baseP50Sec);
    } else if (kind === 'cache') {
      setTargetShipPct(baseShipPct);
      setTargetCachePct(Math.max(baseCachePct, 65));
      setTargetP50Sec(baseP50Sec);
    } else if (kind === 'fast') {
      setTargetShipPct(baseShipPct);
      setTargetCachePct(baseCachePct);
      setTargetP50Sec(Math.min(baseP50Sec, 18));
    } else {
      setTargetShipPct(Math.max(baseShipPct, 95));
      setTargetCachePct(Math.max(baseCachePct, 70));
      setTargetP50Sec(Math.min(baseP50Sec, 16));
    }
  };

  return (
    <section
      id="chapter-simulator"
      className="cmc-plate cmc-story-anchor"
      aria-label="What-If Tokenomics Optimization Lab"
    >
      <div className="cmc-plate__head">
        <div>
          <h2 className="cmc-plate__title">
            What-If Optimization Lab: Simulate Tuning {asset.display_name}
          </h2>
          <p className="cmc-story-sub">
            Drag any engineering lever below to see how prompt-prefix pinning, context trimming, or
            checkpointing moves Verified Cap and daily engineer wait time.
          </p>
        </div>
        {isModified && (
          <button
            type="button"
            className="cmc-cols-popover__reset"
            onClick={() => applyPreset('baseline')}
          >
            Reset to Observed
          </button>
        )}
      </div>

      <div className="cmc-sim-presets">
        <button
          type="button"
          className={`cmc-sim-preset ${!isModified ? 'is-active' : ''}`}
          onClick={() => applyPreset('baseline')}
        >
          Observed Baseline
        </button>
        <button
          type="button"
          className="cmc-sim-preset"
          onClick={() => applyPreset('cache')}
        >
          Pinned KV-Cache (65%)
        </button>
        <button
          type="button"
          className="cmc-sim-preset"
          onClick={() => applyPreset('fast')}
        >
          Trimmed Context (18s p50)
        </button>
        <button
          type="button"
          className="cmc-sim-preset"
          onClick={() => applyPreset('zenith')}
        >
          Zenith Target (95% / 70% / 16s)
        </button>
      </div>

      <div className="cmc-sim-sliders">
        <label className="cmc-sim-slider">
          <div className="cmc-sim-slider__head">
            <span>Verified Ship Rate</span>
            <strong>
              {targetShipPct.toFixed(1)}%
              <small> (now {baseShipPct.toFixed(1)}%)</small>
            </strong>
          </div>
          <input
            type="range"
            min={50}
            max={100}
            step={0.5}
            value={targetShipPct}
            onChange={(e) => setTargetShipPct(Number(e.target.value))}
          />
        </label>

        <label className="cmc-sim-slider">
          <div className="cmc-sim-slider__head">
            <span>KV-Cache Hit Rate</span>
            <strong>
              {targetCachePct.toFixed(1)}%
              <small> (now {baseCachePct.toFixed(1)}%)</small>
            </strong>
          </div>
          <input
            type="range"
            min={0}
            max={95}
            step={1}
            value={targetCachePct}
            onChange={(e) => setTargetCachePct(Number(e.target.value))}
          />
        </label>

        <label className="cmc-sim-slider">
          <div className="cmc-sim-slider__head">
            <span>Median Turn Latency (p50)</span>
            <strong>
              {formatLatencyMs(Math.round(targetP50Sec * 1000))}
              <small> (now {formatLatencyMs(asset.p50_ms)})</small>
            </strong>
          </div>
          <input
            type="range"
            min={4}
            max={Math.max(90, Math.ceil(baseP50Sec * 1.25))}
            step={1}
            value={targetP50Sec}
            onChange={(e) => setTargetP50Sec(Number(e.target.value))}
          />
        </label>
      </div>

      <div className="cmc-sim-outcomes">
        <div className="cmc-sim-outcome">
          <span className="cmc-sim-outcome__label">Projected Velocity</span>
          <strong className="cmc-sim-outcome__val">
            {sim.projectedVelocity.toFixed(1)}
            <em>/100</em>
          </strong>
          <small
            className={`cmc-sim-outcome__delta ${
              sim.velocityDelta > 0.2 ? 'is-up' : sim.velocityDelta < -0.2 ? 'is-down' : ''
            }`}
          >
            {sim.velocityDelta >= 0 ? '+' : ''}
            {sim.velocityDelta.toFixed(1)} pts vs observed
          </small>
        </div>

        <div className="cmc-sim-outcome">
          <span className="cmc-sim-outcome__label">Projected Verified Cap</span>
          <strong className="cmc-sim-outcome__val">
            {formatCompactTokens(sim.projectedCap)} <em>vTOK</em>
          </strong>
          <small
            className={`cmc-sim-outcome__delta ${
              sim.capDelta > 1000 ? 'is-up' : sim.capDelta < -1000 ? 'is-down' : ''
            }`}
          >
            {sim.capDelta >= 0 ? '+' : '−'}
            {formatCompactTokens(Math.abs(sim.capDelta))} vTOK ({sim.projectedYieldPct.toFixed(1)}%
            yield)
          </small>
        </div>

        <div className="cmc-sim-outcome">
          <span className="cmc-sim-outcome__label">40-Turn Workday Impact</span>
          <strong className="cmc-sim-outcome__val">
            {sim.projectedWaitMin.toFixed(1)} <em>min/day</em>
          </strong>
          <small
            className={`cmc-sim-outcome__delta ${
              sim.waitSavedMin > 0.5 ? 'is-up' : sim.waitSavedMin < -0.5 ? 'is-down' : ''
            }`}
          >
            {sim.waitSavedMin >= 0
              ? `${sim.waitSavedMin.toFixed(1)} min saved/day`
              : `+${Math.abs(sim.waitSavedMin).toFixed(1)} min slower`}
            {sim.extraShips40 !== 0
              ? ` · ${sim.extraShips40 > 0 ? '+' : ''}${sim.extraShips40} ships/day`
              : ''}
          </small>
        </div>
      </div>
    </section>
  );
}
