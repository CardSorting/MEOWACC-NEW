// [LAYER: UI]
'use client';

import { Fragment, type RefObject } from 'react';
import Link from 'next/link';
import { gradeCharacterForRating } from '../../creditwatch/pedagogy';
import type {
  CreditRatingCode,
  CreditWatchOverviewResponse,
  PillarId,
  ProviderRegistryEntry,
} from '../../creditwatch/types';
import {
  AuthorityBadge,
  CreditRatingBadge,
  CreditWatchPill,
  OutlookBadge,
} from './CreditWatchBadges';

export type RegistryFilter = 'all' | 'rated' | 'ig' | 'speculative' | 'watch' | 'nr';
export type RegistrySortKey = 'rating' | 'name' | 'turns' | 'volatility' | 'decided';

const PILLAR_SHORT: Record<PillarId, string> = {
  operational_reliability: 'I',
  execution_consistency: 'II',
  infrastructure_resilience: 'III',
  commercial_integrity: 'IV',
  platform_governance: 'V',
  behavioral_risk: 'VI',
};

interface RatingsRegistryPanelProps {
  overview: CreditWatchOverviewResponse;
  filteredRegistry: ProviderRegistryEntry[];
  isAdmin: boolean;
  gradeFilter: CreditRatingCode | null;
  registryFilter: RegistryFilter;
  search: string;
  searchInputRef: RefObject<HTMLInputElement | null>;
  sortKey: RegistrySortKey;
  sortDir: 'asc' | 'desc';
  expandedRowId: string | null;
  onRegistryFilterChange: (filter: RegistryFilter) => void;
  onSearchChange: (value: string) => void;
  onSort: (key: RegistrySortKey) => void;
  onToggleExpand: (providerId: string) => void;
  onOpenProviderOpinion: (providerId: string) => void;
  onOpenDesk: () => void;
  onOpenDeskForProvider: (providerId: string) => void;
}

export function RatingsRegistryPanel({
  overview,
  filteredRegistry,
  isAdmin,
  gradeFilter,
  registryFilter,
  search,
  searchInputRef,
  sortKey,
  sortDir,
  expandedRowId,
  onRegistryFilterChange,
  onSearchChange,
  onSort,
  onToggleExpand,
  onOpenProviderOpinion,
  onOpenDesk,
  onOpenDeskForProvider,
}: RatingsRegistryPanelProps) {
  const sortIndicator = (key: RegistrySortKey) =>
    sortKey === key ? (sortDir === 'asc' ? '▲' : '▼') : '↕';

  return (
    <section className="cw-plate">
      <div className="cw-plate__head">
        <div>
          <h2 className="cw-plate__title">
            Official Institutional Ratings Registry
            {gradeFilter ? ` — Filtered: ${gradeFilter}` : ''}
          </h2>
          <p className="cw-plate__sub">
            Independent credit standings across all {overview.stats.total_providers} Factory AI
            inference providers. Unobserved venues remain strictly NR rather than receiving
            unearned grades.
          </p>
        </div>
        {isAdmin && (
          <button type="button" className="cw-btn cw-btn--primary" onClick={onOpenDesk}>
            Open Analyst Desk
          </button>
        )}
      </div>

      <div className="cw-toolbar">
        <div className="cw-filter-group">
          {(
            [
              ['all', `All (${overview.registry.length})`],
              ['rated', `Rated (${overview.stats.rated_providers})`],
              ['ig', `Investment Grade (${overview.stats.investment_grade_count})`],
              [
                'speculative',
                `Speculative / D (${overview.stats.speculative_grade_count + overview.stats.default_count})`,
              ],
              ['watch', `On CreditWatch (${overview.stats.active_creditwatch_count})`],
              ['nr', `NR (${overview.stats.not_rated_count})`],
            ] as Array<[RegistryFilter, string]>
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              className={`cw-filter-btn ${registryFilter === id ? 'is-active' : ''}`}
              onClick={() => onRegistryFilterChange(id)}
            >
              {label}
            </button>
          ))}
        </div>
        <input
          ref={searchInputRef}
          id="cw-registry-search"
          name="cw-registry-search"
          type="search"
          className="cw-input"
          value={search}
          onChange={(e) => onSearchChange(e.target.value)}
          placeholder="Press / to filter by provider, rating (AAA, BBB, NR)..."
          aria-label="Filter ratings registry"
          style={{ minWidth: 280 }}
        />
      </div>

      <div className="cw-table-wrap">
        <table className="cw-table">
          <thead>
            <tr>
              <th>
                <button type="button" className="cw-th-sort" onClick={() => onSort('name')}>
                  Provider <span>{sortIndicator('name')}</span>
                </button>
              </th>
              <th>
                <button type="button" className="cw-th-sort" onClick={() => onSort('rating')}>
                  Rating <span>{sortIndicator('rating')}</span>
                </button>
              </th>
              <th>Outlook</th>
              <th>CreditWatch</th>
              <th>Authority</th>
              <th>Six Pillars (I–VI)</th>
              <th>
                <button type="button" className="cw-th-sort" onClick={() => onSort('volatility')}>
                  Volatility <span>{sortIndicator('volatility')}</span>
                </button>
              </th>
              <th>
                <button type="button" className="cw-th-sort" onClick={() => onSort('turns')}>
                  Evidence <span>{sortIndicator('turns')}</span>
                </button>
              </th>
              <th>Dossier</th>
            </tr>
          </thead>
          <tbody>
            {filteredRegistry.map((row) => {
              const isExpanded = expandedRowId === row.provider_id;
              const tf = row.transport_forensics;
              return (
                <Fragment key={row.provider_id}>
                  <tr>
                    <td>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                        <button
                          type="button"
                          className={`cw-expand-btn ${isExpanded ? 'is-open' : ''}`}
                          onClick={() => onToggleExpand(row.provider_id)}
                          aria-expanded={isExpanded}
                          aria-label={`Inspect ${row.display_name} credit summary`}
                          title="Expand inline credit dissection"
                        >
                          {isExpanded ? '▾' : '▸'}
                        </button>
                        <span
                          className="cmc-monogram"
                          style={{
                            background: row.color_hex,
                            width: 30,
                            height: 30,
                            fontSize: '0.7rem',
                            flexShrink: 0,
                          }}
                        >
                          {row.monogram}
                        </span>
                        <div>
                          <button
                            type="button"
                            onClick={() => onOpenProviderOpinion(row.provider_id)}
                            style={{
                              background: 'none',
                              border: 0,
                              padding: 0,
                              color: '#ffffff',
                              fontWeight: 800,
                              fontSize: '0.88rem',
                              cursor: 'pointer',
                              textAlign: 'left',
                            }}
                          >
                            {row.display_name}
                          </button>
                          <div style={{ fontSize: '0.74rem', color: '#9ba8cb' }}>
                            {row.tier_label} · {row.wire_protocol}
                          </div>
                        </div>
                      </div>
                    </td>
                    <td>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                        <img
                          src={gradeCharacterForRating(row.current_rating).src}
                          alt={gradeCharacterForRating(row.current_rating).title}
                          width={34}
                          height={34}
                          loading="lazy"
                          className="cw-chibi-mini"
                        />
                        <CreditRatingBadge rating={row.current_rating} />
                        <div>
                          <div style={{ fontSize: '0.75rem', fontWeight: 700, color: '#dfe7ff' }}>
                            {row.rating_classification}
                          </div>
                          {row.status !== 'active' && row.status !== 'not_rated' && (
                            <div
                              className="cw-mono"
                              style={{ fontSize: '0.68rem', color: '#ffc4d1' }}
                            >
                              {row.status.toUpperCase()}
                            </div>
                          )}
                        </div>
                      </div>
                    </td>
                    <td>
                      <OutlookBadge outlook={row.outlook} />
                    </td>
                    <td>
                      <CreditWatchPill direction={row.creditwatch} />
                    </td>
                    <td>
                      <AuthorityBadge authority={row.authority} />
                    </td>
                    <td>
                      <div className="cw-pillar-dots" title="Pillars I–VI assessment bands">
                        {row.pillar_bands.map(([pid, band]) => (
                          <span
                            key={pid}
                            className={`cw-pillar-dot cw-band--${band}`}
                            title={`${pid.replace(/_/g, ' ')}: ${band}`}
                          >
                            {PILLAR_SHORT[pid]}
                          </span>
                        ))}
                      </div>
                    </td>
                    <td className="cw-mono">
                      {row.behavioral_notch_penalty > 0 ? (
                        <span style={{ color: '#ffb340', fontWeight: 700 }}>
                          -{row.behavioral_notch_penalty} notch
                        </span>
                      ) : (
                        <span style={{ color: '#95a3c6' }}>0</span>
                      )}
                    </td>
                    <td>
                      <div className="cw-mono" style={{ fontSize: '0.76rem' }}>
                        {row.observed_turns.toLocaleString()} turns
                      </div>
                      <div style={{ fontSize: '0.72rem', color: '#9ba8cb' }}>
                        {row.evidence_sufficiency}
                        {row.external_evidence_count > 0
                          ? ` · ${row.external_evidence_count} ext`
                          : ''}
                      </div>
                    </td>
                    <td>
                      <div style={{ display: 'flex', gap: 6 }}>
                        <button
                          type="button"
                          className="cw-btn cw-btn--sm"
                          onClick={() => onOpenProviderOpinion(row.provider_id)}
                        >
                          Opinion
                        </button>
                        {isAdmin && (
                          <button
                            type="button"
                            className="cw-btn cw-btn--sm"
                            onClick={() => onOpenDeskForProvider(row.provider_id)}
                          >
                            Desk
                          </button>
                        )}
                      </div>
                    </td>
                  </tr>
                  {isExpanded && (
                    <tr className="cw-inspector-row">
                      <td colSpan={9}>
                        <div className="cw-inspector-box">
                          <div className="cw-inspector-box__head">
                            <div>
                              <strong>{row.display_name}</strong> ·{' '}
                              <span className="cw-mono" style={{ color: '#a9b9ff' }}>
                                Model Indicated: {row.algorithmic_indicated_rating}
                                {row.committee_override ? ' (Committee Override Active)' : ''}
                              </span>
                            </div>
                            <div style={{ display: 'flex', gap: 8 }}>
                              <button
                                type="button"
                                className="cw-btn cw-btn--sm cw-btn--primary"
                                onClick={() => onOpenProviderOpinion(row.provider_id)}
                              >
                                View Rating Breakdown
                              </button>
                              {isAdmin && (
                                <button
                                  type="button"
                                  className="cw-btn cw-btn--sm"
                                  onClick={() => onOpenDeskForProvider(row.provider_id)}
                                >
                                  Convene Committee
                                </button>
                              )}
                              <Link
                                href={`/providers/${row.provider_id}`}
                                className="cw-btn cw-btn--sm"
                              >
                                Exchange Telemetry
                              </Link>
                            </div>
                          </div>
                          <p className="cw-inspector-box__rationale">{row.headline_rationale}</p>
                          <div className="cw-inspector-box__meta">
                            <span>
                              Models: <strong>{row.active_models_count}</strong>/
                              {row.catalog_models_count} active
                            </span>
                            <span>
                              Triggers: <strong>{row.active_triggers_count}</strong> active
                            </span>
                            {tf && (
                              <>
                                <span>
                                  429s: <strong className="cw-mono">{tf.rate_limit_hits}</strong>
                                </span>
                                <span>
                                  5xx/Timeouts:{' '}
                                  <strong className="cw-mono">
                                    {tf.server_error_hits + tf.timeout_hits}
                                  </strong>
                                </span>
                                <span>
                                  Contract Faults:{' '}
                                  <strong className="cw-mono">{tf.contract_error_hits}</strong>
                                </span>
                                <span>
                                  Failovers:{' '}
                                  <strong className="cw-mono">{tf.provider_failover_turns}</strong>
                                  {tf.rescue_failover_turns > 0
                                    ? ` (${tf.rescue_failover_turns} rescued)`
                                    : ''}
                                </span>
                              </>
                            )}
                          </div>
                        </div>
                      </td>
                    </tr>
                  )}
                </Fragment>
              );
            })}
            {filteredRegistry.length === 0 && (
              <tr>
                <td colSpan={9} style={{ textAlign: 'center', padding: 28, color: '#9ba8cb' }}>
                  No providers match the active filter.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </section>
  );
}
