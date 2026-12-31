// [LAYER: UI]
'use client';

import { useId, useMemo, useState } from 'react';
import type { MarketChartPoint } from '../../rankings/marketTypes';
import { formatCompactTokens, formatLatencyMs } from '../../rankings/tokenomics';

type ChartMetricKey = 'velocity' | 'verified_cap' | 'cache' | 'latency';

const METRICS: Array<{ id: ChartMetricKey; label: string; color: string }> = [
  { id: 'velocity', label: 'Velocity', color: '#30d158' },
  { id: 'verified_cap', label: 'Verified Cap', color: '#4c73ff' },
  { id: 'cache', label: 'KV-Cache %', color: '#ff4fa3' },
  { id: 'latency', label: 'Latency p50', color: '#ffb340' },
];

function extractMetric(pt: MarketChartPoint, metric: ChartMetricKey): number {
  switch (metric) {
    case 'velocity':
      return pt.velocity;
    case 'verified_cap':
      return pt.verified_token_cap;
    case 'cache':
      return pt.kv_cache_hit_rate * 100;
    case 'latency':
      return pt.p50_ms;
  }
}

function formatMetricValue(val: number, metric: ChartMetricKey): string {
  switch (metric) {
    case 'velocity':
      return `${val.toFixed(1)} vel`;
    case 'verified_cap':
      return `${formatCompactTokens(Math.round(val))} vTOK`;
    case 'cache':
      return `${val.toFixed(1)}%`;
    case 'latency':
      return formatLatencyMs(Math.round(val));
  }
}

function formatShortTs(tsMs: number, spanMs: number, fallbackIdx?: number): string {
  if (tsMs <= 0) return fallbackIdx != null ? `T${fallbackIdx + 1}` : '—';
  const d = new Date(tsMs);
  if (Number.isNaN(d.getTime())) return '—';
  if (spanMs >= 48 * 3_600_000) {
    return d.toLocaleDateString('en-US', { month: 'short', day: 'numeric', timeZone: 'UTC' });
  }
  return d.toLocaleTimeString('en-US', {
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
    timeZone: 'UTC',
  });
}

function formatFullTs(tsMs: number): string {
  if (tsMs <= 0) return 'Snapshot baseline';
  const d = new Date(tsMs);
  if (Number.isNaN(d.getTime())) return 'Bucket';
  return d.toISOString().replace('T', ' ').slice(0, 16) + ' UTC';
}

export function InteractiveMarketChart({
  title,
  series,
  fallbackSparkline,
  defaultMetric = 'velocity',
  height = 230,
}: {
  title: string;
  series: MarketChartPoint[];
  fallbackSparkline?: number[];
  defaultMetric?: ChartMetricKey;
  height?: number;
}) {
  const gradId = useId();
  const [metric, setMetric] = useState<ChartMetricKey>(defaultMetric);
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);

  const normalizedSeries = useMemo<MarketChartPoint[]>(() => {
    if (series && series.length >= 2) return series;
    if (series && series.length === 1) {
      const only = series[0];
      return [
        { ...only, ts_ms: only.ts_ms - 3_600_000 },
        only,
      ];
    }
    if (fallbackSparkline && fallbackSparkline.length >= 2) {
      return fallbackSparkline.map((v) => ({
        ts_ms: 0,
        turns: 0,
        verified_ships: 0,
        ship_rate: Math.min(1, Math.max(0, v / 100)),
        velocity: v,
        verified_token_cap: 0,
        raw_token_volume: 0,
        kv_cache_hit_rate: 0,
        p50_ms: 0,
      }));
    }
    return [];
  }, [series, fallbackSparkline]);

  const activeMetricDef = METRICS.find((m) => m.id === metric) ?? METRICS[0];
  const stroke = activeMetricDef.color;

  const width = 680;
  const padLeft = 58;
  const padRight = 18;
  const padTop = 18;
  const padBottom = 30;
  const plotW = width - padLeft - padRight;
  const plotH = height - padTop - padBottom;

  const geometry = useMemo(() => {
    if (normalizedSeries.length < 2) return null;
    const vals = normalizedSeries.map((pt) => extractMetric(pt, metric));
    const rawMin = Math.min(...vals);
    const rawMax = Math.max(...vals);
    const span = rawMax - rawMin;
    const min = span > 0 ? Math.max(0, rawMin - span * 0.12) : Math.max(0, rawMin * 0.85);
    const max = span > 0 ? rawMax + span * 0.12 : Math.max(1, rawMax * 1.15);
    const range = max - min || 1;

    const coords = normalizedSeries.map((pt, i) => {
      const x = padLeft + (i / (normalizedSeries.length - 1)) * plotW;
      const y = padTop + plotH - ((extractMetric(pt, metric) - min) / range) * plotH;
      return { x, y, pt, val: extractMetric(pt, metric) };
    });

    const lineD = coords
      .map((c, i) => `${i === 0 ? 'M' : 'L'}${c.x.toFixed(1)},${c.y.toFixed(1)}`)
      .join(' ');
    const areaD = `${lineD} L${coords[coords.length - 1].x.toFixed(1)},${(padTop + plotH).toFixed(1)} L${coords[0].x.toFixed(1)},${(padTop + plotH).toFixed(1)} Z`;

    const yTicks = [0, 0.5, 1].map((frac) => {
      const value = max - frac * range;
      const y = padTop + frac * plotH;
      return { value, y };
    });

    const spanMs =
      normalizedSeries[normalizedSeries.length - 1].ts_ms - normalizedSeries[0].ts_ms;
    const xTickIndices =
      normalizedSeries.length <= 4
        ? normalizedSeries.map((_, i) => i)
        : [
            0,
            Math.floor((normalizedSeries.length - 1) / 3),
            Math.floor(((normalizedSeries.length - 1) * 2) / 3),
            normalizedSeries.length - 1,
          ];
    const xTicks = Array.from(new Set(xTickIndices)).map((idx) => ({
      x: coords[idx].x,
      label: formatShortTs(normalizedSeries[idx].ts_ms, spanMs, idx),
    }));

    return { coords, lineD, areaD, yTicks, xTicks, firstVal: vals[0], lastVal: vals[vals.length - 1] };
  }, [normalizedSeries, metric, plotW, plotH]);

  const focusedIdx =
    hoverIdx != null && geometry && hoverIdx >= 0 && hoverIdx < geometry.coords.length
      ? hoverIdx
      : geometry
        ? geometry.coords.length - 1
        : 0;
  const focused = geometry ? geometry.coords[focusedIdx] : null;
  const delta = geometry ? geometry.lastVal - geometry.firstVal : 0;

  return (
    <div className="cmc-chart">
      <div className="cmc-chart__header">
        <div>
          <h2 className="cmc-plate__title">{title}</h2>
          {focused && (
            <div className="cmc-chart__readout">
              <strong style={{ color: stroke }}>
                {formatMetricValue(focused.val, metric)}
              </strong>
              <span>{formatFullTs(focused.pt.ts_ms)}</span>
              {focused.pt.turns > 0 && (
                <>
                  <span>{focused.pt.turns} turns</span>
                  <span>{(focused.pt.ship_rate * 100).toFixed(0)}% ship</span>
                  <span>{formatCompactTokens(focused.pt.verified_token_cap)} vTOK</span>
                </>
              )}
            </div>
          )}
        </div>

        <div className="cmc-mini-tabs" role="tablist" aria-label="Chart metric">
          {METRICS.map((m) => (
            <button
              key={m.id}
              type="button"
              role="tab"
              aria-selected={metric === m.id}
              className={metric === m.id ? 'is-active' : ''}
              onClick={() => setMetric(m.id)}
            >
              {m.label}
            </button>
          ))}
        </div>
      </div>

      {geometry ? (
        <div className="cmc-chart__canvas">
          <svg
            viewBox={`0 0 ${width} ${height}`}
            width="100%"
            height={height}
            role="img"
            aria-label={`${title} — ${activeMetricDef.label} trajectory`}
            onMouseLeave={() => setHoverIdx(null)}
          >
            <defs>
              <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stopColor={stroke} stopOpacity="0.28" />
                <stop offset="100%" stopColor={stroke} stopOpacity="0.01" />
              </linearGradient>
            </defs>

            {/* Horizontal gridlines + Y labels */}
            {geometry.yTicks.map((tick, idx) => (
              <g key={idx}>
                <line
                  x1={padLeft}
                  x2={width - padRight}
                  y1={tick.y}
                  y2={tick.y}
                  stroke="rgba(169, 185, 255, 0.14)"
                  strokeDasharray="3 4"
                />
                <text
                  x={padLeft - 8}
                  y={tick.y + 4}
                  textAnchor="end"
                  fill="rgba(186, 199, 236, 0.72)"
                  fontSize="10"
                  fontFamily="var(--font-mono, 'Red Hat Mono', monospace)"
                >
                  {metric === 'verified_cap'
                    ? formatCompactTokens(Math.round(tick.value))
                    : metric === 'latency'
                      ? formatLatencyMs(Math.round(tick.value))
                      : metric === 'cache'
                        ? `${Math.round(tick.value)}%`
                        : tick.value.toFixed(0)}
                </text>
              </g>
            ))}

            {/* X axis tick labels */}
            {geometry.xTicks.map((tick, idx) => (
              <text
                key={idx}
                x={tick.x}
                y={height - 8}
                textAnchor={idx === 0 ? 'start' : idx === geometry.xTicks.length - 1 ? 'end' : 'middle'}
                fill="rgba(186, 199, 236, 0.65)"
                fontSize="10"
                fontFamily="var(--font-mono, 'Red Hat Mono', monospace)"
              >
                {tick.label}
              </text>
            ))}

            {/* Area fill & stroke */}
            <path d={geometry.areaD} fill={`url(#${gradId})`} />
            <path
              d={geometry.lineD}
              fill="none"
              stroke={stroke}
              strokeWidth="2.4"
              strokeLinecap="round"
              strokeLinejoin="round"
            />

            {/* Crosshair & focused point */}
            {focused && (
              <g>
                <line
                  x1={focused.x}
                  x2={focused.x}
                  y1={padTop}
                  y2={padTop + plotH}
                  stroke="rgba(255, 255, 255, 0.28)"
                  strokeDasharray="3 3"
                />
                <circle
                  cx={focused.x}
                  cy={focused.y}
                  r="5"
                  fill="#080b14"
                  stroke={stroke}
                  strokeWidth="2.4"
                />
              </g>
            )}

            {/* Invisible interactive hover bands */}
            {geometry.coords.map((c, idx) => {
              const stepW = plotW / Math.max(1, geometry.coords.length - 1);
              const x0 = Math.max(padLeft, c.x - stepW / 2);
              const w = Math.min(width - padRight - x0, stepW);
              return (
                <rect
                  key={idx}
                  x={x0}
                  y={padTop}
                  width={Math.max(10, w)}
                  height={plotH}
                  fill="transparent"
                  style={{ cursor: 'crosshair' }}
                  onMouseEnter={() => setHoverIdx(idx)}
                  onFocus={() => setHoverIdx(idx)}
                  tabIndex={0}
                  aria-label={`${formatFullTs(c.pt.ts_ms)}: ${formatMetricValue(c.val, metric)}`}
                />
              );
            })}
          </svg>
        </div>
      ) : (
        <div className="cmc-chart__empty">
          Awaiting time-bucketed HEAV3NS-MICRO turns for this chart.
        </div>
      )}

      {geometry && (
        <div className="cmc-plate__foot" style={{ marginTop: 6 }}>
          <span>
            Buckets <strong>{normalizedSeries.length}</strong>
          </span>
          <span>
            Window Change{' '}
            <strong>
              {delta >= 0 ? '+' : ''}
              {formatMetricValue(delta, metric)}
            </strong>
          </span>
          <span>
            Hover points to inspect per-bucket turns, ship %, and vTOK
          </span>
        </div>
      )}
    </div>
  );
}
