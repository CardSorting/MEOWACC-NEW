// [LAYER: UI]
'use client';

import { useState } from 'react';
import Link from 'next/link';
import type { MarketShareSnapshot, TurnKindFilter } from '../../rankings/curatedTypes';
import { rankingProviderFactory } from '../../rankings/factory';
import { formatCompactTokenCount } from '../../lib/uiFormatters';

type ShareMode = 'verified_ship' | 'raw_tokens';

function fmtSec(ms: number): string {
  return ms >= 1000 ? `${(ms / 1000).toFixed(1)}s` : `${ms}ms`;
}

const fmtTokens = (n: number): string =>
  formatCompactTokenCount(n, { millionDecimals: 2, thousandDecimals: 0, plainZero: false });

interface MarketShareBoardProps {
  marketShare: MarketShareSnapshot;
  selectedProvider?: string;
  selectedCategory?: TurnKindFilter;
  onSelectProvider?: (provider: string) => void;
  onSelectCategory?: (category: TurnKindFilter) => void;
}

export function MarketShareBoard({
  marketShare,
  selectedProvider,
  selectedCategory,
  onSelectProvider,
  onSelectCategory,
}: MarketShareBoardProps) {
  const [shareMode, setShareMode] = useState<ShareMode>('verified_ship');
  const { providers, deployment_split: split, categories, spotlight } = marketShare;

  if (providers.length === 0) return null;

  const sortedProviders = [...providers].sort((a, b) =>
    shareMode === 'verified_ship'
      ? b.verified_ship_share - a.verified_ship_share
      : b.raw_token_share - a.raw_token_share,
  );

  const cloudShare =
    shareMode === 'verified_ship' ? split.cloud_metered_ship_share : split.cloud_metered_token_share;
  const localShare =
    shareMode === 'verified_ship'
      ? split.local_zero_cost_ship_share
      : split.local_zero_cost_token_share;
  const subShare =
    shareMode === 'verified_ship' ? split.subscription_ship_share : split.subscription_token_share;

  return (
    <section className="rk-share-section" aria-labelledby="rk-share-title">
      <div className="section-inner">
        {/* Instant Momentum Spotlight (OpenRouter Trending feedback loop upgraded with Verified Velocity) */}
        <div className="rk-spotlight-strip" aria-label="Live momentum spotlight">
          <div className="rk-spotlight-card">
            <span className="rk-spotlight-card__k">Top Rising Velocity</span>
            <strong>
              {spotlight.top_mover ? (
                <>
                  <code>{spotlight.top_mover.model}</code>{' '}
                  <span className="val-good-ink">
                    +{spotlight.top_mover.score_delta.toFixed(1)} pts
                  </span>
                </>
              ) : (
                'Steady cohort'
              )}
            </strong>
            <span className="rk-spotlight-card__sub">
              {spotlight.top_mover
                ? `${fmtSec(spotlight.top_mover.prior_p50_ms)} → ${fmtSec(spotlight.top_mover.recent_p50_ms)} median p50`
                : 'Tracking period-over-period movers'}
            </span>
          </div>

          <div className="rk-spotlight-card">
            <span className="rk-spotlight-card__k">Fastest Verified Model</span>
            <strong>
              {spotlight.fastest_verified_model ? (
                <>
                  <code>{spotlight.fastest_verified_model}</code>{' '}
                  <span className="val-good-ink">
                    {fmtSec(spotlight.fastest_verified_p50_ms ?? 0)}
                  </span>
                </>
              ) : (
                '—'
              )}
            </strong>
            <span className="rk-spotlight-card__sub">Lowest p50 with ≥70% verified ship rate</span>
          </div>

          <div className="rk-spotlight-card">
            <span className="rk-spotlight-card__k">Best Local Zero-Cost</span>
            <strong>
              {spotlight.best_local_model ? (
                <>
                  <code>{spotlight.best_local_model}</code>{' '}
                  <span className="val-good-ink">
                    {Math.round((spotlight.best_local_ship_rate ?? 0) * 100)}%
                  </span>
                </>
              ) : (
                'No local turns yet'
              )}
            </strong>
            <span className="rk-spotlight-card__sub">$0.0000/run · Zero code leaves laptop</span>
          </div>

          <div className="rk-spotlight-card">
            <span className="rk-spotlight-card__k">Biggest Rank Inversion</span>
            <strong>
              {spotlight.biggest_inversion_model ? (
                <>
                  <code>{spotlight.biggest_inversion_model}</code>{' '}
                  <span className="val-pink-ink">+{spotlight.biggest_inversion_delta} vs tokens</span>
                </>
              ) : (
                'Aligned'
              )}
            </strong>
            <span className="rk-spotlight-card__sub">Undervalued on raw token leaderboards</span>
          </div>
        </div>

        {/* Main Dual-Mode Market Share & Provider Scoreboard Ink Plate */}
        <div className="ink-plate rk-share-plate">
          <div className="rk-share-head">
            <div>
              <h2 id="rk-share-title" className="econ-plate__title">
                Provider Market Share &amp; Deployment Split
              </h2>
              <p className="econ-plate__sub">
                {shareMode === 'verified_ship'
                  ? 'Ranked by Verified Shipped Share — proportional share of completed, CI-passing, non-rolled-back coding turns.'
                  : 'OpenRouter-style Raw Token Share — flip back to Verified Shipped Share to watch token-thrashing labs deflate.'}
              </p>
            </div>

            <div className="seg-inline" role="tablist" aria-label="Market share denominator">
              <button
                type="button"
                role="tab"
                aria-selected={shareMode === 'verified_ship'}
                className={shareMode === 'verified_ship' ? 'is-active' : ''}
                onClick={() => setShareMode('verified_ship')}
              >
                Verified Ship Share
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={shareMode === 'raw_tokens'}
                className={shareMode === 'raw_tokens' ? 'is-active' : ''}
                onClick={() => setShareMode('raw_tokens')}
              >
                Raw Token Share
              </button>
            </div>
          </div>

          {/* Stacked Proportional Market Share Bar */}
          <div className="rk-stacked-wrap">
            <div
              className="rk-stacked-bar"
              role="img"
              aria-label={`Stacked provider share by ${shareMode === 'verified_ship' ? 'verified shipped turns' : 'raw token volume'}`}
            >
              {sortedProviders.map((p) => {
                const pct =
                  (shareMode === 'verified_ship' ? p.verified_ship_share : p.raw_token_share) * 100;
                if (pct <= 0.2) return null;
                const guide = rankingProviderFactory.getGuide(p.provider);
                const color = p.color_hex || guide.accent.colorHex;
                return (
                  <span
                    key={p.provider}
                    className="rk-stacked-seg"
                    style={{ width: `${pct}%`, backgroundColor: color }}
                    title={`${guide.displayName} (${p.provider}): ${pct.toFixed(1)}%`}
                  />
                );
              })}
            </div>
            <div className="rk-stacked-legend">
              {sortedProviders.map((p) => {
                const pct =
                  (shareMode === 'verified_ship' ? p.verified_ship_share : p.raw_token_share) * 100;
                const guide = rankingProviderFactory.getGuide(p.provider);
                const color = p.color_hex || guide.accent.colorHex;
                return (
                  <span key={p.provider} className="rk-stacked-legend__item">
                    <i style={{ backgroundColor: color }} aria-hidden="true" />
                    <strong>{guide.displayName}</strong>
                    <code>{pct.toFixed(1)}%</code>
                  </span>
                );
              })}
            </div>
          </div>

          {/* Two-Column Split: Provider Scoreboard + Deployment / Workflow Breakdown */}
          <div className="rk-share-grid">
            <div style={{ overflowX: 'auto' }}>
              <table className="rk-tel-table">
                <thead>
                  <tr>
                    <th scope="col">Provider</th>
                    <th scope="col" className="num">
                      {shareMode === 'verified_ship' ? 'Ship Share' : 'Token Share'}
                    </th>
                    <th scope="col" className="num">Share Δ</th>
                    <th scope="col" className="num">Velocity</th>
                    <th scope="col" className="num">p50</th>
                    <th scope="col" className="num">Cache</th>
                  </tr>
                </thead>
                <tbody>
                  {sortedProviders.map((p) => {
                    const activeShare =
                      shareMode === 'verified_ship' ? p.verified_ship_share : p.raw_token_share;
                    const deltaPts = p.share_illusion_delta * 100;
                    const guide = rankingProviderFactory.getGuide(p.provider);
                    const color = p.color_hex || guide.accent.colorHex;
                    const isSelected =
                      selectedProvider &&
                      rankingProviderFactory.normalizeProviderId(selectedProvider) ===
                        rankingProviderFactory.normalizeProviderId(p.provider);
                    return (
                      <tr
                        key={p.provider}
                        className={`rk-prov-row ${isSelected ? 'is-selected' : ''}`}
                      >
                        <td>
                          {onSelectProvider ? (
                            <button
                              type="button"
                              className="rk-prov-btn"
                              onClick={() =>
                                onSelectProvider(isSelected ? 'all' : p.provider)
                              }
                            >
                              <span
                                className="rk-prov-mono rk-prov-mono--sm"
                                style={{
                                  backgroundColor: guide.accent.bg,
                                  borderColor: guide.accent.border,
                                  color: guide.accent.text,
                                }}
                                aria-hidden="true"
                              >
                                {p.monogram || guide.monogram}
                              </span>
                              <span>{p.display_name || guide.displayName}</span>
                              <small>{p.model_count}m · {p.turns}t</small>
                            </button>
                          ) : (
                            <Link
                              href={`/rankings/models?provider=${encodeURIComponent(p.provider)}`}
                              className="rk-prov-btn"
                            >
                              <span
                                className="rk-prov-mono rk-prov-mono--sm"
                                style={{
                                  backgroundColor: guide.accent.bg,
                                  borderColor: guide.accent.border,
                                  color: guide.accent.text,
                                }}
                                aria-hidden="true"
                              >
                                {p.monogram || guide.monogram}
                              </span>
                              <span>{p.display_name || guide.displayName}</span>
                              <small>{p.model_count}m · {fmtTokens(p.total_tokens)}</small>
                            </Link>
                          )}
                        </td>
                        <td className="num">
                          <div className="rk-share-cell">
                            <code>{(activeShare * 100).toFixed(1)}%</code>
                            <span className="rk-mini-track" aria-hidden="true">
                              <span
                                style={{
                                  width: `${Math.min(100, activeShare * 100)}%`,
                                  backgroundColor: color,
                                }}
                              />
                            </span>
                          </div>
                        </td>
                        <td className="num">
                          <span
                            className={`rk-delta-tag ${
                              deltaPts > 2
                                ? 'rk-delta-tag--pos'
                                : deltaPts < -2
                                  ? 'rk-delta-tag--neg'
                                  : ''
                            }`}
                            title="Verified Shipped Share minus Raw Token Share"
                          >
                            {deltaPts >= 0 ? `+${deltaPts.toFixed(1)}%` : `${deltaPts.toFixed(1)}%`}
                          </span>
                        </td>
                        <td className="num">{p.weighted_velocity_score.toFixed(1)}</td>
                        <td className="num">{fmtSec(p.median_p50_ms)}</td>
                        <td className="num">{Math.round(p.kv_cache_hit_rate * 100)}%</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>

            <div className="rk-share-side">
              <div className="rk-side-card">
                <h3>Cloud Metered vs. Local Zero-Cost Split</h3>
                <p className="rk-side-sub">
                  Honest deployment share (upgrading OpenRouter&apos;s Closed vs. Open-Weight split
                  to capture local $0.00 runs).
                </p>
                <div className="rk-deploy-bars">
                  <div className="rk-deploy-row">
                    <div>
                      <span>Cloud Metered</span>
                      <code>{(cloudShare * 100).toFixed(1)}%</code>
                    </div>
                    <div className="rk-deploy-track">
                      <span
                        style={{ width: `${cloudShare * 100}%`, backgroundColor: '#3a5ee0' }}
                      />
                    </div>
                  </div>
                  <div className="rk-deploy-row">
                    <div>
                      <span>Local Zero-Cost ($0.00)</span>
                      <code>{(localShare * 100).toFixed(1)}%</code>
                    </div>
                    <div className="rk-deploy-track">
                      <span
                        style={{ width: `${localShare * 100}%`, backgroundColor: '#30d158' }}
                      />
                    </div>
                  </div>
                  <div className="rk-deploy-row">
                    <div>
                      <span>Subscription</span>
                      <code>{(subShare * 100).toFixed(1)}%</code>
                    </div>
                    <div className="rk-deploy-track">
                      <span
                        style={{ width: `${subShare * 100}%`, backgroundColor: '#a9b9ff' }}
                      />
                    </div>
                  </div>
                </div>
              </div>

              {categories.length > 0 && (
                <div className="rk-side-card">
                  <h3>Coding Workflow Categories</h3>
                  <p className="rk-side-sub">
                    Real <code>HEAV3NS-MICRO</code> turn modes — click any category to filter the
                    leaderboard.
                  </p>
                  <ul className="rk-cat-list">
                    {categories.map((cat) => {
                      const active = selectedCategory === cat.category;
                      return (
                        <li key={cat.category}>
                          {onSelectCategory ? (
                            <button
                              type="button"
                              className={`rk-cat-row ${active ? 'is-active' : ''}`}
                              onClick={() =>
                                onSelectCategory(
                                  active ? 'all' : (cat.category as TurnKindFilter),
                                )
                              }
                            >
                              <div>
                                <strong>{cat.label}</strong>
                                <span>
                                  {cat.top_model ? `Leader: ${cat.top_model}` : `${cat.turns} turns`}
                                </span>
                              </div>
                              <div className="rk-cat-row__right">
                                <code>{Math.round(cat.share * 100)}%</code>
                                <span>{Math.round(cat.verified_ship_rate * 100)}% ship</span>
                              </div>
                            </button>
                          ) : (
                            <Link
                              href={`/rankings/models?category=${encodeURIComponent(cat.category)}`}
                              className="rk-cat-row"
                            >
                              <div>
                                <strong>{cat.label}</strong>
                                <span>
                                  {cat.top_model ? `Leader: ${cat.top_model}` : `${cat.turns} turns`}
                                </span>
                              </div>
                              <div className="rk-cat-row__right">
                                <code>{Math.round(cat.share * 100)}%</code>
                                <span>{Math.round(cat.verified_ship_rate * 100)}% ship</span>
                              </div>
                            </Link>
                          )}
                        </li>
                      );
                    })}
                  </ul>
                </div>
              )}
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
