// [LAYER: UI]
'use client';

import { Fragment, useEffect, useState } from 'react';
import Link from 'next/link';
import { Icon } from '../Icon';
import { rankingProviderFactory } from '../../rankings/factory';
import { formatCompactTokenCount } from '../../lib/uiFormatters';
import { TokenCompositionBar } from './TokenCompositionBar';
import type {
  DataSourceMode,
  DataTier,
  ModelRankingEntry,
  RankingLens,
  RankingWindow,
} from '../../rankings/types';

const WINDOW_OPTIONS: { id: RankingWindow; label: string; proOnly?: boolean }[] = [
  { id: '24h', label: '24h', proOnly: true },
  { id: '7d', label: '7d', proOnly: true },
  { id: '30d', label: '30d' },
  { id: 'all', label: 'All' },
];

const LENS_OPTIONS: { id: RankingLens; label: string; hint: string; proOnly?: boolean }[] = [
  { id: 'zenith', label: 'Verified Velocity', hint: 'MEOW/ACC composite score weighted by sample confidence' },
  { id: 'trending', label: 'Trending Now', hint: 'Biggest positive period-over-period velocity movers' },
  { id: 'tokens', label: 'Raw Token Volume', hint: 'Industry-default total tokens burned' },
  { id: 'ship_rate', label: 'Verified Ship %', hint: 'Completed, non-rolled-back, check-passing turns' },
  { id: 'latency', label: 'p50 Turn Speed', hint: 'Median end-to-end wall clock' },
  { id: 'kv_cache', label: 'Prompt Cache %', hint: 'Prompt tokens reused from cache' },
  { id: 'friction', label: 'Lowest Friction', hint: 'Fewest retries, denials, cache busts & rollbacks', proOnly: true },
  { id: 'efficiency', label: 'Tokens / Line', hint: 'Total tokens spent per verified diff line', proOnly: true },
];

const fmtTokens = (n: number): string =>
  formatCompactTokenCount(n, { millionDecimals: 2, thousandDecimals: 0, plainZero: false });

function fmtSec(ms: number): string {
  return ms >= 1000 ? `${(ms / 1000).toFixed(1)}s` : `${ms}ms`;
}

function billingSummary(row: ModelRankingEntry): string {
  if (row.local_no_bill_turns === row.turns && row.turns > 0) return '$0.0000 (local)';
  if (row.subscription_turns === row.turns && row.turns > 0) return 'subscription';
  if (row.unknown_billing_turns === row.turns && row.turns > 0) return 'unknown';
  if (row.metered_usd_total > 0) return `$${row.metered_usd_total.toFixed(2)} metered`;
  return 'mixed';
}

interface RankingLedgerProps {
  rankings: ModelRankingEntry[];
  lens: RankingLens;
  window: RankingWindow;
  onLensChange: (lens: RankingLens) => void;
  onWindowChange: (window: RankingWindow) => void;
  mode: DataSourceMode;
  tier: DataTier;
  serverEnforced: boolean;
  onTierPreviewChange: (tier: DataTier) => void;
  watchlist?: string[];
  onToggleWatch?: (model: string) => void;
  compact?: boolean;
}

export function RankingLedger({
  rankings,
  lens,
  window: activeWindow,
  onLensChange,
  onWindowChange,
  mode,
  tier,
  serverEnforced,
  onTierPreviewChange,
  watchlist = [],
  onToggleWatch,
  compact = false,
}: RankingLedgerProps) {
  const [expandedKey, setExpandedKey] = useState<string | null>(
    rankings[0] ? `${rankings[0].provider}:${rankings[0].model}` : null,
  );
  const [gateNotice, setGateNotice] = useState<string | null>(null);

  useEffect(() => {
    if (rankings.length === 0) {
      setExpandedKey(null);
      return;
    }
    if (
      expandedKey &&
      !rankings.some((r) => `${r.provider}:${r.model}` === expandedKey)
    ) {
      setExpandedKey(`${rankings[0].provider}:${rankings[0].model}`);
    }
  }, [rankings, expandedKey]);

  const isProDesk = tier === 'pro_desk';
  const isTokenMillView = lens === 'tokens';
  const topRow = rankings[0];

  const handleWindowClick = (w: { id: RankingWindow; label: string; proOnly?: boolean }) => {
    if (w.proOnly && !isProDesk) {
      setGateNotice(
        `Intraday ${w.label} tape is part of Pro Desk. Settled 30d & All windows remain open on the Public Tape.`,
      );
      return;
    }
    setGateNotice(null);
    onWindowChange(w.id);
  };

  const handleLensClick = (opt: { id: RankingLens; label: string; proOnly?: boolean }) => {
    if (opt.proOnly && !isProDesk) {
      setGateNotice(
        `Sorting by ${opt.label} requires Pro Desk depth. Preview Pro Desk or verify a Desk Key below.`,
      );
      return;
    }
    setGateNotice(null);
    onLensChange(opt.id);
  };

  return (
    <section
      id="ledger"
      className={`ledger-section ${compact ? 'ledger-section--compact' : ''}`}
      aria-labelledby={compact ? undefined : 'ledger-title'}
      aria-label={compact ? 'Model velocity leaderboard' : undefined}
    >
      <div className="section-inner">
        {!compact ? (
          <div className="ledger-head">
            <div>
              <h2 id="ledger-title" className="studio-h2">
                Flip the lens. Watch the ranking invert.
              </h2>
              <p className="studio-sub">
                Every row is the exact same set of turns. Switch between{' '}
                <strong>Verified Velocity</strong> and <strong>Raw Token Volume</strong> to see how token
                leaderboards reward loops that fail CI and waste developer time.
              </p>
            </div>
            <div className="ledger-head__controls">
              <div className="window-switch" role="group" aria-label="Time window">
                {WINDOW_OPTIONS.map((w) => {
                  const locked = Boolean(w.proOnly && !isProDesk);
                  const isActive =
                    activeWindow === w.id ||
                    (!isProDesk && (activeWindow === '24h' || activeWindow === '7d') && w.id === '30d');
                  return (
                    <button
                      key={w.id}
                      type="button"
                      className={`${isActive ? 'is-active' : ''} ${locked ? 'is-locked' : ''}`}
                      onClick={() => handleWindowClick(w)}
                      aria-pressed={isActive}
                      title={locked ? `${w.label} intraday tape requires Pro Desk` : `View ${w.label} window`}
                    >
                      {locked && <Icon name="lock" size={11} />}
                      <span>{w.label}</span>
                    </button>
                  );
                })}
              </div>

              {!serverEnforced && (
                <div className="tier-switch" role="group" aria-label="Tape access tier">
                  <button
                    type="button"
                    className={!isProDesk ? 'is-active' : ''}
                    onClick={() => {
                      setGateNotice(null);
                      onTierPreviewChange('public_tape');
                    }}
                  >
                    Public Tape
                  </button>
                  <button
                    type="button"
                    className={isProDesk ? 'is-active is-pro' : ''}
                    onClick={() => {
                      setGateNotice(null);
                      onTierPreviewChange('pro_desk');
                    }}
                  >
                    Pro Desk
                  </button>
                </div>
              )}

              <span className={`source-tag source-tag--${mode === 'live' ? 'live' : 'lab'}`}>
                <span className="source-tag__dot" aria-hidden="true" />
                {mode === 'live' ? 'Live telemetry' : 'Lab replay · Synthetic'}
              </span>
            </div>
          </div>
        ) : (
          <div className="rk-compact-bar">
            <div className="window-switch" role="group" aria-label="Time window">
              {WINDOW_OPTIONS.map((w) => {
                const locked = Boolean(w.proOnly && !isProDesk);
                const isActive =
                  activeWindow === w.id ||
                  (!isProDesk && (activeWindow === '24h' || activeWindow === '7d') && w.id === '30d');
                return (
                  <button
                    key={w.id}
                    type="button"
                    className={`${isActive ? 'is-active' : ''} ${locked ? 'is-locked' : ''}`}
                    onClick={() => handleWindowClick(w)}
                    aria-pressed={isActive}
                    title={locked ? `${w.label} intraday tape requires Pro Desk` : `View ${w.label} window`}
                  >
                    {locked && <Icon name="lock" size={11} />}
                    <span>{w.label}</span>
                  </button>
                );
              })}
            </div>
            <span className="rk-compact-hint">
              Click any model row to inspect 5-pillar score attribution, tail latency, or pin to watchlist.
            </span>
          </div>
        )}

        <div className="lens-bar" role="group" aria-label="Ranking lenses">
          <div className="lens-primary">
            <button
              type="button"
              className={`lens-flip-btn ${lens === 'zenith' ? 'is-active' : ''}`}
              onClick={() => {
                setGateNotice(null);
                onLensChange('zenith');
              }}
              aria-pressed={lens === 'zenith'}
            >
              <Icon name="shield" size={16} />
              <span>Verified Velocity (MEOW/ACC)</span>
            </button>
            <button
              type="button"
              className={`lens-flip-btn ${lens === 'trending' ? 'is-active' : ''}`}
              onClick={() => {
                setGateNotice(null);
                onLensChange('trending');
              }}
              aria-pressed={lens === 'trending'}
            >
              <Icon name="activity" size={16} />
              <span>Trending Now</span>
            </button>
            <button
              type="button"
              className={`lens-flip-btn lens-flip-btn--mill ${lens === 'tokens' ? 'is-active' : ''}`}
              onClick={() => {
                setGateNotice(null);
                onLensChange('tokens');
              }}
              aria-pressed={lens === 'tokens'}
            >
              <Icon name="flip" size={16} />
              <span>Raw Token Volume</span>
            </button>
          </div>

          <div className="lens-secondary">
            {LENS_OPTIONS.slice(3).map((opt) => {
              const locked = Boolean(opt.proOnly && !isProDesk);
              return (
                <button
                  key={opt.id}
                  type="button"
                  className={`lens-chip ${lens === opt.id ? 'is-active' : ''} ${locked ? 'is-locked' : ''}`}
                  onClick={() => handleLensClick(opt)}
                  aria-pressed={lens === opt.id}
                  title={locked ? `${opt.label} requires Pro Desk` : opt.hint}
                >
                  {locked && <Icon name="lock" size={12} />}
                  <span>{opt.label}</span>
                </button>
              );
            })}
          </div>
        </div>

        {gateNotice && !isProDesk && (
          <div className="tier-notice" role="status">
            <p>{gateNotice}</p>
            <div className="tier-notice__actions">
              {!serverEnforced && (
                <button
                  type="button"
                  className="tier-action-btn"
                  onClick={() => {
                    setGateNotice(null);
                    onTierPreviewChange('pro_desk');
                  }}
                >
                  Preview Pro Desk
                </button>
              )}
              <Link href="/analytics/desk" className="tier-action-link">
                Desk access →
              </Link>
            </div>
          </div>
        )}

        <div className={`illusion-note ${isTokenMillView ? 'illusion-note--warn' : ''}`} role="status">
          {isTokenMillView && topRow ? (
            <p>
              <strong>Token-Mill Illusion active:</strong> <code>{topRow.model}</code> sits at{' '}
              <strong>#1</strong> because it burned{' '}
              <code>{fmtTokens(topRow.total_prompt_tokens + topRow.total_completion_tokens)}</code> tokens —
              even though its verified ship rate is{' '}
              <code>{Math.round(topRow.verified_ship_rate * 100)}%</code> and its MEOW/ACC rank is{' '}
              <code>#{topRow.rank_zenith}</code>.
            </p>
          ) : (
            <p>
              <strong>
                {isProDesk ? 'Pro Desk Tape active:' : 'Public Tape active (settled):'}
              </strong>{' '}
              Scores combine verified shipped work (30), prompt-cache reuse (20), median
              responsiveness (20), parallel tool execution (15), and low friction (15), adjusted
              for sample confidence. Click any row to read its developer take-home
              {isProDesk ? ' and full 5-pillar attribution.' : '—or switch to Pro Desk for full attribution.'}
            </p>
          )}
        </div>

        <div className="ledger-table-wrap">
          <table className="ledger-table">
            <thead>
              <tr>
                <th scope="col">Rank</th>
                <th scope="col">Model &amp; Archetype</th>
                <th scope="col" className="num">
                  {isTokenMillView ? 'Total Tokens' : 'Zenith Score'}
                </th>
                <th scope="col" className="num">Verified Ship</th>
                <th scope="col" className="num">p50 Turn</th>
                <th scope="col" className="num">Token Mix &amp; Cache</th>
                <th scope="col" className="num">
                  Tokens / Line {!isProDesk && <span className="col-pro-tag">Pro</span>}
                </th>
                <th scope="col" className="num">
                  Friction / 100 {!isProDesk && <span className="col-pro-tag">Pro</span>}
                </th>
              </tr>
            </thead>
            <tbody>
              {rankings.map((row, idx) => {
                const key = `${row.provider}:${row.model}`;
                const isOpen = expandedKey === key;
                const totalTokens = row.total_prompt_tokens + row.total_completion_tokens;
                const delta = row.rank_delta_vs_tokens;
                const displayRank = idx + 1;
                const resolved = rankingProviderFactory.resolveModel(row.provider, row.model);

                return (
                  <Fragment key={key}>
                    <tr
                      className={`ledger-row ${isOpen ? 'is-open' : ''}`}
                      onClick={() => setExpandedKey(isOpen ? null : key)}
                    >
                      <td className="rank-cell">
                        <span className="rank-num">#{displayRank}</span>
                        {delta !== 0 && (
                          <span
                            className={`delta-pill ${delta > 0 ? 'delta-pill--up' : 'delta-pill--down'}`}
                            title={
                              delta > 0
                                ? `Undervalued by ${delta} spot(s) on raw token charts`
                                : `Overinflated by ${Math.abs(delta)} spot(s) on raw token charts`
                            }
                          >
                            {delta > 0 ? `+${delta} vs tokens` : `${delta} vs tokens`}
                          </span>
                        )}
                      </td>
                      <td>
                        <button
                          type="button"
                          className="row-trigger"
                          aria-expanded={isOpen}
                          onClick={(e) => {
                            e.stopPropagation();
                            setExpandedKey(isOpen ? null : key);
                          }}
                        >
                          <span className="row-model">
                            <span
                              className="rk-prov-mono rk-prov-mono--xs"
                              style={{
                                backgroundColor: '#0d101c',
                                borderColor: resolved.providerAccent.colorHex,
                                color: resolved.providerAccent.text,
                              }}
                              title={resolved.providerDisplayName}
                              aria-hidden="true"
                            >
                              {row.provider_monogram || resolved.providerMonogram}
                            </span>
                            <span className="rk-model-name">
                              {row.model_display_name || resolved.modelLabel}
                            </span>
                            {(row.model_role || resolved.modelRole) && (
                              <span className="rk-model-role">
                                {row.model_role || resolved.modelRole}
                              </span>
                            )}
                            {watchlist.includes(row.model) && (
                              <span className="rk-watched-badge">Pinned</span>
                            )}
                            {row.trend_score_delta != null && Math.abs(row.trend_score_delta) >= 0.5 && (
                              <span
                                className={`rk-trend-pill ${row.trend_score_delta > 0 ? 'rk-trend-pill--up' : 'rk-trend-pill--down'}`}
                              >
                                {row.trend_score_delta > 0
                                  ? `+${row.trend_score_delta.toFixed(1)} pts`
                                  : `${row.trend_score_delta.toFixed(1)} pts`}
                              </span>
                            )}
                          </span>
                          <span className="row-meta">
                            <code className="rk-model-slug">
                              {row.provider}/{row.model}
                            </code>
                            <span aria-hidden="true">·</span>
                            <span
                              className={`archetype archetype--${row.archetype.toLowerCase().includes('thrasher') || row.archetype.toLowerCase().includes('buster') ? 'warn' : 'good'}`}
                            >
                              {row.archetype}
                            </span>
                            <span aria-hidden="true">·</span>
                            <span className="conf-label">
                              {row.turns} turns ({row.confidence_tier})
                              {(isTokenMillView ? row.raw_token_share : row.verified_ship_share) != null &&
                                (isTokenMillView
                                  ? (row.raw_token_share ?? 0) > 0
                                  : (row.verified_ship_share ?? 0) > 0) &&
                                ` · ${(((isTokenMillView ? row.raw_token_share : row.verified_ship_share) ?? 0) * 100).toFixed(1)}% ${isTokenMillView ? 'token share' : 'ship share'}`}
                            </span>
                          </span>
                          <span className="row-mobile-stats">
                            <span>
                              {isTokenMillView
                                ? fmtTokens(totalTokens)
                                : `${row.zenith_velocity_score.toFixed(1)} pts`}
                            </span>
                            <span>{Math.round(row.verified_ship_rate * 100)}% shipped</span>
                            <span>{fmtSec(row.turn_latency.p50_ms)} p50</span>
                          </span>
                        </button>
                      </td>
                      <td className="num mono-strong">
                        {isTokenMillView
                          ? fmtTokens(totalTokens)
                          : row.zenith_velocity_score.toFixed(1)}
                      </td>
                      <td className="num mono-val">
                        {Math.round(row.verified_ship_rate * 100)}%
                      </td>
                      <td className="num mono-val">
                        <span>{fmtSec(row.turn_latency.p50_ms)}</span>
                        <span className="mini-waterfall" aria-hidden="true">
                          <span
                            className="mw-llm"
                            style={{ width: `${row.llm_wait_share * 100}%` }}
                          />
                          <span
                            className="mw-tools"
                            style={{ width: `${row.tool_exec_share * 100}%` }}
                          />
                          <span
                            className="mw-cas"
                            style={{ width: `${Math.max(row.cas_overhead_share * 100, 3)}%` }}
                          />
                        </span>
                      </td>
                      <td className="num mono-val">
                        <TokenCompositionBar
                          promptTokens={row.total_prompt_tokens}
                          cachedPromptTokens={row.total_cached_prompt_tokens}
                          completionTokens={row.total_completion_tokens}
                          reasoningTokens={row.total_reasoning_tokens ?? 0}
                          turns={row.turns}
                          exactMeteringRate={row.exact_token_metering_rate}
                          compact
                          tone="light"
                        />
                        <span className="tok-cache-caption">
                          {Math.round(row.kv_cache_hit_rate * 100)}% cached
                        </span>
                      </td>
                      <td className="num mono-val">
                        {isProDesk ? (
                          row.tokens_per_verified_line != null ? (
                            Math.round(row.tokens_per_verified_line).toLocaleString()
                          ) : (
                            '—'
                          )
                        ) : (
                          <span className="pro-cell-lock">
                            <Icon name="lock" size={12} /> Pro
                          </span>
                        )}
                      </td>
                      <td className="num mono-val">
                        <span className="expand-wrap">
                          {isProDesk ? (
                            <span>{row.ergonomic_friction_per_100_turns.toFixed(1)}</span>
                          ) : (
                            <span className="pro-cell-lock">
                              <Icon name="lock" size={12} /> Pro
                            </span>
                          )}
                          <Icon
                            name="chevron-down"
                            size={16}
                            className={`row-chev ${isOpen ? 'is-open' : ''}`}
                          />
                        </span>
                      </td>
                    </tr>

                    {isOpen && (
                      <tr className="drawer-row">
                        <td colSpan={8}>
                          <div className="ink-plate drawer-plate">
                            <div className="drawer-takehome">
                              <div>
                                <p className="drawer-takehome__label">Developer take-home</p>
                                <p className="drawer-takehome__text">{row.take_home}</p>
                              </div>
                                <div className="drawer-badges">
                                  <span className="drawer-chip">
                                    Zenith #{row.rank_zenith} · Token Rank #{row.rank_tokens}
                                  </span>
                                  {isProDesk && (
                                    <>
                                      <span className="drawer-chip">
                                        Billing: {billingSummary(row)}
                                      </span>
                                      <span className="drawer-chip">
                                        Bottleneck: {row.dominant_bottleneck.replace('_', ' ')}
                                      </span>
                                    </>
                                  )}
                                  {onToggleWatch && (
                                    <button
                                      type="button"
                                      className={`watch-pin-btn ${watchlist.includes(row.model) ? 'is-pinned' : ''}`}
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        onToggleWatch(row.model);
                                      }}
                                    >
                                      {watchlist.includes(row.model)
                                        ? 'Pinned to Watchlist'
                                        : '+ Pin to Watchlist'}
                                    </button>
                                  )}
                                  <Link
                                    href={`/rankings/economics?model=${encodeURIComponent(row.model)}`}
                                    className="drawer-chip rk-drawer-link"
                                    onClick={(e) => e.stopPropagation()}
                                  >
                                    Inspect in Economics →
                                  </Link>
                                  <Link
                                    href={`/rankings/compare?a=${encodeURIComponent(row.model)}`}
                                    className="drawer-chip rk-drawer-link"
                                    onClick={(e) => e.stopPropagation()}
                                  >
                                    Compare Workday →
                                  </Link>
                                </div>
                            </div>

                            <div className="rk-token-drawer">
                              <div className="rk-token-drawer__head">
                                <h3>Token Usage &amp; KV Prompt Cache Breakdown</h3>
                                <span>
                                  {Math.round(row.kv_cache_hit_rate * 100)}% prompt cache reuse ·{' '}
                                  {row.exact_token_metering_rate != null
                                    ? `${Math.round(row.exact_token_metering_rate * 100)}% provider-exact metering`
                                    : `${row.turns} turns observed`}
                                </span>
                              </div>
                              <TokenCompositionBar
                                promptTokens={row.total_prompt_tokens}
                                cachedPromptTokens={row.total_cached_prompt_tokens}
                                completionTokens={row.total_completion_tokens}
                                reasoningTokens={row.total_reasoning_tokens ?? 0}
                                turns={row.turns}
                                tokensPerVerifiedShip={row.tokens_per_verified_ship ?? null}
                                exactMeteringRate={row.exact_token_metering_rate}
                                tone="dark"
                              />
                            </div>

                            {isProDesk ? (
                              <div className="drawer-grid">
                                <div className="drawer-col">
                                  <h3>5-Pillar Score Attribution</h3>
                                  <ul className="score-bars">
                                    {[
                                      ['Verified Ship & Checks', row.score_breakdown.verified_ship_pts, 30],
                                      ['Prompt Cache Reuse', row.score_breakdown.cache_discipline_pts, 20],
                                      ['Turn Speed (p50)', row.score_breakdown.responsiveness_pts, 20],
                                      ['Parallel Tool Use', row.score_breakdown.dag_parallelism_pts, 15],
                                      ['Low Ergonomic Friction', row.score_breakdown.low_friction_pts, 15],
                                    ].map(([label, pts, max]) => (
                                      <li key={label as string}>
                                        <div className="score-bars__head">
                                          <span>{label as string}</span>
                                          <code>
                                            {(pts as number).toFixed(1)} / {max as number}
                                          </code>
                                        </div>
                                        <div className="score-bars__track">
                                          <span
                                            className="score-bars__fill"
                                            style={{
                                              width: `${((pts as number) / (max as number)) * 100}%`,
                                            }}
                                          />
                                        </div>
                                      </li>
                                    ))}
                                  </ul>
                                  <p className="drawer-footnote">
                                    Unadjusted score{' '}
                                    <code>{row.score_breakdown.raw_score.toFixed(1)}</code> →{' '}
                                    sample-confidence adjusted{' '}
                                    <code>
                                      {row.score_breakdown.confidence_adjusted_score.toFixed(1)}
                                    </code>{' '}
                                    (confidence{' '}
                                    <code>{Math.round(row.sample_confidence * 100)}%</code> across{' '}
                                    <code>{row.turns}</code> turns).
                                  </p>
                                </div>

                                <div className="drawer-col">
                                  <h3>Latency Waterfall, Tail Predictability &amp; Workday</h3>
                                  <div
                                    className="drawer-wf-bar"
                                    aria-label="Proportional latency waterfall"
                                  >
                                    <span
                                      className="race-seg--llm"
                                      style={{ width: `${row.llm_wait_share * 100}%` }}
                                      title={`Model Wait ${Math.round(row.llm_wait_share * 100)}%`}
                                    />
                                    <span
                                      className="race-seg--tools"
                                      style={{ width: `${row.tool_exec_share * 100}%` }}
                                      title={`Tool Exec ${Math.round(row.tool_exec_share * 100)}%`}
                                    />
                                    <span
                                      className="race-seg--cas"
                                      style={{
                                        width: `${Math.max(row.cas_overhead_share * 100, 2)}%`,
                                      }}
                                      title={`Checkpoints ${Math.round(row.cas_overhead_share * 100)}%`}
                                    />
                                    <span
                                      className="race-seg--approval"
                                      style={{ width: `${row.approval_wait_share * 100}%` }}
                                      title={`Approval ${Math.round(row.approval_wait_share * 100)}%`}
                                    />
                                  </div>
                                  <dl className="drawer-stats">
                                    <div>
                                      <dt>Turn p50 / p95 / p99</dt>
                                      <dd>
                                        {fmtSec(row.turn_latency.p50_ms)} /{' '}
                                        {fmtSec(row.turn_latency.p95_ms)} /{' '}
                                        {fmtSec(row.turn_latency.p99_ms)}
                                      </dd>
                                    </div>
                                    <div>
                                      <dt>Tail predictability</dt>
                                      <dd>
                                        {row.predictability_grade} (
                                        {row.tail_jitter_ratio.toFixed(1)}× p95/p50)
                                      </dd>
                                    </div>
                                    <div>
                                      <dt>TTFT p50 / p95</dt>
                                      <dd>
                                        {fmtSec(row.ttft_latency.p50_ms)} /{' '}
                                        {fmtSec(row.ttft_latency.p95_ms)}
                                      </dd>
                                    </div>
                                    <div>
                                      <dt>40-turn workday wait</dt>
                                      <dd>
                                        {row.workday_40_turns.total_wait_minutes.toFixed(1)} min ·{' '}
                                        {row.workday_40_turns.expected_shipped_turns}/40 shipped
                                      </dd>
                                    </div>
                                    <div>
                                      <dt>Parallel tool width</dt>
                                      <dd>
                                        {row.avg_max_parallel_tools.toFixed(1)}× wide ·{' '}
                                        {row.coalesced_reads_per_turn.toFixed(1)} deduped
                                      </dd>
                                    </div>
                                    <div>
                                      <dt>Cache stability</dt>
                                      <dd>
                                        {Math.round(row.kv_prefix_stability_rate * 100)}% steady
                                      </dd>
                                    </div>
                                  </dl>
                                </div>
                              </div>
                            ) : (
                              <div className="drawer-pro-gate">
                                <div className="drawer-pro-gate__copy">
                                  <h3>
                                    <Icon name="lock" size={16} /> Full attribution &amp; tail risk
                                    reserved for Pro Desk
                                  </h3>
                                  <p>
                                    Public Tape keeps the headline score, verified ship rate, median{' '}
                                    <code>p50</code>, and developer take-home open. Pro Desk unlocks
                                    the 5-pillar point ledger, <code>p95/p99</code> tail jitter,{' '}
                                    <code>TTFT p95</code>, exact Tokens per Verified Line, Friction
                                    per 100 turns, and metered cost attribution.
                                  </p>
                                </div>
                                <div className="drawer-pro-gate__actions">
                                  {!serverEnforced && (
                                    <button
                                      type="button"
                                      className="btn btn--ultra drawer-gate-btn"
                                      onClick={() => onTierPreviewChange('pro_desk')}
                                    >
                                      Preview Pro Desk
                                    </button>
                                  )}
                                  <Link href="/analytics/desk" className="drawer-gate-link">
                                    Compare tiers &amp; Desk Key →
                                  </Link>
                                </div>
                              </div>
                            )}
                          </div>
                        </td>
                      </tr>
                    )}
                  </Fragment>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>
    </section>
  );
}
