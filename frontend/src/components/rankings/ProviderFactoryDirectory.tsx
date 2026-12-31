// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import type { ProviderShareEntry } from '../../rankings/curatedTypes';
import { rankingProviderFactory } from '../../rankings/factory';
import type { RankingProviderTier } from '../../rankings/providers/types';

interface ProviderFactoryDirectoryProps {
  observedProviders: ProviderShareEntry[];
  selectedProvider: string;
  onSelectProvider: (provider: string) => void;
}

export function ProviderFactoryDirectory({
  observedProviders,
  selectedProvider,
  onSelectProvider,
}: ProviderFactoryDirectoryProps) {
  const [tierFilter, setTierFilter] = useState<'all' | RankingProviderTier>('all');
  const [showAllRegistered, setShowAllRegistered] = useState(false);
  const [dirSearch, setDirSearch] = useState('');

  const groups = useMemo(() => {
    const raw = rankingProviderFactory.groupDirectoryByTier(
      observedProviders,
      tierFilter,
      dirSearch,
    );
    if (showAllRegistered || dirSearch.trim().length > 0) return raw;
    // By default show all active telemetry providers + top 3 flagship/local standbys per tier so the page stays compact
    return raw
      .map((g) => ({
        ...g,
        providers: g.providers.filter((p, idx) => p.active || idx < 3),
      }))
      .filter((g) => g.providers.length > 0);
  }, [observedProviders, tierFilter, showAllRegistered, dirSearch]);

  const activeCount = observedProviders.filter((p) => p.turns > 0).length;
  const totalRegistered = rankingProviderFactory.registeredCount();

  return (
    <section className="rk-factory-section" aria-labelledby="rk-factory-title">
      <div className="section-inner">
        <div className="rk-factory-head">
          <div>
            <h2 id="rk-factory-title" className="studio-h2">
              Provider &amp; Model Factory Registry
            </h2>
            <p className="studio-sub">
              {totalRegistered} modular provider adapters registered in{' '}
              <code>RankingProviderFactory</code> ({activeCount} currently active in{' '}
              <code>HEAV3NS-MICRO</code> telemetry). Click any active provider to isolate its
              models in the leaderboard above.
            </p>
          </div>
          <div className="rk-factory-controls">
            <input
              type="search"
              className="rk-search-input"
              placeholder={`Search all ${totalRegistered} providers & models…`}
              value={dirSearch}
              onChange={(e) => setDirSearch(e.target.value)}
              aria-label="Search provider factory registry"
            />
            <div className="rk-tier-pills" role="tablist" aria-label="Provider factory tier">
              <button
                type="button"
                role="tab"
                aria-selected={tierFilter === 'all'}
                className={tierFilter === 'all' ? 'is-active' : ''}
                onClick={() => setTierFilter('all')}
              >
                All Tiers
              </button>
              {rankingProviderFactory.allTiers().map((t) => (
                <button
                  key={t.id}
                  type="button"
                  role="tab"
                  aria-selected={tierFilter === t.id}
                  className={tierFilter === t.id ? 'is-active' : ''}
                  onClick={() => setTierFilter(t.id)}
                >
                  {t.shortLabel}
                </button>
              ))}
            </div>
            <label className="rk-factory-toggle">
              <input
                type="checkbox"
                checked={showAllRegistered}
                onChange={(e) => setShowAllRegistered(e.target.checked)}
              />
              <span>Show all {totalRegistered} adapters</span>
            </label>
          </div>
        </div>

        <div className="rk-factory-groups">
          {groups.map((group) => (
            <div key={group.tier} className="rk-factory-group">
              <div className="rk-factory-group__head">
                <h3>{group.title}</h3>
                <p>{group.subtitle}</p>
              </div>
              <div className="rk-factory-grid">
                {group.providers.map((entry) => {
                  const { guide } = entry;
                  const isSelected =
                    selectedProvider.toLowerCase() === guide.id.toLowerCase();
                  return (
                    <article
                      key={guide.id}
                      className={`rk-factory-card ${entry.active ? 'is-active-data' : 'is-standby'} ${isSelected ? 'is-selected' : ''}`}
                    >
                      <div className="rk-factory-card__top">
                        <span
                          className="rk-prov-mono"
                          style={{
                            backgroundColor: '#0d101c',
                            borderColor: guide.accent.colorHex,
                            color: guide.accent.text,
                          }}
                          aria-hidden="true"
                        >
                          {guide.monogram}
                        </span>
                        <div className="rk-factory-card__id">
                          <strong>{guide.displayName}</strong>
                          <code>{guide.id}</code>
                        </div>
                        <span
                          className={`rk-factory-status ${entry.active ? 'rk-factory-status--live' : ''}`}
                        >
                          {entry.active
                            ? `${entry.observedTurns.toLocaleString()} turns`
                            : 'Registered'}
                        </span>
                      </div>

                      <p className="rk-factory-card__desc">{guide.bestFor}</p>

                      <div className="rk-factory-card__meta">
                        <span>{rankingProviderFactory.formatWireProtocol(guide.wireProtocol)}</span>
                        <span>{guide.billingHint}</span>
                        {entry.active && (
                          <code>{(entry.verifiedShipShare * 100).toFixed(1)}% ship share</code>
                        )}
                      </div>

                      {guide.models.length > 0 && (
                        <div className="rk-factory-card__models" aria-label="Catalog models">
                          {guide.models.slice(0, 4).map((m) => (
                            <span key={m.id} className="rk-factory-model-chip" title={m.summary}>
                              <code>{m.id}</code>
                              <small>{m.role}</small>
                            </span>
                          ))}
                        </div>
                      )}

                      <div className="rk-factory-card__foot">
                        {entry.active ? (
                          <button
                            type="button"
                            className="rk-factory-filter-btn"
                            onClick={() => {
                              onSelectProvider(isSelected ? 'all' : guide.id);
                              if (typeof window !== 'undefined') {
                                window.scrollTo({ top: 120, behavior: 'smooth' });
                              }
                            }}
                          >
                            {isSelected
                              ? 'Showing in leaderboard (Clear)'
                              : `Filter ${entry.observedModels} live model${entry.observedModels === 1 ? '' : 's'} →`}
                          </button>
                        ) : (
                          <span className="rk-factory-standby-note">
                            Awaiting verified HEAV3NS-MICRO receipts
                          </span>
                        )}
                      </div>
                    </article>
                  );
                })}
              </div>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}
