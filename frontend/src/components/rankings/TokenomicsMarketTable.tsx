// [LAYER: UI]
'use client';

import { Fragment } from 'react';
import Link from 'next/link';
import { Icon } from '../Icon';
import {
  formatCompactTokens,
  formatLatencyMs,
  formatUsdPrice,
  type MarketCategoryFilter,
  type MarketColumnKey,
  type MarketSortKey,
  type ValuationMode,
} from '../../rankings/tokenomics';
import type { RankingWindow } from '../../rankings/types';
import { TokenCompositionBar } from './TokenCompositionBar';
import {
  MiniSparkline,
  SortCaret,
  StarIcon,
  TrendTriangle,
} from './TokenomicsPrimitives';
import type {
  TableGranularity,
  UnifiedMarketRow,
  WatchlistPortfolioSummary,
} from './tokenomicsMarketModel';

function MarketRowDrawer({
  row,
  visibleColCount,
}: {
  row: UnifiedMarketRow;
  visibleColCount: number;
}) {
  return (
    <tr className="cmc-drawer-row">
      <td colSpan={visibleColCount}>
        <div className="cmc-drawer">
          <div className="cmc-drawer__col">
            <h3 className="cmc-drawer__h">Tokenomics Supply Dissection</h3>
            <TokenCompositionBar
              promptTokens={row.freshPromptTokens + row.cachedPromptTokens}
              cachedPromptTokens={row.cachedPromptTokens}
              completionTokens={row.completionTokens}
              reasoningTokens={row.reasoningTokens}
              turns={row.turns}
              tokensPerVerifiedShip={
                row.completedTurns > 0
                  ? Math.round(row.rawTokenVolume / row.completedTurns)
                  : null
              }
              exactMeteringRate={row.exactMeteringRate}
            />
            <div className="cmc-drawer__kv-grid">
              <div className="cmc-drawer__kv">
                <span>Verified Token Cap</span>
                <strong>{formatCompactTokens(row.verifiedTokenCap)} vTOK</strong>
              </div>
              <div className="cmc-drawer__kv">
                <span>Raw Token Volume</span>
                <strong>{formatCompactTokens(row.rawTokenVolume)} tok</strong>
              </div>
              <div className="cmc-drawer__kv">
                <span>Tokens / Verified Line</span>
                <strong>
                  {row.tokensPerVerifiedLine != null
                    ? Math.round(row.tokensPerVerifiedLine).toLocaleString()
                    : '—'}
                </strong>
              </div>
              <div className="cmc-drawer__kv">
                <span>Prefix Stability</span>
                <strong>{row.cachePrefixStabilityPct.toFixed(0)}%</strong>
              </div>
            </div>
          </div>

          <div className="cmc-drawer__col">
            <h3 className="cmc-drawer__h">
              {row.venues && row.venues.length > 1
                ? `Cross-Provider Markets (${row.venues.length} Venues)`
                : '5-Pillar Velocity Attribution'}
            </h3>
            {row.venues && row.venues.length > 1 ? (
              <div className="cmc-venue-table">
                {row.venues.map((v) => (
                  <Link key={v.key} href={`/providers/${v.provider}`} className="cmc-venue-row">
                    <span className="cmc-venue-row__left">
                      <span
                        className="cmc-monogram cmc-monogram--sm"
                        style={{ background: v.provider_color }}
                      >
                        {v.provider_monogram}
                      </span>
                      <span>
                        <strong>{v.provider_display_name}</strong>
                        <small>
                          {v.billing_badge} · {v.turns} turns
                        </small>
                      </span>
                    </span>
                    <span className="cmc-venue-row__stats">
                      <span>{Math.round(v.verified_ship_rate * 100)}% ship</span>
                      <span>{formatLatencyMs(v.p50_ms)}</span>
                      <span>{Math.round(v.kv_cache_hit_rate * 100)}% cache</span>
                    </span>
                  </Link>
                ))}
                {row.canonicalAsset?.arbitrage.latency_spread_ratio != null && (
                  <p className="cmc-drawer__takehome">
                    Fastest venue is{' '}
                    <strong>{row.canonicalAsset.arbitrage.fastest_provider}</strong> (
                    {formatLatencyMs(row.canonicalAsset.arbitrage.fastest_p50_ms)}
                    {' · '}
                    {row.canonicalAsset.arbitrage.latency_spread_ratio.toFixed(1)}× faster across
                    venues).
                  </p>
                )}
              </div>
            ) : (
              <>
                <div className="cmc-pillar-list">
                  {[
                    {
                      label: 'Verified Ship',
                      pts: row.scoreBreakdown.verified_ship_pts,
                      max: 35,
                      green: true,
                    },
                    {
                      label: 'Cache Discipline',
                      pts: row.scoreBreakdown.cache_discipline_pts,
                      max: 20,
                      green: true,
                    },
                    {
                      label: 'Responsiveness',
                      pts: row.scoreBreakdown.responsiveness_pts,
                      max: 20,
                      green: false,
                    },
                    {
                      label: 'DAG Parallelism',
                      pts: row.scoreBreakdown.dag_parallelism_pts,
                      max: 15,
                      green: false,
                    },
                    {
                      label: 'Low Friction',
                      pts: row.scoreBreakdown.low_friction_pts,
                      max: 10,
                      green: false,
                    },
                  ].map((p) => (
                    <div key={p.label} className="cmc-pillar-item">
                      <span>{p.label}</span>
                      <div className="cmc-pillar-track">
                        <div
                          className={`cmc-pillar-fill ${p.green ? 'cmc-pillar-fill--green' : ''}`}
                          style={{
                            width: `${Math.min(100, (p.pts / p.max) * 100)}%`,
                          }}
                        />
                      </div>
                      <span className="cmc-pillar-pts">
                        {p.pts.toFixed(1)}/{p.max}
                      </span>
                    </div>
                  ))}
                </div>
                {row.takeHome && <p className="cmc-drawer__takehome">{row.takeHome}</p>}
              </>
            )}
          </div>

          <div className="cmc-drawer__col">
            <h3 className="cmc-drawer__h">Asset Page &amp; Unit Economics</h3>
            <div className="cmc-drawer__kv-grid">
              <div className="cmc-drawer__kv">
                <span>Cost / Shipped Run</span>
                <strong>
                  {row.billingMode === 'subscription' && row.unitShipCostUsd == null
                    ? 'Sub seat'
                    : formatUsdPrice(row.unitShipCostUsd, row.billingMode)}
                </strong>
              </div>
              <div className="cmc-drawer__kv">
                <span>Failure Waste Tax</span>
                <strong>
                  {row.failureWasteTaxPct != null ? `${row.failureWasteTaxPct.toFixed(1)}%` : '—'}
                </strong>
              </div>
              <div className="cmc-drawer__kv">
                <span>40-Turn Wait</span>
                <strong>{row.workday40.total_wait_minutes.toFixed(1)}m</strong>
              </div>
              <div className="cmc-drawer__kv">
                <span>Expected Ships / 40</span>
                <strong>{Math.round(row.workday40.expected_shipped_turns)}</strong>
              </div>
            </div>
            <div className="cmc-drawer__links">
              <Link
                href={`/models/${row.slug}`}
                className="cmc-drawer__link cmc-drawer__link--primary"
              >
                <span>Full Asset Page</span>
                <Icon name="arrow-right" />
              </Link>
              <Link href={`/providers/${row.providerId}`} className="cmc-drawer__link">
                <span>Provider Profile</span>
                <Icon name="arrow-right" />
              </Link>
              <Link href="/analytics/economics" className="cmc-drawer__link">
                <span>Run Economics</span>
                <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </div>
      </td>
    </tr>
  );
}

interface TokenomicsMarketTableProps {
  schema: string;
  hasLiveData: boolean;
  initialLoading: boolean;
  isWindowPending: boolean;
  activeWindow: RankingWindow;
  valuationMode: ValuationMode;
  granularity: TableGranularity;
  category: MarketCategoryFilter;
  sortKey: MarketSortKey;
  sortDir: 'asc' | 'desc';
  visibleCols: Record<MarketColumnKey, boolean>;
  baseRowsCount: number;
  filteredRows: UnifiedMarketRow[];
  watchlistSet: Set<string>;
  watchlistPortfolio: WatchlistPortfolioSummary | null;
  topRawAsset: UnifiedMarketRow | null;
  expandedKey: string | null;
  onSort: (key: MarketSortKey) => void;
  onInspectRow: (rowKey: string) => void;
  onToggleWatch: (watchId: string) => void;
  onRestoreVerifiedCap: () => void;
  onResetEmptyFilters: () => void;
}

export function TokenomicsMarketTable({
  schema,
  hasLiveData,
  initialLoading,
  isWindowPending,
  activeWindow,
  valuationMode,
  granularity,
  category,
  sortKey,
  sortDir,
  visibleCols,
  baseRowsCount,
  filteredRows,
  watchlistSet,
  watchlistPortfolio,
  topRawAsset,
  expandedKey,
  onSort,
  onInspectRow,
  onToggleWatch,
  onRestoreVerifiedCap,
  onResetEmptyFilters,
}: TokenomicsMarketTableProps) {
  const visibleColCount = 3 + Object.values(visibleCols).filter(Boolean).length;

  return (
    <section
      className={`cmc-table-plate ${isWindowPending ? 'is-updating' : ''}`}
      aria-label="Model tokenomics market cap table"
      aria-busy={isWindowPending}
    >
      {category === 'watchlist' && watchlistPortfolio && (
        <div className="cmc-watchlist-bar" role="region" aria-label="Watchlist portfolio summary">
          <div className="cmc-watchlist-bar__stats">
            <span>
              Watchlist Portfolio: <strong>{watchlistPortfolio.count}</strong> pinned
            </span>
            <span>
              Verified Cap <strong>{formatCompactTokens(watchlistPortfolio.totalCap)} vTOK</strong>
            </span>
            <span>
              Blended Ship <strong>{watchlistPortfolio.blendedShip.toFixed(1)}%</strong>
            </span>
            <span>
              Weighted p50 <strong>{formatLatencyMs(watchlistPortfolio.weightedP50)}</strong>
            </span>
          </div>
          <Link
            href={watchlistPortfolio.compareHref}
            className="cmc-drawer__link cmc-drawer__link--primary"
          >
            <span>Compare Watched</span>
            <Icon name="arrow-right" />
          </Link>
        </div>
      )}

      {valuationMode === 'raw_cap' && topRawAsset && (
        <div className="cmc-inversion-banner" role="status">
          <span>
            <strong>Raw Token Cap mode active:</strong> <code>{topRawAsset.displayName}</code> (
            {topRawAsset.ticker}) leads raw volume at{' '}
            <strong>{formatCompactTokens(topRawAsset.rawTokenVolume)} tok</strong> (
            {topRawAsset.verifiedShipRatePct.toFixed(0)}% verified ship rate). Flip back to Verified
            Token Cap to penalize unshipped token burn.
          </span>
          <button type="button" onClick={onRestoreVerifiedCap}>
            Restore Verified Token Cap
          </button>
        </div>
      )}

      <div className="cmc-table-mobile-hint" aria-hidden="true">
        <span>Tap a row to inspect venues</span>
        <span>Swipe metrics →</span>
      </div>

      <div className="cmc-table-scroll">
        <table className="cmc-table">
          <thead>
            <tr>
              <th className="is-center cmc-col-star" style={{ width: 40 }} aria-label="Watchlist" />
              <th
                className="is-center cmc-col-rank"
                style={{ width: 58 }}
                aria-sort={
                  sortKey === 'rank' ? (sortDir === 'asc' ? 'ascending' : 'descending') : 'none'
                }
              >
                <button type="button" className="cmc-th-btn" onClick={() => onSort('rank')}>
                  #
                  <SortCaret active={sortKey === 'rank'} dir={sortDir} />
                </button>
              </th>
              <th
                className="is-left cmc-col-name"
                aria-sort={
                  sortKey === 'name' ? (sortDir === 'asc' ? 'ascending' : 'descending') : 'none'
                }
              >
                <button type="button" className="cmc-th-btn" onClick={() => onSort('name')}>
                  Name
                  <SortCaret active={sortKey === 'name'} dir={sortDir} />
                </button>
              </th>

              {visibleCols.velocity && (
                <th
                  aria-sort={
                    sortKey === 'velocity'
                      ? sortDir === 'asc'
                        ? 'ascending'
                        : 'descending'
                      : 'none'
                  }
                >
                  <button type="button" className="cmc-th-btn" onClick={() => onSort('velocity')}>
                    Velocity / Cost
                    <SortCaret active={sortKey === 'velocity'} dir={sortDir} />
                  </button>
                </th>
              )}

              {visibleCols.ship_rate && (
                <th
                  aria-sort={
                    sortKey === 'ship_rate'
                      ? sortDir === 'asc'
                        ? 'ascending'
                        : 'descending'
                      : 'none'
                  }
                >
                  <button type="button" className="cmc-th-btn" onClick={() => onSort('ship_rate')}>
                    Ship %
                    <SortCaret active={sortKey === 'ship_rate'} dir={sortDir} />
                  </button>
                </th>
              )}

              {visibleCols.momentum && (
                <th
                  aria-sort={
                    sortKey === 'momentum'
                      ? sortDir === 'asc'
                        ? 'ascending'
                        : 'descending'
                      : 'none'
                  }
                >
                  <button type="button" className="cmc-th-btn" onClick={() => onSort('momentum')}>
                    Momentum
                    <SortCaret active={sortKey === 'momentum'} dir={sortDir} />
                  </button>
                </th>
              )}

              {visibleCols.verified_cap && (
                <th
                  aria-sort={
                    sortKey === 'verified_cap'
                      ? sortDir === 'asc'
                        ? 'ascending'
                        : 'descending'
                      : 'none'
                  }
                >
                  <button
                    type="button"
                    className="cmc-th-btn"
                    onClick={() => onSort('verified_cap')}
                  >
                    {valuationMode === 'verified_cap' ? 'Verified Cap' : 'Raw Token Cap'}
                    <SortCaret active={sortKey === 'verified_cap'} dir={sortDir} />
                  </button>
                </th>
              )}

              {visibleCols.volume && (
                <th
                  aria-sort={
                    sortKey === 'volume' ? (sortDir === 'asc' ? 'ascending' : 'descending') : 'none'
                  }
                >
                  <button type="button" className="cmc-th-btn" onClick={() => onSort('volume')}>
                    Volume (Tokens)
                    <SortCaret active={sortKey === 'volume'} dir={sortDir} />
                  </button>
                </th>
              )}

              {visibleCols.cache_supply && (
                <th
                  aria-sort={
                    sortKey === 'cache_supply'
                      ? sortDir === 'asc'
                        ? 'ascending'
                        : 'descending'
                      : 'none'
                  }
                >
                  <button
                    type="button"
                    className="cmc-th-btn"
                    onClick={() => onSort('cache_supply')}
                  >
                    Cache Supply
                    <SortCaret active={sortKey === 'cache_supply'} dir={sortDir} />
                  </button>
                </th>
              )}

              {visibleCols.latency && (
                <th
                  aria-sort={
                    sortKey === 'latency'
                      ? sortDir === 'asc'
                        ? 'ascending'
                        : 'descending'
                      : 'none'
                  }
                >
                  <button type="button" className="cmc-th-btn" onClick={() => onSort('latency')}>
                    p50 / TTFT
                    <SortCaret active={sortKey === 'latency'} dir={sortDir} />
                  </button>
                </th>
              )}

              {visibleCols.sparkline && <th>Last 7d</th>}
            </tr>
          </thead>

          <tbody>
            {initialLoading ? (
              [0, 1, 2, 3].map((i) => (
                <tr key={`skel-${i}`} className="cmc-row cmc-row--skel" aria-hidden="true">
                  <td className="is-center cmc-col-star" />
                  <td className="is-center cmc-col-rank">
                    <span className="cmc-skel cmc-skel--num" />
                  </td>
                  <td className="is-left cmc-col-name">
                    <span className="cmc-skel cmc-skel--name" />
                  </td>
                  {visibleCols.velocity && (
                    <td>
                      <span className="cmc-skel cmc-skel--cell" />
                    </td>
                  )}
                  {visibleCols.ship_rate && (
                    <td>
                      <span className="cmc-skel cmc-skel--cell" />
                    </td>
                  )}
                  {visibleCols.momentum && (
                    <td>
                      <span className="cmc-skel cmc-skel--cell" />
                    </td>
                  )}
                  {visibleCols.verified_cap && (
                    <td>
                      <span className="cmc-skel cmc-skel--cell" />
                    </td>
                  )}
                  {visibleCols.volume && (
                    <td>
                      <span className="cmc-skel cmc-skel--cell" />
                    </td>
                  )}
                  {visibleCols.cache_supply && (
                    <td>
                      <span className="cmc-skel cmc-skel--cell" />
                    </td>
                  )}
                  {visibleCols.latency && (
                    <td>
                      <span className="cmc-skel cmc-skel--cell" />
                    </td>
                  )}
                  {visibleCols.sparkline && (
                    <td>
                      <span className="cmc-skel cmc-skel--cell" />
                    </td>
                  )}
                </tr>
              ))
            ) : filteredRows.length === 0 ? (
              <tr>
                <td colSpan={visibleColCount} className="cmc-empty">
                  <h3>
                    {baseRowsCount === 0 && activeWindow !== 'all'
                      ? `No turns observed in the ${activeWindow} window`
                      : 'No models match this filter'}
                  </h3>
                  <p>
                    {baseRowsCount === 0 && activeWindow !== 'all'
                      ? `No HEAV3NS-MICRO telemetry receipts were recorded within the last ${activeWindow}. Switch to All-Time to inspect the full verified ledger.`
                      : category === 'watchlist'
                        ? 'Star any model row to pin it to your personal tokenomics watchlist.'
                        : 'Clear your search or category filter to view all observed HEAV3NS-MICRO models.'}
                  </p>
                  <button
                    type="button"
                    className="cmc-action-btn cmc-action-btn--pink"
                    onClick={onResetEmptyFilters}
                  >
                    {baseRowsCount === 0 && activeWindow !== 'all'
                      ? 'Switch to All-Time window'
                      : `Show all ${baseRowsCount} ${granularity === 'assets' ? 'models' : 'venues'}`}
                  </button>
                </td>
              </tr>
            ) : (
              filteredRows.map((row) => {
                const isWatched = watchlistSet.has(row.watchId);
                const isExpanded = expandedKey === row.rowKey;
                const deltaDir =
                  row.momentumDelta > 0.25 ? 'up' : row.momentumDelta < -0.25 ? 'down' : 'flat';
                const shipTone =
                  row.verifiedShipRatePct >= 80
                    ? 'high'
                    : row.verifiedShipRatePct >= 55
                      ? 'mid'
                      : 'low';
                const supplyTotal = Math.max(
                  1,
                  row.cachedPromptTokens +
                    row.freshPromptTokens +
                    row.completionTokens +
                    row.reasoningTokens,
                );
                const cachedW = (row.cachedPromptTokens / supplyTotal) * 100;
                const freshW = (row.freshPromptTokens / supplyTotal) * 100;
                const compW = (row.completionTokens / supplyTotal) * 100;
                const reasW = (row.reasoningTokens / supplyTotal) * 100;

                return (
                  <Fragment key={row.rowKey}>
                    <tr
                      className={`cmc-row ${isExpanded ? 'is-expanded' : ''}`}
                      tabIndex={0}
                      onClick={() => onInspectRow(row.rowKey)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter' || e.key === ' ') {
                          e.preventDefault();
                          onInspectRow(row.rowKey);
                        }
                      }}
                      aria-expanded={isExpanded}
                    >
                      <td className="is-center cmc-col-star">
                        <button
                          type="button"
                          className={`cmc-star-btn ${isWatched ? 'is-watched' : ''}`}
                          onClick={(e) => {
                            e.stopPropagation();
                            onToggleWatch(row.watchId);
                          }}
                          aria-label={
                            isWatched
                              ? `Remove ${row.displayName} from watchlist`
                              : `Add ${row.displayName} to watchlist`
                          }
                          aria-pressed={isWatched}
                        >
                          <StarIcon filled={isWatched} />
                        </button>
                      </td>

                      <td className="is-center cmc-col-rank">
                        <div className="cmc-rank-cell">
                          <span className="cmc-rank-num">{row.rankActive}</span>
                          {row.capInversionDelta !== 0 && (
                            <span
                              className={`cmc-rank-delta ${
                                row.capInversionDelta > 0
                                  ? 'cmc-rank-delta--up'
                                  : 'cmc-rank-delta--down'
                              }`}
                              title={`Rank delta vs Raw Token Cap (${row.capInversionDelta > 0 ? '+' : ''}${row.capInversionDelta})`}
                            >
                              {row.capInversionDelta > 0
                                ? `+${row.capInversionDelta}`
                                : row.capInversionDelta}
                            </span>
                          )}
                        </div>
                      </td>

                      <td className="is-left cmc-col-name">
                        <div className="cmc-asset">
                          <span
                            className="cmc-monogram"
                            style={{ background: row.providerColor }}
                          >
                            {row.providerMonogram}
                          </span>
                          <div className="cmc-asset__meta">
                            <div className="cmc-asset__top">
                              <Link
                                href={`/models/${row.slug}`}
                                className="cmc-asset__name cmc-asset__name-link"
                                onClick={(e) => e.stopPropagation()}
                              >
                                {row.displayName}
                              </Link>
                              <span className="cmc-asset__ticker">{row.ticker}</span>
                            </div>
                            <div className="cmc-asset__sub">
                              <span>{row.providerDisplayName}</span>
                              <span
                                className={`cmc-tag ${
                                  row.venueCount > 1
                                    ? 'cmc-tag--venues'
                                    : row.billingMode === 'local_no_bill'
                                      ? 'cmc-tag--local'
                                      : row.billingMode === 'subscription'
                                        ? 'cmc-tag--sub'
                                        : row.efficiencyQuadrant === 'spend_trap'
                                          ? 'cmc-tag--trap'
                                          : ''
                                }`}
                              >
                                {row.venueCount > 1
                                  ? `${row.venueCount} Venues`
                                  : row.efficiencyQuadrant === 'spend_trap'
                                    ? 'Spend Trap'
                                    : row.billingBadge}
                              </span>
                            </div>
                          </div>
                        </div>
                      </td>

                      {visibleCols.velocity && (
                        <td>
                          <div className="cmc-cell-stack">
                            <span className="cmc-cell-primary">{row.zenithScore.toFixed(1)}</span>
                            <span className="cmc-cell-sub">
                              {row.unitShipCostUsd != null && row.unitShipCostUsd > 0
                                ? `${formatUsdPrice(row.unitShipCostUsd, 'metered')}/ship`
                                : row.billingMode === 'subscription'
                                  ? 'Sub seat'
                                  : row.billingMode === 'local_no_bill'
                                    ? '$0.000 local'
                                    : '—'}
                            </span>
                          </div>
                        </td>
                      )}

                      {visibleCols.ship_rate && (
                        <td>
                          <div className="cmc-cell-stack">
                            <span className={`cmc-ship-badge cmc-ship-badge--${shipTone}`}>
                              {row.verifiedShipRatePct.toFixed(1)}%
                            </span>
                            <span className="cmc-cell-sub">
                              {row.completedTurns}/{row.turns} shipped
                            </span>
                          </div>
                        </td>
                      )}

                      {visibleCols.momentum && (
                        <td>
                          <span className={`cmc-delta cmc-delta--${deltaDir}`}>
                            <TrendTriangle dir={deltaDir} />
                            {row.momentumDelta > 0 ? '+' : ''}
                            {row.momentumDelta.toFixed(1)}
                          </span>
                        </td>
                      )}

                      {visibleCols.verified_cap && (
                        <td>
                          <div className="cmc-cell-stack">
                            <span className="cmc-cell-primary">
                              {formatCompactTokens(
                                valuationMode === 'verified_cap'
                                  ? row.verifiedTokenCap
                                  : row.rawTokenVolume,
                              )}
                            </span>
                            <span className="cmc-cell-sub">
                              {(valuationMode === 'verified_cap'
                                ? row.verifiedCapSharePct
                                : row.rawCapSharePct
                              ).toFixed(1)}
                              % share
                            </span>
                          </div>
                        </td>
                      )}

                      {visibleCols.volume && (
                        <td>
                          <div className="cmc-cell-stack">
                            <span className="cmc-cell-primary">
                              {formatCompactTokens(row.rawTokenVolume)} tok
                            </span>
                            <span className="cmc-cell-sub">{row.turns.toLocaleString()} turns</span>
                          </div>
                        </td>
                      )}

                      {visibleCols.cache_supply && (
                        <td>
                          <div
                            className="cmc-supply"
                            title={`KV Cached: ${formatCompactTokens(row.cachedPromptTokens)} · Fresh Prompt: ${formatCompactTokens(row.freshPromptTokens)} · Completion: ${formatCompactTokens(row.completionTokens)} · Reasoning: ${formatCompactTokens(row.reasoningTokens)}`}
                          >
                            <div className="cmc-supply__top">
                              {Math.round(row.cacheSupplyReusePct)}%<span>reused</span>
                            </div>
                            <div className="cmc-supply-track">
                              <span
                                className="cmc-supply-fill--cached"
                                style={{ width: `${cachedW}%` }}
                              />
                              <span
                                className="cmc-supply-fill--fresh"
                                style={{ width: `${freshW}%` }}
                              />
                              <span
                                className="cmc-supply-fill--completion"
                                style={{ width: `${compW}%` }}
                              />
                              <span
                                className="cmc-supply-fill--reasoning"
                                style={{ width: `${reasW}%` }}
                              />
                            </div>
                          </div>
                        </td>
                      )}

                      {visibleCols.latency && (
                        <td>
                          <div className="cmc-cell-stack">
                            <span className="cmc-cell-primary">{formatLatencyMs(row.p50Ms)}</span>
                            <span className="cmc-cell-sub">
                              TTFT {formatLatencyMs(row.ttftP50Ms)}
                            </span>
                          </div>
                        </td>
                      )}

                      {visibleCols.sparkline && (
                        <td>
                          <MiniSparkline
                            values={row.sparkline}
                            tone={row.sparklineTone}
                            width={112}
                            height={32}
                            label={`${row.displayName} ${row.sparklineSource} trajectory`}
                          />
                        </td>
                      )}
                    </tr>

                    {isExpanded && (
                      <MarketRowDrawer row={row} visibleColCount={visibleColCount} />
                    )}
                  </Fragment>
                );
              })
            )}
          </tbody>
        </table>
      </div>

      <div className="cmc-table-foot">
        <span>
          Showing <strong>{filteredRows.length}</strong> of <strong>{baseRowsCount}</strong>{' '}
          {granularity === 'assets' ? 'canonical models' : 'provider venues'} · Click any row for
          cross-provider arbitrage &amp; token supply, or click a model name for its full asset
          page.
        </span>
        <span>
          Schema <code>{schema}</code> ·{' '}
          <code>{hasLiveData ? 'Live SSE + KV' : 'GLXB v2 Market Shard'}</code>
        </span>
      </div>
    </section>
  );
}
