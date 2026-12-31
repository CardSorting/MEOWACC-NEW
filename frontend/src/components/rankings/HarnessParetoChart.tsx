// [LAYER: UI]
'use client';

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import Link from 'next/link';
import type { MarketHarnessSummary } from '../../rankings/marketTypes';
import {
  buildAxisDomain,
  buildHarnessChartDatums,
  computeParetoFrontier,
  HARNESS_METRICS,
  HARNESS_TREND_SPECS,
  isHarnessMetricKey,
  layoutPointLabels,
  type AxisScaleMode,
  type ChartGranularity,
  type HarnessMetricKey,
  type HarnessTrendSlug,
} from '../../rankings/paretoEngine';
import {
  formatMetricValue,
  getCornerCueLabel,
  getTrendsDict,
  isTrendsLocale,
  TRENDS_LOCALE_OPTIONS,
  TRENDS_LOCALE_STORAGE_KEY,
  type TrendsLocale,
} from '../../rankings/trendsI18n';

const CATEGORY_COLORS: Record<string, string> = {
  native_runtime: '#ff2d8d',
  cli_agent: '#2849bc',
  ai_ide: '#0f9d58',
  ide_extension: '#d97706',
  cloud_agent: '#7c3aed',
  custom_mcp: '#0891b2',
};

const ALL_METRIC_KEYS = Object.keys(HARNESS_METRICS) as HarnessMetricKey[];

interface HarnessParetoChartProps {
  harnesses: MarketHarnessSummary[];
  trendSlug: HarnessTrendSlug;
  locale: TrendsLocale;
  onLocaleChange: (next: TrendsLocale) => void;
  /** Compact mode for embedding on `/harnesses`; full mode on `/harnesses/trends/*` */
  compact?: boolean;
  /** Sync axis/scale/search/granularity/category into URL query string */
  syncUrl?: boolean;
}

function downloadBlob(content: string, filename: string, mime: string) {
  if (typeof window === 'undefined') return;
  const blob = new Blob([content], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function HarnessParetoChart({
  harnesses,
  trendSlug,
  locale,
  onLocaleChange,
  compact = false,
  syncUrl = false,
}: HarnessParetoChartProps) {
  const spec = HARNESS_TREND_SPECS[trendSlug];
  const dict = getTrendsDict(locale);
  const trendCopy = dict.trends[trendSlug];

  const [yKey, setYKey] = useState<HarnessMetricKey>(spec.defaultY);
  const [xKey, setXKey] = useState<HarnessMetricKey>(spec.defaultX);
  const [xScale, setXScale] = useState<AxisScaleMode>(spec.defaultXScale);
  const [granularity, setGranularity] = useState<ChartGranularity>('harnesses');
  const [searchQuery, setSearchQuery] = useState('');
  const [hiddenCategories, setHiddenCategories] = useState<Set<string>>(() => new Set());
  const [activeId, setActiveId] = useState<string | null>(null);
  const [fullscreen, setFullscreen] = useState(false);

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const hydratedRef = useRef(false);

  // Reset defaults when navigating between dedicated trend slugs
  useEffect(() => {
    setYKey(spec.defaultY);
    setXKey(spec.defaultX);
    setXScale(spec.defaultXScale);
    setActiveId(null);
    hydratedRef.current = false;
  }, [spec.defaultX, spec.defaultXScale, spec.defaultY, trendSlug]);

  // Hydrate URL query parameters once on mount (if syncUrl enabled)
  useEffect(() => {
    if (!syncUrl || typeof window === 'undefined' || hydratedRef.current) return;
    hydratedRef.current = true;
    const params = new URLSearchParams(window.location.search);
    const qY = params.get('y');
    const qX = params.get('x');
    const qScale = params.get('scale');
    const qMode = params.get('mode');
    const qSearch = params.get('q');
    const qCat = params.get('cat');

    if (qY && isHarnessMetricKey(qY)) setYKey(qY);
    if (qX && isHarnessMetricKey(qX)) setXKey(qX);
    if (qScale === 'log' || qScale === 'linear') setXScale(qScale);
    if (qMode === 'harnesses' || qMode === 'pairs') setGranularity(qMode);
    if (qSearch) setSearchQuery(qSearch);
    if (qCat) {
      const allowed = new Set(qCat.split(',').map((s) => s.trim()).filter(Boolean));
      if (allowed.size > 0) {
        const allCats = Object.keys(CATEGORY_COLORS);
        setHiddenCategories(new Set(allCats.filter((c) => !allowed.has(c))));
      }
    }
  }, [syncUrl, trendSlug]);

  // Keep URL query params cleanly synchronized when user customizes axes/search/mode/locale
  useEffect(() => {
    if (!syncUrl || typeof window === 'undefined' || !hydratedRef.current) return;
    const url = new URL(window.location.href);
    const setOrDel = (k: string, v: string | null, defaultVal?: string) => {
      if (!v || (defaultVal !== undefined && v === defaultVal)) {
        url.searchParams.delete(k);
      } else {
        url.searchParams.set(k, v);
      }
    };
    setOrDel('y', yKey, spec.defaultY);
    setOrDel('x', xKey, spec.defaultX);
    setOrDel('scale', xScale, spec.defaultXScale);
    setOrDel('mode', granularity, 'harnesses');
    setOrDel('q', searchQuery.trim() || null);
    setOrDel('lang', locale, 'en');
    window.history.replaceState(null, '', `${url.pathname}${url.search}${url.hash}`);
  }, [
    granularity,
    locale,
    searchQuery,
    spec.defaultX,
    spec.defaultXScale,
    spec.defaultY,
    syncUrl,
    xKey,
    xScale,
    yKey,
  ]);

  // Keyboard shortcuts: `/` focuses search, `Escape` closes fullscreen
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && fullscreen) {
        e.preventDefault();
        setFullscreen(false);
      } else if (
        e.key === '/' &&
        document.activeElement?.tagName !== 'INPUT' &&
        document.activeElement?.tagName !== 'TEXTAREA' &&
        document.activeElement?.tagName !== 'SELECT'
      ) {
        e.preventDefault();
        searchInputRef.current?.focus();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [fullscreen]);

  const xSpec = HARNESS_METRICS[xKey];
  const ySpec = HARNESS_METRICS[yKey];
  const effectiveXScale: AxisScaleMode = xSpec.allowLog ? xScale : 'linear';
  const effectiveYScale: AxisScaleMode =
    ySpec.allowLog && trendSlug === 'volume' && yKey === 'verified_token_cap' ? 'log' : 'linear';

  const allDatums = useMemo(
    () => buildHarnessChartDatums(harnesses, granularity),
    [harnesses, granularity],
  );

  const pairCountAvailable = useMemo(
    () => buildHarnessChartDatums(harnesses, 'pairs').length,
    [harnesses],
  );

  // Category inventory with counts
  const categoryStats = useMemo(() => {
    const counts = new Map<string, number>();
    for (const d of allDatums) {
      counts.set(d.categorySlug, (counts.get(d.categorySlug) ?? 0) + 1);
    }
    return Object.keys(CATEGORY_COLORS)
      .map((slug) => ({
        slug,
        label: dict.categories[slug] ?? slug,
        color: CATEGORY_COLORS[slug],
        count: counts.get(slug) ?? 0,
      }))
      .filter((c) => c.count > 0);
  }, [allDatums, dict.categories]);

  // Filter datums by category + scale validity + search highlight
  const { plottedDatums, omittedZeroCostCount, searchMatches } = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    let zeroOmitted = 0;
    const valid: typeof allDatums = [];
    const matches = new Set<string>();

    for (const d of allDatums) {
      if (hiddenCategories.has(d.categorySlug)) continue;
      const xv = d.metrics[xKey];
      const yv = d.metrics[yKey];
      if (xv == null || yv == null || !Number.isFinite(xv) || !Number.isFinite(yv)) {
        continue;
      }
      if (effectiveXScale === 'log' && xv <= 0) {
        if (xSpec.zeroIsLocalFree && xv === 0) zeroOmitted += 1;
        continue;
      }
      if (effectiveYScale === 'log' && yv <= 0) {
        continue;
      }
      valid.push(d);
      if (q && (`${d.label} ${d.sublabel} ${d.harnessId}`).toLowerCase().includes(q)) {
        matches.add(d.id);
      }
    }

    return {
      plottedDatums: valid,
      omittedZeroCostCount: zeroOmitted,
      searchMatches: matches,
    };
  }, [
    allDatums,
    effectiveXScale,
    effectiveYScale,
    hiddenCategories,
    searchQuery,
    xKey,
    xSpec.zeroIsLocalFree,
    yKey,
  ]);

  // Compute exact Pareto frontier
  const frontierIds = useMemo(() => {
    return computeParetoFrontier(
      plottedDatums.map((d) => ({
        id: d.id,
        x: d.metrics[xKey]!,
        y: d.metrics[yKey]!,
      })),
      xSpec.better,
      ySpec.better,
    );
  }, [plottedDatums, xKey, xSpec.better, yKey, ySpec.better]);

  const frontierSet = useMemo(() => new Set(frontierIds), [frontierIds]);

  // SVG plot geometry
  const width = fullscreen ? 1120 : 980;
  const height = fullscreen ? 520 : compact ? 370 : 450;
  const padLeft = 64;
  const padRight = 32;
  const padTop = 34;
  const padBottom = 42;
  const plotW = width - padLeft - padRight;
  const plotH = height - padTop - padBottom;

  const { xDomain, yDomain, projectedPoints, frontierPath, labelLayouts } = useMemo(() => {
    const xVals = plottedDatums.map((d) => d.metrics[xKey]!);
    const yVals = plottedDatums.map((d) => d.metrics[yKey]!);
    const xDom = buildAxisDomain(xVals, effectiveXScale, {
      clampMin: xSpec.clampMin,
      clampMax: xSpec.clampMax,
    });
    const yDom = buildAxisDomain(yVals, effectiveYScale, {
      clampMin: ySpec.clampMin,
      clampMax: ySpec.clampMax,
    });

    const maxVol = Math.max(1, ...plottedDatums.map((d) => d.volumeWeight));
    const hasSearch = searchQuery.trim().length > 0;

    const pts = plottedDatums.map((d) => {
      const xv = d.metrics[xKey]!;
      const yv = d.metrics[yKey]!;
      const px = padLeft + xDom.project(xv) * plotW;
      const py = padTop + plotH - yDom.project(yv) * plotH;
      const radius = 5.5 + Math.sqrt(d.volumeWeight / maxVol) * 6.5;
      const onFrontier = frontierSet.has(d.id);
      const matched = hasSearch && searchMatches.has(d.id);
      const dimmed = hasSearch && !matched;
      const dotColor = CATEGORY_COLORS[d.categorySlug] ?? d.colorHex;
      return {
        datum: d,
        x: px,
        y: py,
        r: radius,
        xv,
        yv,
        onFrontier,
        matched,
        dimmed,
        dotColor,
      };
    });

    const byId = new Map(pts.map((p) => [p.datum.id, p]));
    const fPoints = frontierIds
      .map((id) => byId.get(id))
      .filter((p): p is NonNullable<typeof p> => Boolean(p));

    const fPath =
      fPoints.length >= 2
        ? fPoints
            .map((p, idx) => `${idx === 0 ? 'M' : 'L'} ${p.x.toFixed(1)} ${p.y.toFixed(1)}`)
            .join(' ')
        : '';

    const layouts = layoutPointLabels(
      pts.map((p) => ({
        id: p.datum.id,
        text: p.datum.label,
        x: p.x,
        y: p.y,
        r: p.r,
        priority:
          (p.matched ? 1000 : 0) +
          (p.datum.id === activeId ? 900 : 0) +
          (p.onFrontier ? 500 : 0) +
          Math.log10(Math.max(10, p.datum.volumeWeight)),
      })),
      { left: padLeft, right: width - padRight, top: padTop, bottom: padTop + plotH },
      compact ? 18 : 28,
    );

    return {
      xDomain: xDom,
      yDomain: yDom,
      projectedPoints: pts,
      frontierPath: fPath,
      labelLayouts: new Map(layouts.map((l) => [l.id, l])),
    };
  }, [
    activeId,
    compact,
    effectiveXScale,
    effectiveYScale,
    frontierIds,
    frontierSet,
    padLeft,
    padRight,
    padTop,
    plotH,
    plotW,
    plottedDatums,
    searchMatches,
    searchQuery,
    width,
    xKey,
    xSpec.clampMax,
    xSpec.clampMin,
    yKey,
    ySpec.clampMax,
    ySpec.clampMin,
  ]);

  const activePoint =
    projectedPoints.find((p) => p.datum.id === activeId) ??
    projectedPoints.find((p) => p.onFrontier) ??
    projectedPoints[0] ??
    null;

  const frontierLeaders = useMemo(
    () =>
      frontierIds
        .map((id) => projectedPoints.find((p) => p.datum.id === id))
        .filter((p): p is NonNullable<typeof p> => Boolean(p)),
    [frontierIds, projectedPoints],
  );

  const toggleCategory = useCallback(
    (slug: string) => {
      setHiddenCategories((prev) => {
        const next = new Set(prev);
        if (next.has(slug)) {
          next.delete(slug);
        } else {
          // Don't hide the last remaining category — reset instead
          const visibleCount = categoryStats.filter((c) => !prev.has(c.slug)).length;
          if (visibleCount <= 1) {
            return new Set();
          }
          next.add(slug);
        }
        return next;
      });
    },
    [categoryStats],
  );

  const handleLocaleSelect = (nextLocale: TrendsLocale) => {
    if (!isTrendsLocale(nextLocale)) return;
    try {
      window.localStorage.setItem(TRENDS_LOCALE_STORAGE_KEY, nextLocale);
    } catch {
      // ignore storage errors
    }
    onLocaleChange(nextLocale);
  };

  const exportCsv = () => {
    const header = [
      'id',
      'label',
      'category',
      'on_pareto_frontier',
      xKey,
      yKey,
      'turns',
      'verified_token_cap',
      'verified_ship_rate_pct',
      'kv_cache_pct',
      'median_p50_ms',
    ].join(',');
    const rows = projectedPoints.map((p) =>
      [
        JSON.stringify(p.datum.id),
        JSON.stringify(p.datum.label),
        JSON.stringify(p.datum.categorySlug),
        p.onFrontier ? 'true' : 'false',
        p.xv,
        p.yv,
        p.datum.turns,
        p.datum.metrics.verified_token_cap ?? '',
        p.datum.metrics.verified_ship_rate_pct ?? '',
        p.datum.metrics.kv_cache_pct ?? '',
        p.datum.metrics.median_p50_ms ?? '',
      ].join(','),
    );
    downloadBlob(
      `${header}\n${rows.join('\n')}\n`,
      `meowacc-harness-trend-${trendSlug}-${yKey}-vs-${xKey}.csv`,
      'text/csv;charset=utf-8',
    );
  };

  const exportSvg = () => {
    if (!svgRef.current) return;
    const serialized = new XMLSerializer().serializeToString(svgRef.current);
    downloadBlob(
      `<?xml version="1.0" encoding="UTF-8"?>\n${serialized}`,
      `meowacc-harness-trend-${trendSlug}.svg`,
      'image/svg+xml;charset=utf-8',
    );
  };

  // Directional corner cue placement
  const cornerCueText = getCornerCueLabel(dict, xSpec.better, ySpec.better);
  const cueLeft = xSpec.better === 'lower';
  const cueTop = ySpec.better === 'higher';
  const cueArrow =
    cueTop && cueLeft ? '↖' : cueTop && !cueLeft ? '↗' : !cueTop && cueLeft ? '↙' : '↘';

  const hasActiveFilters = hiddenCategories.size > 0 || searchQuery.trim().length > 0;
  const yCopy = dict.metrics[yKey];
  const xCopy = dict.metrics[xKey];

  // Order metric options with trend-recommended axes first
  const yMetricOptions = useMemo(() => {
    const rec = new Set(spec.recommendedY);
    return [...spec.recommendedY, ...ALL_METRIC_KEYS.filter((k) => !rec.has(k))];
  }, [spec.recommendedY]);

  const xMetricOptions = useMemo(() => {
    const rec = new Set(spec.recommendedX);
    return [...spec.recommendedX, ...ALL_METRIC_KEYS.filter((k) => !rec.has(k))];
  }, [spec.recommendedX]);

  return (
    <section
      className={`ht-card ${fullscreen ? 'ht-card--fullscreen' : ''} ${compact ? 'ht-card--compact' : ''}`}
      aria-label={`${yCopy.label} ${dict.againstJoiner} ${xCopy.label}`}
    >
      {/* 1. Editorial Header Row */}
      <div className="ht-head">
        <div className="ht-head__copy">
          <h2 className="ht-head__title">
            {yCopy.label} <span className="ht-head__join">{dict.againstJoiner}</span> {xCopy.label}
          </h2>
          <p className="ht-head__sub">
            {trendCopy.tagline}{' '}
            <span className="ht-head__count">
              {dict.plottedSummary(
                projectedPoints.length,
                frontierIds.length,
                omittedZeroCostCount,
                granularity === 'pairs',
              )}
              .
            </span>
          </p>
        </div>

        <div className="ht-head__tools">
          <div className="ht-search">
            <svg
              className="ht-search__icon"
              viewBox="0 0 20 20"
              fill="none"
              stroke="currentColor"
              strokeWidth="2"
              strokeLinecap="round"
              strokeLinejoin="round"
              aria-hidden="true"
            >
              <circle cx="9" cy="9" r="6" />
              <path d="m14 14 4 4" />
            </svg>
            <input
              ref={searchInputRef}
              type="search"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder={dict.findPlaceholder}
              aria-label={dict.searchAriaLabel}
              className="ht-search__input"
              autoComplete="off"
            />
          </div>

          <div className="ht-lang" role="group" aria-label="Chart language">
            <select
              aria-label="Language"
              className="ht-lang__select"
              value={locale}
              onChange={(e) => handleLocaleSelect(e.target.value as TrendsLocale)}
            >
              {TRENDS_LOCALE_OPTIONS.map((opt) => (
                <option key={opt.code} value={opt.code}>
                  {opt.shortCode} · {opt.nativeName}
                </option>
              ))}
            </select>
          </div>

          <button
            type="button"
            className="ht-icon-btn"
            onClick={() => setFullscreen((v) => !v)}
            aria-label={fullscreen ? dict.exitExpandLabel : dict.expandLabel}
            title={fullscreen ? dict.exitExpandLabel : dict.expandLabel}
          >
            {fullscreen ? (
              <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
                <path d="M5 5l10 10M15 5 5 15" />
              </svg>
            ) : (
              <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
                <path d="M12 3h5v5M17 3l-6 6M8 17H3v-5M3 17l6-6" />
              </svg>
            )}
          </button>
        </div>
      </div>

      {/* 2. Interactive Family Legend & Scale/Granularity Strip */}
      <div className="ht-legend-row">
        <div className="ht-legend" role="group" aria-label="Filter harness categories">
          {categoryStats.map((cat) => {
            const hidden = hiddenCategories.has(cat.slug);
            return (
              <button
                key={cat.slug}
                type="button"
                className={`ht-legend__chip ${hidden ? 'is-hidden' : ''}`}
                aria-pressed={!hidden}
                onClick={() => toggleCategory(cat.slug)}
              >
                <span
                  className="ht-legend__dot"
                  style={{ background: cat.color }}
                  aria-hidden="true"
                />
                <span>{cat.label}</span>
                <span className="ht-legend__cnt">{cat.count}</span>
              </button>
            );
          })}
          {hasActiveFilters && (
            <button
              type="button"
              className="ht-legend__reset"
              onClick={() => {
                setHiddenCategories(new Set());
                setSearchQuery('');
              }}
            >
              {dict.resetFiltersLabel}
            </button>
          )}
        </div>

        <span className="ht-legend__note">{dict.frontierLegendNote}</span>
      </div>

      {/* 3. Granularity + Scale + Vertical Axis Bar */}
      <div className="ht-controls-row">
        <div className="ht-axis-picker">
          <label htmlFor={`ht-y-${trendSlug}`} className="ht-axis-picker__label">
            ↑ {dict.verticalAxisLabel}
          </label>
          <select
            id={`ht-y-${trendSlug}`}
            className="ht-axis-picker__select"
            value={yKey}
            onChange={(e) => setYKey(e.target.value as HarnessMetricKey)}
          >
            {yMetricOptions.map((key) => (
              <option key={key} value={key}>
                {dict.metrics[key].label}
              </option>
            ))}
          </select>
        </div>

        <div className="ht-mode-toggles">
          {pairCountAvailable > 0 && (
            <div className="ht-seg" role="group" aria-label="Chart granularity">
              <button
                type="button"
                className={granularity === 'harnesses' ? 'is-active' : ''}
                aria-pressed={granularity === 'harnesses'}
                onClick={() => setGranularity('harnesses')}
              >
                {dict.harnessesModeLabel}
              </button>
              <button
                type="button"
                className={granularity === 'pairs' ? 'is-active' : ''}
                aria-pressed={granularity === 'pairs'}
                onClick={() => setGranularity('pairs')}
              >
                {dict.pairsModeLabel}
              </button>
            </div>
          )}

          {xSpec.allowLog && (
            <div className="ht-seg" role="group" aria-label="Horizontal axis scale">
              <button
                type="button"
                className={effectiveXScale === 'log' ? 'is-active' : ''}
                aria-pressed={effectiveXScale === 'log'}
                onClick={() => setXScale('log')}
              >
                {dict.logScaleLabel}
              </button>
              <button
                type="button"
                className={effectiveXScale === 'linear' ? 'is-active' : ''}
                aria-pressed={effectiveXScale === 'linear'}
                onClick={() => setXScale('linear')}
              >
                {dict.linearScaleLabel}
              </button>
            </div>
          )}
        </div>
      </div>

      <p className="ht-axis-desc">{yCopy.description}</p>

      {/* 4. Main Pareto Frontier SVG Plot */}
      {projectedPoints.length > 0 ? (
        <div className="ht-canvas">
          <svg
            ref={svgRef}
            viewBox={`0 0 ${width} ${height}`}
            width="100%"
            style={{ width: '100%', height: 'auto', display: 'block' }}
            role="img"
            aria-label={`${yCopy.label} ${dict.againstJoiner} ${xCopy.label}`}
            className="ht-svg"
          >
            <rect x="0" y="0" width={width} height={height} fill="#ffffff" rx="12" />

            {/* Horizontal grid lines & Y ticks */}
            {yDomain.ticks.map((tick, idx) => {
              const py = padTop + plotH - yDomain.project(tick) * plotH;
              return (
                <g key={`yt-${idx}`}>
                  <line
                    x1={padLeft}
                    x2={width - padRight}
                    y1={py}
                    y2={py}
                    stroke="rgba(51, 9, 31, 0.09)"
                    strokeWidth="1"
                  />
                  <text
                    x={padLeft - 10}
                    y={py + 4}
                    textAnchor="end"
                    fill="#6e2449"
                    fontSize="11"
                    fontFamily="var(--font-mono, 'Red Hat Mono', monospace)"
                  >
                    {formatMetricValue(tick, ySpec.unit, locale, true)}
                  </text>
                </g>
              );
            })}

            {/* Vertical grid lines & X ticks */}
            {xDomain.ticks.map((tick, idx) => {
              const px = padLeft + xDomain.project(tick) * plotW;
              return (
                <g key={`xt-${idx}`}>
                  <line
                    x1={px}
                    x2={px}
                    y1={padTop}
                    y2={padTop + plotH}
                    stroke="rgba(51, 9, 31, 0.07)"
                    strokeDasharray="3 4"
                    strokeWidth="1"
                  />
                  <text
                    x={px}
                    y={padTop + plotH + 22}
                    textAnchor="middle"
                    fill="#6e2449"
                    fontSize="11"
                    fontFamily="var(--font-mono, 'Red Hat Mono', monospace)"
                  >
                    {formatMetricValue(tick, xSpec.unit, locale, true)}
                  </text>
                </g>
              );
            })}

            {/* Plot baseline */}
            <line
              x1={padLeft}
              x2={width - padRight}
              y1={padTop + plotH}
              y2={padTop + plotH}
              stroke="rgba(51, 9, 31, 0.18)"
              strokeWidth="1"
            />

            {/* Dynamic optimal-corner directional pedagogy cue */}
            <text
              x={cueLeft ? padLeft + 10 : width - padRight - 10}
              y={cueTop ? padTop + 18 : padTop + plotH - 10}
              textAnchor={cueLeft ? 'start' : 'end'}
              fill="#6e2449"
              opacity="0.72"
              fontSize="11"
              fontWeight="700"
              letterSpacing="0.06em"
              fontFamily="var(--font-mono, 'Red Hat Mono', monospace)"
            >
              {cueLeft ? `${cueArrow} ${cornerCueText}` : `${cornerCueText} ${cueArrow}`}
            </text>

            {/* Pareto Frontier dashed curve */}
            {frontierPath && (
              <path
                d={frontierPath}
                fill="none"
                stroke="#ff2d8d"
                strokeWidth="2"
                strokeDasharray="5 5"
                strokeLinecap="round"
                opacity="0.82"
              />
            )}

            {/* Hairline leader lines for displaced labels */}
            {projectedPoints.map((p) => {
              const layout = labelLayouts.get(p.datum.id);
              if (!layout || !layout.visible || !layout.showLeader || p.dimmed) return null;
              return (
                <line
                  key={`lead-${p.datum.id}`}
                  x1={layout.leaderX1}
                  y1={layout.leaderY1}
                  x2={layout.leaderX2}
                  y2={layout.leaderY2}
                  stroke="rgba(51, 9, 31, 0.28)"
                  strokeWidth="1"
                />
              );
            })}

            {/* Data dots */}
            {projectedPoints.map((p) => {
              const isFocused = activePoint?.datum.id === p.datum.id;
              return (
                <g
                  key={p.datum.id}
                  className="ht-dot-group"
                  tabIndex={0}
                  role="button"
                  aria-label={`${p.datum.label}: ${yCopy.shortLabel} ${formatMetricValue(p.yv, ySpec.unit, locale)}, ${xCopy.shortLabel} ${formatMetricValue(p.xv, xSpec.unit, locale)}${p.onFrontier ? `, ${dict.onFrontierBadge}` : ''}`}
                  onMouseEnter={() => setActiveId(p.datum.id)}
                  onFocus={() => setActiveId(p.datum.id)}
                  onClick={() => setActiveId(p.datum.id)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' || e.key === ' ') {
                      e.preventDefault();
                      setActiveId(p.datum.id);
                    }
                  }}
                >
                  {(p.onFrontier || isFocused || p.matched) && (
                    <circle
                      cx={p.x}
                      cy={p.y}
                      r={p.r + (isFocused ? 5 : 3)}
                      fill="none"
                      stroke={isFocused || p.matched ? '#ff2d8d' : p.dotColor}
                      strokeWidth={isFocused ? 2.2 : 1.4}
                      opacity={p.dimmed ? 0.15 : 0.72}
                    />
                  )}
                  <circle
                    cx={p.x}
                    cy={p.y}
                    r={p.r}
                    fill={p.dotColor}
                    stroke="#ffffff"
                    strokeWidth="1.6"
                    opacity={p.dimmed ? 0.2 : 0.94}
                  />
                </g>
              );
            })}

            {/* Collision-free direct point labels */}
            {projectedPoints.map((p) => {
              const layout = labelLayouts.get(p.datum.id);
              if (!layout || !layout.visible) return null;
              const isFocused = activePoint?.datum.id === p.datum.id;
              return (
                <text
                  key={`lbl-${p.datum.id}`}
                  x={layout.x}
                  y={layout.y}
                  textAnchor={layout.anchor}
                  fill={isFocused ? '#cc0a50' : '#33091f'}
                  fontSize={isFocused || p.onFrontier ? '11.5' : '11'}
                  fontWeight={isFocused || p.onFrontier ? '800' : '700'}
                  fontFamily="var(--font-body, 'Nunito', sans-serif)"
                  opacity={p.dimmed ? 0.22 : 1}
                  style={{ pointerEvents: 'none' }}
                >
                  {layout.text}
                </text>
              );
            })}
          </svg>
        </div>
      ) : (
        <div className="ht-empty">
          <h3>{dict.emptyChartTitle}</h3>
          <p>{dict.emptyChartBody}</p>
          <div className="ht-empty__actions">
            {effectiveXScale === 'log' && (
              <button
                type="button"
                className="btn btn--pink"
                onClick={() => setXScale('linear')}
              >
                {dict.switchToLinearCta}
              </button>
            )}
            <Link href="/harnesses#mcp-sync" className="btn btn--ghost-plum">
              {dict.connectHarnessCta}
            </Link>
          </div>
        </div>
      )}

      {/* 5. Horizontal Axis Selector (matching reference bottom-center placement) */}
      <div className="ht-x-footer">
        <div className="ht-axis-picker ht-axis-picker--center">
          <label htmlFor={`ht-x-${trendSlug}`} className="ht-axis-picker__label">
            {dict.horizontalAxisLabel} →
          </label>
          <select
            id={`ht-x-${trendSlug}`}
            className="ht-axis-picker__select"
            value={xKey}
            onChange={(e) => {
              const nextKey = e.target.value as HarnessMetricKey;
              setXKey(nextKey);
              setXScale(HARNESS_METRICS[nextKey].defaultScale);
            }}
          >
            {xMetricOptions.map((key) => (
              <option key={key} value={key}>
                {dict.metrics[key].label}
              </option>
            ))}
          </select>
        </div>
        <p className="ht-axis-desc ht-axis-desc--center">{xCopy.description}</p>

        {omittedZeroCostCount > 0 && effectiveXScale === 'log' && (
          <div className="ht-zero-hint" role="status">
            <span>{dict.omittedZeroCostHint(omittedZeroCostCount)}</span>
            <button type="button" onClick={() => setXScale('linear')}>
              {dict.switchToLinearCta}
            </button>
          </div>
        )}
      </div>

      {/* 6. Active Point Inspector & Export Bar */}
      {activePoint && (
        <div className="ht-inspector" role="region" aria-label="Selected harness metrics">
          <div className="ht-inspector__main">
            <div className="ht-inspector__title-row">
              <span
                className="ht-legend__dot"
                style={{ background: activePoint.dotColor }}
                aria-hidden="true"
              />
              <strong>{activePoint.datum.label}</strong>
              <span
                className={`ht-status-pill ${activePoint.onFrontier ? 'is-frontier' : ''}`}
              >
                {activePoint.onFrontier ? dict.onFrontierBadge : dict.dominatedBadge}
              </span>
              <span className="ht-inspector__sub">{activePoint.datum.sublabel}</span>
            </div>

            <div className="ht-inspector__metrics">
              <div>
                <span>{yCopy.shortLabel}</span>
                <strong>{formatMetricValue(activePoint.yv, ySpec.unit, locale)}</strong>
              </div>
              <div>
                <span>{xCopy.shortLabel}</span>
                <strong>{formatMetricValue(activePoint.xv, xSpec.unit, locale)}</strong>
              </div>
              <div>
                <span>{dict.metrics.verified_ship_rate_pct.shortLabel}</span>
                <strong>
                  {formatMetricValue(
                    activePoint.datum.metrics.verified_ship_rate_pct,
                    'percent',
                    locale,
                  )}
                </strong>
              </div>
              <div>
                <span>{dict.metrics.kv_cache_pct.shortLabel}</span>
                <strong>
                  {formatMetricValue(activePoint.datum.metrics.kv_cache_pct, 'percent', locale)}
                </strong>
              </div>
              <div>
                <span>{dict.metrics.median_p50_ms.shortLabel}</span>
                <strong>
                  {formatMetricValue(activePoint.datum.metrics.median_p50_ms, 'ms', locale)}
                </strong>
              </div>
            </div>
          </div>

          <div className="ht-inspector__actions">
            <Link href={activePoint.datum.href} className="ht-link-btn">
              {dict.openHarnessProfile} →
            </Link>
            {activePoint.datum.secondaryHref && (
              <Link href={activePoint.datum.secondaryHref} className="ht-link-btn">
                {dict.openModelProfile} →
              </Link>
            )}
            <button type="button" className="ht-export-btn" onClick={exportCsv}>
              {dict.exportCsvLabel}
            </button>
            <button type="button" className="ht-export-btn" onClick={exportSvg}>
              {dict.exportSvgLabel}
            </button>
          </div>
        </div>
      )}

      {/* 7. Pedagogical Takeaways & How-To-Read (full dedicated trend view) */}
      {!compact && (
        <div className="ht-pedagogy">
          <article className="ht-pedagogy__card">
            <h3>{dict.takeawayFrontierTitle}</h3>
            {frontierLeaders.length > 0 ? (
              <div className="ht-leader-chips">
                {frontierLeaders.map((p) => (
                  <button
                    key={p.datum.id}
                    type="button"
                    className={`ht-leader-chip ${activePoint?.datum.id === p.datum.id ? 'is-active' : ''}`}
                    onClick={() => setActiveId(p.datum.id)}
                  >
                    <span
                      className="ht-legend__dot"
                      style={{ background: p.dotColor }}
                      aria-hidden="true"
                    />
                    <span>{p.datum.label}</span>
                    <code>{formatMetricValue(p.yv, ySpec.unit, locale, true)}</code>
                  </button>
                ))}
              </div>
            ) : (
              <p className="ht-pedagogy__text">—</p>
            )}
          </article>

          <article className="ht-pedagogy__card">
            <h3>{dict.takeawayInsightTitle}</h3>
            <p className="ht-pedagogy__text">{trendCopy.whatItProves}</p>
          </article>

          <article className="ht-pedagogy__card">
            <h3>{dict.howToReadTitle}</h3>
            <ol className="ht-how-list">
              {dict.howToReadSteps.map((step, i) => (
                <li key={i}>{step}</li>
              ))}
            </ol>
            <p className="ht-pedagogy__meta">
              {dict.coverageNoteZeroPii} {dict.keyboardHint}
            </p>
          </article>
        </div>
      )}
    </section>
  );
}
