// [LAYER: UI]
'use client';

import { useId } from 'react';
import type { VelocitySentimentGauge } from '../../rankings/tokenomics';

export function StarIcon({ filled }: { filled: boolean }) {
  return (
    <svg
      width="15"
      height="15"
      viewBox="0 0 24 24"
      fill={filled ? 'currentColor' : 'none'}
      stroke="currentColor"
      strokeWidth="1.9"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <polygon points="12 2.5 15.09 8.76 22 9.77 17 14.64 18.18 21.52 12 18.27 5.82 21.52 7 14.64 2 9.77 8.91 8.76 12 2.5" />
    </svg>
  );
}

export function SearchIcon() {
  return (
    <svg
      width="15"
      height="15"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <circle cx="11" cy="11" r="7.5" />
      <line x1="20" y1="20" x2="16.4" y2="16.4" />
    </svg>
  );
}

export function SlidersIcon() {
  return (
    <svg
      width="14"
      height="14"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <line x1="4" y1="6" x2="20" y2="6" />
      <circle cx="9" cy="6" r="2.2" fill="currentColor" />
      <line x1="4" y1="12" x2="20" y2="12" />
      <circle cx="15" cy="12" r="2.2" fill="currentColor" />
      <line x1="4" y1="18" x2="20" y2="18" />
      <circle cx="11" cy="18" r="2.2" fill="currentColor" />
    </svg>
  );
}

export function RefreshIcon({ spinning = false }: { spinning?: boolean }) {
  return (
    <svg
      width="14"
      height="14"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={spinning ? 'cmc-spin' : undefined}
      aria-hidden="true"
    >
      <path d="M21 12a9 9 0 1 1-2.64-6.36" />
      <polyline points="21 3 21 9 15 9" />
    </svg>
  );
}

export function SortCaret({
  active,
  dir,
}: {
  active: boolean;
  dir: 'asc' | 'desc';
}) {
  return (
    <svg
      width="10"
      height="12"
      viewBox="0 0 10 12"
      fill="none"
      className={`cmc-sort-caret ${active ? 'is-active' : ''}`}
      aria-hidden="true"
    >
      <path
        d="M5 1.5L8.2 5H1.8L5 1.5Z"
        fill="currentColor"
        opacity={active && dir === 'asc' ? 1 : 0.28}
      />
      <path
        d="M5 10.5L1.8 7H8.2L5 10.5Z"
        fill="currentColor"
        opacity={active && dir === 'desc' ? 1 : 0.28}
      />
    </svg>
  );
}

export function TrendTriangle({ dir }: { dir: 'up' | 'down' | 'flat' }) {
  if (dir === 'flat') {
    return (
      <svg width="8" height="8" viewBox="0 0 8 8" fill="none" aria-hidden="true">
        <rect x="1" y="3.5" width="6" height="1.4" rx="0.7" fill="currentColor" />
      </svg>
    );
  }
  return (
    <svg width="8" height="8" viewBox="0 0 8 8" fill="none" aria-hidden="true">
      {dir === 'up' ? (
        <path d="M4 1.2L7.3 6.5H0.7L4 1.2Z" fill="currentColor" />
      ) : (
        <path d="M4 6.8L0.7 1.5H7.3L4 6.8Z" fill="currentColor" />
      )}
    </svg>
  );
}

export function MiniSparkline({
  values,
  tone,
  width = 116,
  height = 34,
  showArea = false,
  label,
}: {
  values: number[];
  tone: 'up' | 'down' | 'flat';
  width?: number;
  height?: number;
  showArea?: boolean;
  label: string;
}) {
  const gradId = useId().replace(/:/g, '');
  const safe = values.length >= 2 ? values : [50, 50];
  const min = Math.min(...safe);
  const max = Math.max(...safe);
  const span = Math.max(4, max - min);
  const padX = 2;
  const padY = 4;
  const innerW = width - padX * 2;
  const innerH = height - padY * 2;

  const coords = safe.map((v, idx) => {
    const x = padX + (safe.length > 1 ? (idx / (safe.length - 1)) * innerW : innerW / 2);
    const y = padY + innerH - ((v - min) / span) * innerH;
    return [Number(x.toFixed(1)), Number(y.toFixed(1))] as const;
  });

  const linePath = coords
    .map(([x, y], i) => `${i === 0 ? 'M' : 'L'} ${x} ${y}`)
    .join(' ');
  const areaPath = `${linePath} L ${coords[coords.length - 1][0]} ${height - 1} L ${coords[0][0]} ${height - 1} Z`;

  const stroke =
    tone === 'up' ? '#30d158' : tone === 'down' ? '#ff5c7c' : '#96a8ff';

  return (
    <svg
      width={width}
      height={height}
      viewBox={`0 0 ${width} ${height}`}
      className="cmc-sparkline"
      role="img"
      aria-label={label}
    >
      {showArea && (
        <defs>
          <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor={stroke} stopOpacity="0.28" />
            <stop offset="100%" stopColor={stroke} stopOpacity="0.01" />
          </linearGradient>
        </defs>
      )}
      {showArea && <path d={areaPath} fill={`url(#${gradId})`} />}
      <path
        d={linePath}
        fill="none"
        stroke={stroke}
        strokeWidth="1.85"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <circle
        cx={coords[coords.length - 1][0]}
        cy={coords[coords.length - 1][1]}
        r="2.2"
        fill={stroke}
      />
    </svg>
  );
}

/**
 * CoinMarketCap-style 5-segment semicircular Sentiment Gauge mapped to
 * MEOW/ACC Ship Efficiency Index (0 = Token Thrashing → 100 = Peak Velocity).
 */
export function SentimentArcGauge({
  sentiment,
}: {
  sentiment: VelocitySentimentGauge;
}) {
  const cx = 100;
  const cy = 92;
  const r = 74;

  const arcSegment = (startDeg: number, endDeg: number) => {
    const toRad = (deg: number) => (deg * Math.PI) / 180;
    const x1 = cx + r * Math.cos(toRad(startDeg));
    const y1 = cy + r * Math.sin(toRad(startDeg));
    const x2 = cx + r * Math.cos(toRad(endDeg));
    const y2 = cy + r * Math.sin(toRad(endDeg));
    return `M ${x1.toFixed(1)} ${y1.toFixed(1)} A ${r} ${r} 0 0 1 ${x2.toFixed(1)} ${y2.toFixed(1)}`;
  };

  // Semicircle from 180deg (left) to 360deg (right), split into 5 bands with small gaps
  const segments = [
    { start: 180, end: 212, color: '#ff5c7c' }, // Thrashing
    { start: 217, end: 249, color: '#ff8a5b' }, // Cache Friction
    { start: 254, end: 286, color: '#ffb340' }, // Balanced
    { start: 291, end: 323, color: '#8de06a' }, // High Efficiency
    { start: 328, end: 360, color: '#30d158' }, // Peak Velocity
  ];

  const clamped = Math.max(0, Math.min(100, sentiment.score));
  const pointerAngleDeg = 180 + (clamped / 100) * 180;
  const pointerRad = (pointerAngleDeg * Math.PI) / 180;
  const dotX = cx + r * Math.cos(pointerRad);
  const dotY = cy + r * Math.sin(pointerRad);

  return (
    <div className="cmc-gauge">
      <svg
        viewBox="0 0 200 112"
        className="cmc-gauge__svg"
        role="img"
        aria-label={`Velocity Sentiment Index ${sentiment.score} out of 100: ${sentiment.label}`}
      >
        {segments.map((seg, i) => (
          <path
            key={i}
            d={arcSegment(seg.start, seg.end)}
            fill="none"
            stroke={seg.color}
            strokeWidth="10"
            strokeLinecap="round"
            opacity="0.92"
          />
        ))}
        <circle
          cx={dotX.toFixed(1)}
          cy={dotY.toFixed(1)}
          r="7.5"
          fill="#070a12"
          stroke="#ffffff"
          strokeWidth="3"
        />
        <text
          x={cx}
          y="78"
          textAnchor="middle"
          className="cmc-gauge__score"
        >
          {sentiment.score}
        </text>
        <text
          x={cx}
          y="97"
          textAnchor="middle"
          className={`cmc-gauge__label cmc-gauge__label--${sentiment.tone}`}
        >
          {sentiment.label}
        </text>
      </svg>
    </div>
  );
}
