// [LAYER: UI]
'use client';

import { useState } from 'react';
import { Icon } from '@/components/Icon';
import type { DataTier, TelemetryTrendsResponse } from '@/rankings/types';
import type { DataSourceMode } from '@/rankings/useTelemetryRankings';

type ChartMode = 'divergence' | 'discipline';

function fmtSec(ms: number): string {
  return ms >= 1000 ? `${(ms / 1000).toFixed(1)}s` : `${ms}ms`;
}

function fmtTokens(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(0)}K`;
  return String(n);
}

interface VelocityChronicleProps {
  trends: TelemetryTrendsResponse;
  mode: DataSourceMode;
  tier: DataTier;
  serverEnforced: boolean;
  onTierPreviewChange: (tier: DataTier) => void;
}

export function VelocityChronicle({
  trends,
  mode,
  tier,
  serverEnforced,
  onTierPreviewChange,
}: VelocityChronicleProps) {
  const points = trends.points;
  const isProDesk = tier === 'pro_desk';
  const [chartMode, setChartMode] = useState<ChartMode>('divergence');
  const [selectedIdx, setSelectedIdx] = useState<number>(() =>
    Math.max(0, Math.min(4, points.length - 1)),
  );

  const safeIdx = Math.min(selectedIdx, Math.max(0, points.length - 1));
  const activePoint = points[safeIdx] ?? null;
  const lockedAlerts = trends.locked_alerts_count ?? 0;
  const lockedMovers = trends.locked_movers_count ?? 0;

  // SVG plot geometry
  const W = 560;
  const H = 200;
  const PAD_L = 36;
  const PAD_R = 16;
  const PAD_T = 18;
  const PAD_B = 26;
  const plotW = W - PAD_L - PAD_R;
  const plotH = H - PAD_T - PAD_B;

  const maxTokens = Math.max(...points.map((p) => p.total_tokens), 1);
  const maxP50 = Math.max(...points.map((p) => p.p50_ms), 1000);

  const xFor = (i: number) =>
    points.length <= 1 ? PAD_L + plotW / 2 : PAD_L + (i / (points.length - 1)) * plotW;

  const yForNorm = (norm01: number) => PAD_T + (1 - Math.max(0, Math.min(1, norm01))) * plotH;

  const primaryCoords = points.map((p, i) => ({
    x: xFor(i),
    y:
      chartMode === 'divergence'
        ? yForNorm(p.zenith_velocity_score / 100)
        : yForNorm(p.kv_cache_hit_rate),
  }));

  const secondaryCoords = points.map((p, i) => ({
    x: xFor(i),
    y:
      chartMode === 'divergence'
        ? yForNorm(p.total_tokens / maxTokens)
        : yForNorm(p.p50_ms / maxP50),
  }));

  const toPolyline = (coords: Array<{ x: number; y: number }>) =>
    coords.map((c) => `${c.x.toFixed(1)},${c.y.toFixed(1)}`).join(' ');

  const primaryArea =
    primaryCoords.length > 1
      ? `M ${primaryCoords[0].x.toFixed(1)} ${(PAD_T + plotH).toFixed(1)} ` +
        primaryCoords.map((c) => `L ${c.x.toFixed(1)} ${c.y.toFixed(1)}`).join(' ') +
        ` L ${primaryCoords[primaryCoords.length - 1].x.toFixed(1)} ${(PAD_T + plotH).toFixed(1)} Z`
      : '';

  return (
    <section id="chronicle" className="chronicle-section" aria-labelledby="chronicle-title">
      <div className="section-inner">
        <div className="chronicle-layout">
          <div className="chronicle-prose">
            <h2 id="chronicle-title" className="studio-h2">
              Models drift silently. Watch what changed this week.
            </h2>
            <p className="studio-sub">
              Static benchmarks freeze on launch day. In production, a minor tool-schema update can
              collapse prompt caching overnight, a provider route can add 3 seconds of tail jitter,
              or a local model can quietly cross 80% verified shipping.
            </p>

            <div className="watch-list" aria-label="Weekly regression and breakout watch">
              <div className="watch-list__head">
                <h3>Weekly Regression &amp; Breakout Watch</h3>
                <span className="watch-list__tag">
                  {isProDesk
                    ? mode === 'live' && trends.source === 'live'
                      ? 'Pro Desk · Live'
                      : 'Pro Desk · Preview'
                    : 'Public Brief · 1 of 3'}
                </span>
              </div>

              {trends.alerts.length === 0 ? (
                <p className="watch-empty">
                  No regressions detected yet—alerts trigger automatically when median latency jumps
                  &gt;25%, prompt cache drops &gt;15 pts, or velocity breaks out +5 pts.
                </p>
              ) : (
                <ul className="watch-items">
                  {trends.alerts.map((alert) => (
                    <li
                      key={`${alert.kind}-${alert.model}`}
                      className={`watch-item watch-item--${alert.severity === 'positive' ? 'positive' : 'warn'}`}
                    >
                      <div className="watch-item__top">
                        <span className="watch-pill">
                          {alert.kind === 'cache_cliff'
                            ? 'Cache Cliff'
                            : alert.kind === 'velocity_breakout'
                              ? 'Breakout'
                              : 'Latency Drift'}
                        </span>
                        <strong>{alert.headline}</strong>
                      </div>
                      <p>{alert.detail}</p>
                    </li>
                  ))}
                </ul>
              )}

              {!isProDesk && (lockedAlerts > 0 || lockedMovers > 0) && (
                <div className="watch-gate">
                  <div>
                    <p className="watch-gate__title">
                      <Icon name="lock" size={14} /> +{lockedAlerts} regression alerts &amp;{' '}
                      {lockedMovers} model movers in Pro Desk
                    </p>
                    <p className="watch-gate__sub">
                      Catch silent latency drift and local-model breakouts across every tracked
                      model before they hit your sprint.
                    </p>
                  </div>
                  {!serverEnforced ? (
                    <button
                      type="button"
                      className="tier-action-btn"
                      onClick={() => onTierPreviewChange('pro_desk')}
                    >
                      Preview Pro Desk
                    </button>
                  ) : (
                    <a href="#desk-access" className="tier-action-link">
                      Unlock Desk →
                    </a>
                  )}
                </div>
              )}
            </div>
          </div>

          <div className="ink-plate chronicle-plate">
            <div className="chronicle-plate__head">
              <div>
                <h3 className="chronicle-plate__title">
                  {chartMode === 'divergence'
                    ? 'Verified Velocity vs. Raw Token Spend'
                    : 'Prompt Cache Reuse vs. Median Turn Time'}
                </h3>
                <p className="chronicle-plate__sub">
                  {chartMode === 'divergence'
                    ? 'Select Week 5 to see tokens double precisely when verified velocity crashed.'
                    : 'Watch median wall-clock time fall whenever prompt cache reuse climbs.'}
                </p>
              </div>
              <div className="seg-inline" role="tablist" aria-label="Trajectory view">
                <button
                  type="button"
                  role="tab"
                  aria-selected={chartMode === 'divergence'}
                  className={chartMode === 'divergence' ? 'is-active' : ''}
                  onClick={() => setChartMode('divergence')}
                >
                  Velocity vs. Tokens
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={chartMode === 'discipline'}
                  className={chartMode === 'discipline' ? 'is-active' : ''}
                  onClick={() => setChartMode('discipline')}
                >
                  Cache vs. Latency
                </button>
              </div>
            </div>

            {activePoint && (
              <dl className="chronicle-readout">
                <div>
                  <dt>Period</dt>
                  <dd>{activePoint.label}</dd>
                </div>
                <div>
                  <dt>Velocity Score</dt>
                  <dd className="val-good">{activePoint.zenith_velocity_score.toFixed(1)}</dd>
                </div>
                <div>
                  <dt>Verified Ship</dt>
                  <dd>{Math.round(activePoint.verified_ship_rate * 100)}%</dd>
                </div>
                <div>
                  <dt>Median p50</dt>
                  <dd>{fmtSec(activePoint.p50_ms)}</dd>
                </div>
                <div>
                  <dt>Prompt Cache</dt>
                  <dd>{Math.round(activePoint.kv_cache_hit_rate * 100)}%</dd>
                </div>
                <div>
                  <dt>Raw Tokens</dt>
                  <dd className="val-warn">{fmtTokens(activePoint.total_tokens)}</dd>
                </div>
              </dl>
            )}

            <div className="chronicle-svg-wrap">
              <svg
                viewBox={`0 0 ${W} ${H}`}
                className="chronicle-svg"
                role="img"
                aria-label={
                  chartMode === 'divergence'
                    ? 'Multi-week chart comparing Verified Velocity score against Raw Token spend'
                    : 'Multi-week chart comparing Prompt Cache hit rate against median turn latency'
                }
              >
                {[0, 0.25, 0.5, 0.75, 1].map((t) => {
                  const y = yForNorm(t);
                  return (
                    <g key={t}>
                      <line x1={PAD_L} x2={W - PAD_R} y1={y} y2={y} className="chart-grid" />
                      <text x={PAD_L - 8} y={y + 4} textAnchor="end" className="chart-axis">
                        {Math.round(t * 100)}
                      </text>
                    </g>
                  );
                })}

                {primaryArea && <path d={primaryArea} className="chart-area-primary" />}

                {secondaryCoords.length > 1 && (
                  <polyline
                    points={toPolyline(secondaryCoords)}
                    fill="none"
                    className="chart-line-secondary"
                  />
                )}

                {primaryCoords.length > 1 && (
                  <polyline
                    points={toPolyline(primaryCoords)}
                    fill="none"
                    className="chart-line-primary"
                  />
                )}

                {primaryCoords[safeIdx] && (
                  <line
                    x1={primaryCoords[safeIdx].x}
                    x2={primaryCoords[safeIdx].x}
                    y1={PAD_T}
                    y2={PAD_T + plotH}
                    className="chart-cursor"
                  />
                )}

                {points.map((pt, i) => {
                  const p1 = primaryCoords[i];
                  const p2 = secondaryCoords[i];
                  const isSel = i === safeIdx;
                  return (
                    <g key={pt.label}>
                      <circle
                        cx={p2.x}
                        cy={p2.y}
                        r={isSel ? 5.5 : 3.5}
                        className={`chart-dot-secondary ${isSel ? 'is-selected' : ''}`}
                      />
                      <circle
                        cx={p1.x}
                        cy={p1.y}
                        r={isSel ? 6 : 4}
                        className={`chart-dot-primary ${isSel ? 'is-selected' : ''}`}
                      />
                      <text x={p1.x} y={H - 6} textAnchor="middle" className="chart-axis">
                        {pt.label}
                      </text>
                    </g>
                  );
                })}
              </svg>
            </div>

            <div className="chronicle-legend-row">
              <div className="chart-key">
                <span>
                  <i className="chart-swatch chart-swatch--primary" />
                  {chartMode === 'divergence' ? 'Verified Velocity (0–100)' : 'Prompt Cache Hit %'}
                </span>
                <span>
                  <i className="chart-swatch chart-swatch--secondary" />
                  {chartMode === 'divergence'
                    ? 'Raw Token Volume (relative peak)'
                    : 'Median Turn Time (relative peak)'}
                </span>
              </div>

              <div className="week-picker" role="tablist" aria-label="Inspect period">
                {points.map((pt, i) => (
                  <button
                    key={pt.label}
                    type="button"
                    role="tab"
                    aria-selected={safeIdx === i}
                    className={safeIdx === i ? 'is-active' : ''}
                    onClick={() => setSelectedIdx(i)}
                  >
                    {pt.label}
                  </button>
                ))}
              </div>
            </div>

            {isProDesk && trends.movers.length > 0 ? (
              <div className="movers-strip">
                <h4 className="movers-strip__title">Period-over-Period Movers</h4>
                <ul className="movers-list">
                  {trends.movers.slice(0, 4).map((m) => {
                    const up = m.score_delta >= 0;
                    return (
                      <li key={`${m.provider}:${m.model}`} className="mover-row">
                        <div className="mover-row__name">
                          <code>{m.model}</code>
                          <span>
                            {fmtSec(m.prior_p50_ms)} → {fmtSec(m.recent_p50_ms)} p50
                          </span>
                        </div>
                        <span className={`mover-delta ${up ? 'mover-delta--up' : 'mover-delta--down'}`}>
                          {up ? `+${m.score_delta.toFixed(1)}` : m.score_delta.toFixed(1)} pts
                        </span>
                      </li>
                    );
                  })}
                </ul>
              </div>
            ) : !isProDesk ? (
              <div className="movers-gate">
                <span>
                  <Icon name="lock" size={14} /> Model-level period movers &amp; p50 deltas are
                  redacted on the Public Tape.
                </span>
                {!serverEnforced && (
                  <button
                    type="button"
                    className="movers-gate__btn"
                    onClick={() => onTierPreviewChange('pro_desk')}
                  >
                    Preview Pro Desk
                  </button>
                )}
              </div>
            ) : null}
          </div>
        </div>
      </div>
    </section>
  );
}
