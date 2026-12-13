// [LAYER: UI]
'use client';

import { useId, useMemo, useState } from 'react';
import Link from 'next/link';
import type { CanonicalModelAsset, MarketChartPoint } from '@/rankings/marketTypes';
import { formatCompactTokens, formatLatencyMs } from '@/rankings/tokenomics';

export interface DonutSlice {
  id: string;
  label: string;
  sublabel?: string;
  value: number;
  color: string;
  href?: string;
}

/**
 * Interactive CoinMarketCap-style Donut / Ring Share Chart with hover focus & center KPI readout.
 */
export function InteractiveDonutChart({
  title,
  badge,
  slices,
  centerLabel,
  formatValue = (v) => formatCompactTokens(Math.round(v)),
}: {
  title: string;
  badge?: string;
  slices: DonutSlice[];
  centerLabel: string;
  formatValue?: (val: number) => string;
}) {
  const [hoverId, setHoverId] = useState<string | null>(null);

  const nonZero = useMemo(
    () => slices.filter((s) => s.value > 0).sort((a, b) => b.value - a.value),
    [slices],
  );
  const total = useMemo(() => nonZero.reduce((acc, s) => acc + s.value, 0), [nonZero]);

  const arcs = useMemo(() => {
    const r = 68;
    const circumference = 2 * Math.PI * r;
    let offset = 0;
    return nonZero.map((s) => {
      const frac = total > 0 ? s.value / total : 0;
      const len = Math.max(2, frac * circumference);
      const dashOffset = -offset;
      offset += frac * circumference;
      return {
        ...s,
        pct: frac * 100,
        dashArray: `${Math.max(1, len - 1.5).toFixed(2)} ${(circumference - Math.max(1, len - 1.5)).toFixed(2)}`,
        dashOffset,
      };
    });
  }, [nonZero, total]);

  const active = arcs.find((a) => a.id === hoverId) ?? arcs[0] ?? null;

  return (
    <div className="cmc-viz-card">
      <div className="cmc-plate__head">
        <h2 className="cmc-plate__title">{title}</h2>
        {badge && <span className="cmc-plate__badge cmc-plate__badge--neutral">{badge}</span>}
      </div>

      {arcs.length === 0 ? (
        <div className="cmc-chart__empty">Awaiting observed distribution data.</div>
      ) : (
        <div className="cmc-donut-layout">
          <div className="cmc-donut-svg-wrap">
            <svg viewBox="0 0 180 180" width="180" height="180" role="img" aria-label={title}>
              <circle
                cx="90"
                cy="90"
                r="68"
                fill="none"
                stroke="rgba(169, 185, 255, 0.1)"
                strokeWidth="22"
              />
              <g transform="rotate(-90 90 90)">
                {arcs.map((arc) => {
                  const isFocused = active?.id === arc.id;
                  return (
                    <circle
                      key={arc.id}
                      cx="90"
                      cy="90"
                      r="68"
                      fill="none"
                      stroke={arc.color}
                      strokeWidth={isFocused ? 26 : 20}
                      strokeDasharray={arc.dashArray}
                      strokeDashoffset={arc.dashOffset}
                      opacity={hoverId && !isFocused ? 0.42 : 0.96}
                      style={{ cursor: 'pointer', transition: 'stroke-width 140ms ease, opacity 140ms ease' }}
                      onMouseEnter={() => setHoverId(arc.id)}
                      onMouseLeave={() => setHoverId(null)}
                    />
                  );
                })}
              </g>
              <text
                x="90"
                y="84"
                textAnchor="middle"
                fill="#ffffff"
                fontSize="18"
                fontWeight="800"
                fontFamily="var(--font-mono, 'Red Hat Mono', monospace)"
              >
                {active ? `${active.pct.toFixed(1)}%` : '0%'}
              </text>
              <text
                x="90"
                y="102"
                textAnchor="middle"
                fill="rgba(196, 208, 244, 0.78)"
                fontSize="10"
                fontWeight="700"
                fontFamily="var(--font-mono, 'Red Hat Mono', monospace)"
              >
                {active
                  ? active.label.length > 14
                    ? `${active.label.slice(0, 12).trimEnd()}…`
                    : active.label
                  : centerLabel}
              </text>
            </svg>
          </div>

          <div className="cmc-donut-legend">
            {arcs.slice(0, 7).map((arc) => {
              const isFocused = active?.id === arc.id;
              const inner = (
                <>
                  <span className="cmc-donut-legend__left">
                    <i style={{ background: arc.color }} />
                    <span>{arc.label}</span>
                  </span>
                  <span className="cmc-donut-legend__right">
                    <strong>{arc.pct.toFixed(1)}%</strong>
                    <small>{formatValue(arc.value)}</small>
                  </span>
                </>
              );
              return arc.href ? (
                <Link
                  key={arc.id}
                  href={arc.href}
                  className={`cmc-donut-legend__row ${isFocused ? 'is-focused' : ''}`}
                  onMouseEnter={() => setHoverId(arc.id)}
                  onMouseLeave={() => setHoverId(null)}
                >
                  {inner}
                </Link>
              ) : (
                <div
                  key={arc.id}
                  className={`cmc-donut-legend__row ${isFocused ? 'is-focused' : ''}`}
                  onMouseEnter={() => setHoverId(arc.id)}
                  onMouseLeave={() => setHoverId(null)}
                >
                  {inner}
                </div>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}

/**
 * CoinMarketCap Total Market Cap (Line/Area) + Volume (Bottom Histogram Bars) Dual-Axis Chart.
 */
export function DualAxisCapVolumeChart({
  title,
  series,
  height = 260,
}: {
  title: string;
  series: MarketChartPoint[];
  height?: number;
}) {
  const gradId = useId();
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);

  const pts = useMemo(() => {
    if (series.length >= 2) return series;
    if (series.length === 1) {
      return [{ ...series[0], ts_ms: series[0].ts_ms - 3_600_000 }, series[0]];
    }
    return [];
  }, [series]);

  const width = 720;
  const padLeft = 60;
  const padRight = 18;
  const padTop = 18;
  const padBottom = 32;
  const plotW = width - padLeft - padRight;
  const plotH = height - padTop - padBottom;

  const geom = useMemo(() => {
    if (pts.length < 2) return null;
    const maxCap = Math.max(1, ...pts.map((p) => Math.max(p.verified_token_cap, p.raw_token_volume))) * 1.12;
    const maxVol = Math.max(1, ...pts.map((p) => p.raw_token_volume)) * 1.15;

    const coords = pts.map((pt, i) => {
      const x = padLeft + (i / (pts.length - 1)) * plotW;
      const yCap = padTop + plotH - (pt.verified_token_cap / maxCap) * plotH;
      const yRaw = padTop + plotH - (pt.raw_token_volume / maxCap) * plotH;
      const barH = Math.max(4, (pt.raw_token_volume / maxVol) * (plotH * 0.42));
      return { x, yCap, yRaw, barH, pt };
    });

    const capLine = coords
      .map((c, i) => `${i === 0 ? 'M' : 'L'}${c.x.toFixed(1)},${c.yCap.toFixed(1)}`)
      .join(' ');
    const rawLine = coords
      .map((c, i) => `${i === 0 ? 'M' : 'L'}${c.x.toFixed(1)},${c.yRaw.toFixed(1)}`)
      .join(' ');
    const capArea = `${capLine} L${coords[coords.length - 1].x.toFixed(1)},${(padTop + plotH).toFixed(1)} L${coords[0].x.toFixed(1)},${(padTop + plotH).toFixed(1)} Z`;

    const yTicks = [0, 0.5, 1].map((frac) => ({
      value: maxCap * (1 - frac),
      y: padTop + frac * plotH,
    }));

    return { coords, capLine, rawLine, capArea, yTicks };
  }, [pts, plotW, plotH]);

  const focusedIdx =
    hoverIdx != null && geom && hoverIdx >= 0 && hoverIdx < geom.coords.length
      ? hoverIdx
      : geom
        ? geom.coords.length - 1
        : 0;
  const focused = geom ? geom.coords[focusedIdx] : null;
  const yieldPct =
    focused && focused.pt.raw_token_volume > 0
      ? (focused.pt.verified_token_cap / focused.pt.raw_token_volume) * 100
      : 0;

  return (
    <div className="cmc-chart">
      <div className="cmc-chart__header">
        <div>
          <h2 className="cmc-plate__title">{title}</h2>
          {focused && (
            <div className="cmc-chart__readout">
              <strong style={{ color: '#30d158' }}>
                {formatCompactTokens(focused.pt.verified_token_cap)} vTOK
              </strong>
              <span style={{ color: '#8ea8ff' }}>
                Raw {formatCompactTokens(focused.pt.raw_token_volume)} tok
              </span>
              <span>Yield {yieldPct.toFixed(1)}%</span>
              <span>{focused.pt.turns} turns</span>
              <span>
                {new Date(focused.pt.ts_ms).toISOString().replace('T', ' ').slice(0, 16)} UTC
              </span>
            </div>
          )}
        </div>
        <div className="cmc-chart-inline-legend">
          <span><i style={{ background: '#30d158' }} /> Verified Cap (vTOK)</span>
          <span><i style={{ background: '#4c73ff' }} /> Raw Volume</span>
        </div>
      </div>

      {geom ? (
        <div className="cmc-chart__canvas">
          <svg
            viewBox={`0 0 ${width} ${height}`}
            width="100%"
            height={height}
            role="img"
            aria-label={title}
            onMouseLeave={() => setHoverIdx(null)}
          >
            <defs>
              <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stopColor="#30d158" stopOpacity="0.3" />
                <stop offset="100%" stopColor="#30d158" stopOpacity="0.02" />
              </linearGradient>
            </defs>

            {geom.yTicks.map((t, i) => (
              <g key={i}>
                <line
                  x1={padLeft}
                  x2={width - padRight}
                  y1={t.y}
                  y2={t.y}
                  stroke="rgba(169, 185, 255, 0.14)"
                  strokeDasharray="3 4"
                />
                <text
                  x={padLeft - 8}
                  y={t.y + 4}
                  textAnchor="end"
                  fill="rgba(186, 199, 236, 0.72)"
                  fontSize="10"
                  fontFamily="var(--font-mono, 'Red Hat Mono', monospace)"
                >
                  {formatCompactTokens(Math.round(t.value))}
                </text>
              </g>
            ))}

            {/* Bottom Volume Histogram Bars */}
            {geom.coords.map((c, idx) => {
              const barW = Math.min(28, Math.max(8, plotW / (geom.coords.length * 1.8)));
              return (
                <rect
                  key={idx}
                  x={c.x - barW / 2}
                  y={padTop + plotH - c.barH}
                  width={barW}
                  height={c.barH}
                  rx="3"
                  fill={focusedIdx === idx ? 'rgba(76, 115, 255, 0.55)' : 'rgba(76, 115, 255, 0.24)'}
                />
              );
            })}

            {/* Raw Volume dashed line */}
            <path
              d={geom.rawLine}
              fill="none"
              stroke="#6c8dff"
              strokeWidth="1.6"
              strokeDasharray="4 4"
            />

            {/* Verified Token Cap filled curve */}
            <path d={geom.capArea} fill={`url(#${gradId})`} />
            <path
              d={geom.capLine}
              fill="none"
              stroke="#30d158"
              strokeWidth="2.5"
              strokeLinecap="round"
              strokeLinejoin="round"
            />

            {focused && (
              <g>
                <line
                  x1={focused.x}
                  x2={focused.x}
                  y1={padTop}
                  y2={padTop + plotH}
                  stroke="rgba(255,255,255,0.28)"
                  strokeDasharray="3 3"
                />
                <circle cx={focused.x} cy={focused.yCap} r="5" fill="#080b14" stroke="#30d158" strokeWidth="2.4" />
                <circle cx={focused.x} cy={focused.yRaw} r="3.8" fill="#080b14" stroke="#6c8dff" strokeWidth="2" />
              </g>
            )}

            {geom.coords.map((c, idx) => {
              const stepW = plotW / Math.max(1, geom.coords.length - 1);
              return (
                <rect
                  key={`hit-${idx}`}
                  x={Math.max(padLeft, c.x - stepW / 2)}
                  y={padTop}
                  width={Math.max(12, stepW)}
                  height={plotH}
                  fill="transparent"
                  style={{ cursor: 'crosshair' }}
                  onMouseEnter={() => setHoverIdx(idx)}
                />
              );
            })}
          </svg>
        </div>
      ) : (
        <div className="cmc-chart__empty">Awaiting time-bucketed telemetry for Cap vs Volume chart.</div>
      )}
    </div>
  );
}

/**
 * CoinMarketCap RSI / Efficiency Quadrant 2D Bubble Scatter Plot:
 * X = Latency p50 (or KV-Cache %) vs Y = Verified Ship Rate (%), Bubble Size = Verified Token Cap.
 */
export function EfficiencyScatterChart({
  assets,
}: {
  assets: CanonicalModelAsset[];
}) {
  const [xAxis, setXAxis] = useState<'latency' | 'cache'>('latency');
  const [hoverSlug, setHoverSlug] = useState<string | null>(null);

  const width = 660;
  const height = 270;
  const padLeft = 52;
  const padRight = 24;
  const padTop = 20;
  const padBottom = 34;
  const plotW = width - padLeft - padRight;
  const plotH = height - padTop - padBottom;

  const points = useMemo(() => {
    if (assets.length === 0) return [];
    const maxLat = Math.max(12_000, ...assets.map((a) => a.p50_ms)) * 1.15;
    const maxCap = Math.max(1, ...assets.map((a) => a.verified_token_cap));

    return assets.map((a) => {
      const xFrac =
        xAxis === 'latency'
          ? Math.min(1, Math.max(0, a.p50_ms / maxLat))
          : Math.min(1, Math.max(0, a.kv_cache_hit_rate));
      const yFrac = Math.min(1, Math.max(0, a.verified_ship_rate));
      const x = padLeft + xFrac * plotW;
      const y = padTop + plotH - yFrac * plotH;
      const r = 9 + Math.sqrt(a.verified_token_cap / maxCap) * 17;
      const color =
        a.verified_ship_rate >= 0.8
          ? '#30d158'
          : a.verified_ship_rate >= 0.55
            ? '#ffb340'
            : '#ff5c7c';
      return { asset: a, x, y, r, color };
    });
  }, [assets, xAxis, plotW, plotH]);

  const active = points.find((p) => p.asset.slug === hoverSlug) ?? points[0] ?? null;

  return (
    <div className="cmc-chart">
      <div className="cmc-chart__header">
        <div>
          <h2 className="cmc-plate__title">Model Efficiency Quadrant Matrix</h2>
          {active && (
            <div className="cmc-chart__readout">
              <strong style={{ color: active.color }}>{active.asset.display_name}</strong>
              <span>{(active.asset.verified_ship_rate * 100).toFixed(1)}% ship</span>
              <span>{formatLatencyMs(active.asset.p50_ms)} p50</span>
              <span>{Math.round(active.asset.kv_cache_hit_rate * 100)}% cache</span>
              <span>{formatCompactTokens(active.asset.verified_token_cap)} vTOK</span>
            </div>
          )}
        </div>
        <div className="cmc-mini-tabs" role="tablist" aria-label="Scatter X axis">
          <button
            type="button"
            role="tab"
            aria-selected={xAxis === 'latency'}
            className={xAxis === 'latency' ? 'is-active' : ''}
            onClick={() => setXAxis('latency')}
          >
            Ship % vs Latency
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={xAxis === 'cache'}
            className={xAxis === 'cache' ? 'is-active' : ''}
            onClick={() => setXAxis('cache')}
          >
            Ship % vs KV-Cache
          </button>
        </div>
      </div>

      <div className="cmc-chart__canvas">
        <svg viewBox={`0 0 ${width} ${height}`} width="100%" height={height} role="img" aria-label="Model efficiency quadrant scatter plot">
          {/* Quadrant divider lines (80% ship horizontal, 50% X vertical) */}
          <line
            x1={padLeft}
            x2={width - padRight}
            y1={padTop + plotH * 0.2}
            y2={padTop + plotH * 0.2}
            stroke="rgba(48, 209, 88, 0.35)"
            strokeDasharray="4 4"
          />
          <line
            x1={padLeft + plotW * 0.5}
            x2={padLeft + plotW * 0.5}
            y1={padTop}
            y2={padTop + plotH}
            stroke="rgba(169, 185, 255, 0.22)"
            strokeDasharray="4 4"
          />

          {/* Y axis labels */}
          {[100, 80, 50, 0].map((pct) => {
            const y = padTop + plotH - (pct / 100) * plotH;
            return (
              <text
                key={pct}
                x={padLeft - 8}
                y={y + 4}
                textAnchor="end"
                fill="rgba(186, 199, 236, 0.72)"
                fontSize="10"
                fontFamily="var(--font-mono, 'Red Hat Mono', monospace)"
              >
                {pct}%
              </text>
            );
          })}

          {/* Quadrant corner labels */}
          <text
            x={xAxis === 'latency' ? padLeft + 8 : width - padRight - 8}
            y={padTop + 14}
            textAnchor={xAxis === 'latency' ? 'start' : 'end'}
            fill="#5ce67e"
            fontSize="10"
            fontWeight="700"
            fontFamily="var(--font-mono, 'Red Hat Mono', monospace)"
          >
            EFFICIENCY LEADERS
          </text>
          <text
            x={xAxis === 'latency' ? width - padRight - 8 : padLeft + 8}
            y={padTop + plotH - 8}
            textAnchor={xAxis === 'latency' ? 'end' : 'start'}
            fill="#ff829b"
            fontSize="10"
            fontWeight="700"
            fontFamily="var(--font-mono, 'Red Hat Mono', monospace)"
          >
            SPEND TRAP ZONE
          </text>

          {/* X axis caption */}
          <text
            x={padLeft + plotW / 2}
            y={height - 8}
            textAnchor="middle"
            fill="rgba(186, 199, 236, 0.75)"
            fontSize="10.5"
            fontFamily="var(--font-mono, 'Red Hat Mono', monospace)"
          >
            {xAxis === 'latency'
              ? 'Median Turn Latency p50 (Left = Faster) · Bubble Area = Verified Token Cap'
              : 'KV-Cache Prompt Reuse % (Right = Higher Reuse) · Bubble Area = Verified Token Cap'}
          </text>

          {/* Bubbles */}
          {points.map((p) => {
            const isHovered = active?.asset.slug === p.asset.slug;
            return (
              <g
                key={p.asset.slug}
                style={{ cursor: 'pointer' }}
                onMouseEnter={() => setHoverSlug(p.asset.slug)}
              >
                <circle
                  cx={p.x}
                  cy={p.y}
                  r={p.r}
                  fill={p.color}
                  fillOpacity={isHovered ? 0.42 : 0.24}
                  stroke={p.color}
                  strokeWidth={isHovered ? 2.5 : 1.6}
                />
                <text
                  x={p.x}
                  y={p.y + 3.5}
                  textAnchor="middle"
                  fill="#ffffff"
                  fontSize="9.5"
                  fontWeight="800"
                  fontFamily="var(--font-mono, 'Red Hat Mono', monospace)"
                >
                  {p.asset.ticker}
                </text>
              </g>
            );
          })}
        </svg>
      </div>
    </div>
  );
}

export interface RankedBarItem {
  id: string;
  label: string;
  sublabel?: string;
  value: number;
  formattedValue: string;
  color: string;
  href?: string;
}

/**
 * Clean Horizontal Comparative Bar Chart for Chain/Protocol Rankings, Categories, and Exchanges.
 */
export function HorizontalRankBarChart({
  title,
  badge,
  items,
}: {
  title: string;
  badge?: string;
  items: RankedBarItem[];
}) {
  const maxVal = Math.max(1, ...items.map((i) => i.value));

  return (
    <div className="cmc-viz-card">
      <div className="cmc-plate__head">
        <h2 className="cmc-plate__title">{title}</h2>
        {badge && <span className="cmc-plate__badge cmc-plate__badge--up">{badge}</span>}
      </div>

      <div className="cmc-hbar-list">
        {items.slice(0, 7).map((item) => {
          const pct = Math.max(2, (item.value / maxVal) * 100);
          return (
            <div key={item.id} className="cmc-hbar-row">
              <div className="cmc-hbar-head">
                {item.href ? (
                  <Link href={item.href} className="cmc-hbar-label">
                    {item.label}
                  </Link>
                ) : (
                  <span className="cmc-hbar-label">{item.label}</span>
                )}
                <span className="cmc-hbar-val">
                  <strong>{item.formattedValue}</strong>
                  {item.sublabel && <small>{item.sublabel}</small>}
                </span>
              </div>
              <div className="cmc-hbar-track">
                <div
                  className="cmc-hbar-fill"
                  style={{ width: `${pct}%`, background: item.color }}
                />
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}

/**
 * Stacked Token Supply Anatomy Chart (Cached Prompt vs Fresh Prompt vs Completion vs Reasoning)
 * across canonical models — mirrors CMC ETF / Supply Flow visualizations.
 */
export function StackedTokenSupplyChart({
  assets,
}: {
  assets: CanonicalModelAsset[];
}) {
  return (
    <div className="cmc-viz-card">
      <div className="cmc-plate__head">
        <h2 className="cmc-plate__title">Model Token Supply Anatomy &amp; KV-Cache Yield</h2>
        <div className="cmc-chart-inline-legend">
          <span><i style={{ background: '#30d158' }} /> Cached</span>
          <span><i style={{ background: '#4c73ff' }} /> Fresh</span>
          <span><i style={{ background: '#ff4fa3' }} /> Output</span>
          <span><i style={{ background: '#ffb340' }} /> Reason</span>
        </div>
      </div>

      <div className="cmc-hbar-list">
        {assets.slice(0, 6).map((a) => {
          const total = Math.max(
            1,
            a.cached_prompt_tokens +
              a.fresh_prompt_tokens +
              a.completion_tokens +
              a.reasoning_tokens,
          );
          const cachedPct = (a.cached_prompt_tokens / total) * 100;
          const freshPct = (a.fresh_prompt_tokens / total) * 100;
          const outPct = (a.completion_tokens / total) * 100;
          const reasonPct = (a.reasoning_tokens / total) * 100;
          return (
            <div key={a.slug} className="cmc-hbar-row">
              <div className="cmc-hbar-head">
                <Link href={`/models/${a.slug}`} className="cmc-hbar-label">
                  {a.display_name} <span className="cmc-asset__ticker">{a.ticker}</span>
                </Link>
                <span className="cmc-hbar-val">
                  <strong>{formatCompactTokens(a.raw_token_volume)} tok</strong>
                  <small>{Math.round(a.kv_cache_hit_rate * 100)}% cached</small>
                </span>
              </div>
              <div className="cmc-hbar-track cmc-hbar-track--stacked">
                <div style={{ width: `${cachedPct}%`, background: '#30d158' }} title={`Cached: ${cachedPct.toFixed(1)}%`} />
                <div style={{ width: `${freshPct}%`, background: '#4c73ff' }} title={`Fresh: ${freshPct.toFixed(1)}%`} />
                <div style={{ width: `${outPct}%`, background: '#ff4fa3' }} title={`Completion: ${outPct.toFixed(1)}%`} />
                <div style={{ width: `${reasonPct}%`, background: '#ffb340' }} title={`Reasoning: ${reasonPct.toFixed(1)}%`} />
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
