// [LAYER: UI]
'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import Link from 'next/link';
import {
  CHESS_LEAGUE_TIERS,
  CHESS_POOLS,
  getLeagueColor,
  parsePoolSlug,
  type ChessArenaOverviewPayload,
  type ChessLeaderboardEntry,
  type ChessPoolId,
} from '../../chess/schemas/arena';
import { fetchArenaOverview, fetchPoolLeaderboard } from '../../chess/api/arenaClient';
import { CrownEmblem, PoolTempoIcon } from './ChessEmblems';
import { ChessWorldShell } from './ChessWorldShell';

export function ChessLeaderboardClient() {
  const [pool, setPool] = useState<ChessPoolId>('blitz');
  const [poolHydrated, setPoolHydrated] = useState(false);
  const [includeProvisional, setIncludeProvisional] = useState(true);
  const [searchQuery, setSearchQuery] = useState('');
  const [autoRefresh, setAutoRefresh] = useState(true);
  const [overview, setOverview] = useState<ChessArenaOverviewPayload | null>(null);
  const [entries, setEntries] = useState<ChessLeaderboardEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [lastUpdatedLabel, setLastUpdatedLabel] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reqIdRef = useRef(0);
  const abortRef = useRef<AbortController | null>(null);

  useEffect(() => {
    if (typeof window !== 'undefined') {
      const fromUrl = parsePoolSlug(new URLSearchParams(window.location.search).get('pool'));
      if (fromUrl) setPool(fromUrl);
    }
    setPoolHydrated(true);
  }, []);

  const handleSelectPool = useCallback((nextPool: ChessPoolId) => {
    setPool(nextPool);
    if (typeof window !== 'undefined') {
      const url = new URL(window.location.href);
      url.searchParams.set('pool', nextPool);
      window.history.replaceState(null, '', url.toString());
    }
  }, []);

  const loadData = useCallback(
    async (selectedPool: ChessPoolId, showProv: boolean, silent = false) => {
      abortRef.current?.abort();
      const controller = new AbortController();
      abortRef.current = controller;
      const reqId = ++reqIdRef.current;

      if (silent) {
        setRefreshing(true);
      } else {
        setLoading(true);
      }
      setError(null);

      try {
        const [ov, lb] = await Promise.all([
          fetchArenaOverview(controller.signal),
          fetchPoolLeaderboard(selectedPool, showProv, 100, controller.signal),
        ]);
        if (reqId !== reqIdRef.current) return;
        setOverview(ov);
        setEntries(lb.entries);
        setLastUpdatedLabel(
          new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' })
        );
      } catch (err) {
        if (controller.signal.aborted || reqId !== reqIdRef.current) return;
        setError(err instanceof Error ? err.message : 'Unable to load Hall of Ranks.');
      } finally {
        if (reqId === reqIdRef.current) {
          setLoading(false);
          setRefreshing(false);
        }
      }
    },
    []
  );

  useEffect(() => {
    if (!poolHydrated) return;
    void loadData(pool, includeProvisional, false);
    if (!autoRefresh) {
      return () => abortRef.current?.abort();
    }
    const timer = window.setInterval(() => {
      void loadData(pool, includeProvisional, true);
    }, 15_000);
    return () => {
      window.clearInterval(timer);
      abortRef.current?.abort();
    };
  }, [poolHydrated, pool, includeProvisional, autoRefresh, loadData]);

  const filteredEntries = searchQuery.trim()
    ? entries.filter((row) => {
        const q = searchQuery.trim().toLowerCase();
        return (
          row.display_name.toLowerCase().includes(q) ||
          row.league_label.toLowerCase().includes(q)
        );
      })
    : entries;

  const podium = !searchQuery.trim() ? filteredEntries.slice(0, 3) : [];

  return (
    <ChessWorldShell active="leaderboard">
      <section className="cw-hero cw-hero--observatory">
        <div className="cw-shell cw-banner-head">
          <div className="cw-heading-row" style={{ marginBottom: 0 }}>
            <div>
              <h1 className="cw-h1" style={{ fontSize: 'clamp(1.95rem, 3.4vw, 2.85rem)' }}>
                Hall of Ranks
              </h1>
              <p className="cw-lead" style={{ marginTop: 10 }}>
                Live Glicko-2 standings across the three crystalline conduits — Bullet, Blitz, and
                Rapid — crowned by the Nocturne Sovereign spire.
              </p>
            </div>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
              <button
                type="button"
                onClick={() => setAutoRefresh((v) => !v)}
                className={`cw-btn-mini${autoRefresh ? ' cw-btn-mini--live' : ''}`}
              >
                {autoRefresh ? 'Live 15s' : 'Paused'}
              </button>
              <button
                type="button"
                onClick={() => void loadData(pool, includeProvisional, entries.length > 0)}
                className="cw-btn-mini"
              >
                {refreshing ? 'Syncing…' : 'Refresh'}
              </button>
              <Link href="/chess/codex" className="cw-btn-mini">
                Rating Rules →
              </Link>
            </div>
          </div>
        </div>
      </section>

      <section className="cw-section" style={{ paddingTop: 28 }}>
        <div className="cw-shell">

          <div className="cw-pool-grid" style={{ marginBottom: 26 }}>
            {CHESS_POOLS.map((spec) => {
              const summary = overview?.pools.find((p) => p.pool === spec.id);
              const isSelected = pool === spec.id;
              return (
                <button
                  key={spec.id}
                  type="button"
                  onClick={() => handleSelectPool(spec.id)}
                  className={`cw-pool-card${isSelected ? ' cw-pool-card--active' : ''}`}
                  style={{ textAlign: 'left', cursor: 'pointer' }}
                >
                  <div className="cw-pool-card__top">
                    <span
                      style={{
                        display: 'inline-flex',
                        alignItems: 'center',
                        gap: 8,
                        fontFamily: 'var(--font-display, Archivo, sans-serif)',
                        fontSize: 17,
                        fontWeight: 800,
                        color: isSelected ? '#e8c987' : spec.accent,
                      }}
                    >
                      <PoolTempoIcon pool={spec.id} size={16} />
                      {spec.label}
                    </span>
                    <span className="cw-mono" style={{ fontSize: 11.5, color: '#c5bedb' }}>
                      {spec.controlsLabel}
                    </span>
                  </div>
                  <div className="cw-pool-card__stats">
                    <div className="cw-stat-cell">
                      <span className="cw-stat-cell__val">{summary?.queued_players ?? 0}</span>
                      <span className="cw-stat-cell__lbl">Queue</span>
                    </div>
                    <div className="cw-stat-cell">
                      <span className="cw-stat-cell__val">{summary?.active_matches ?? 0}</span>
                      <span className="cw-stat-cell__lbl">Live</span>
                    </div>
                    <div className="cw-stat-cell">
                      <span className="cw-stat-cell__val">{summary?.ranked_players ?? 0}</span>
                      <span className="cw-stat-cell__lbl">Ranked</span>
                    </div>
                  </div>
                </button>
              );
            })}
          </div>

          {podium.length > 0 && (
            <div className="cw-pool-grid" style={{ marginBottom: 24 }}>
              {podium.map((player) => (
                <div
                  key={player.account_id}
                  className="cw-astral-panel cw-astral-panel--gold"
                  style={{ padding: '16px 18px' }}
                >
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                    <span
                      className="cw-mono"
                      style={{
                        display: 'inline-flex',
                        alignItems: 'center',
                        gap: 6,
                        color: '#e8c987',
                        fontWeight: 700,
                        fontSize: 13,
                      }}
                    >
                      <CrownEmblem size={14} color="#e8c987" />
                      Rank #{player.rank}
                    </span>
                    <span style={{ fontSize: 12, fontWeight: 700, color: getLeagueColor(player.league) }}>
                      {player.league_label}
                    </span>
                  </div>
                  <div style={{ fontSize: 18, fontWeight: 800, color: '#f6f2ff', marginTop: 8 }}>
                    {player.display_name}
                  </div>
                  <div className="cw-mono" style={{ fontSize: 13, color: '#c5bedb', marginTop: 6 }}>
                    {player.rating}{player.provisional ? '?' : ''} ELO · {player.wins}W-{player.draws}D-{player.losses}L ({player.win_rate_pct.toFixed(1)}%)
                  </div>
                </div>
              ))}
            </div>
          )}

          <div className="cw-controls-bar">
            <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
              <span style={{ fontSize: 14, fontWeight: 700, color: '#f6f2ff' }}>
                {pool.toUpperCase()} Ladder ({filteredEntries.length}
                {filteredEntries.length !== entries.length ? ` / ${entries.length}` : ''} players)
              </span>
              {lastUpdatedLabel && (
                <span className="cw-mono" style={{ fontSize: 11.5, color: '#8e86ab' }}>
                  {refreshing ? 'Syncing…' : `Updated ${lastUpdatedLabel}`}
                </span>
              )}
            </div>

            <div style={{ display: 'flex', alignItems: 'center', gap: 12, flexWrap: 'wrap' }}>
              <input
                type="search"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Filter player or league…"
                aria-label="Filter leaderboard by player or league"
                className="cw-input"
              />
              <label style={{ display: 'inline-flex', alignItems: 'center', gap: 8, fontSize: 12.5, color: '#c5bedb', cursor: 'pointer' }}>
                <input
                  type="checkbox"
                  checked={includeProvisional}
                  onChange={(e) => setIncludeProvisional(e.target.checked)}
                />
                Include provisional (?)
              </label>
            </div>
          </div>

          {error && (
            <div
              className="cw-astral-panel"
              style={{
                padding: '12px 16px',
                marginBottom: 14,
                borderColor: 'rgba(251, 113, 133, 0.42)',
                color: '#fda4af',
                display: 'flex',
                justifyContent: 'space-between',
                alignItems: 'center',
              }}
            >
              <span>{error}</span>
              <button
                type="button"
                onClick={() => void loadData(pool, includeProvisional, false)}
                className="cw-btn-mini"
              >
                Retry
              </button>
            </div>
          )}

          <div className="cw-table-wrap">
            <table className="cw-table">
              <thead>
                <tr>
                  <th>#</th>
                  <th>Player</th>
                  <th>League</th>
                  <th className="is-num">ELO</th>
                  <th className="is-num">RD</th>
                  <th className="is-num">Peak</th>
                  <th className="is-num">W-D-L</th>
                  <th className="is-num">Win %</th>
                  <th className="is-num">Streak</th>
                </tr>
              </thead>
              <tbody>
                {loading ? (
                  <tr>
                    <td colSpan={9} style={{ textAlign: 'center', padding: 28, color: '#8e86ab' }}>
                      Loading live {pool} pool standings…
                    </td>
                  </tr>
                ) : filteredEntries.length === 0 ? (
                  <tr>
                    <td colSpan={9} style={{ textAlign: 'center', padding: 32, color: '#8e86ab' }}>
                      {entries.length === 0 ? (
                        <>
                          No completed rated matches in the {pool} pool yet. Open MEOW/ACC Chess (
                          <kbd className="cw-kbd">⇧⌘J</kbd>) and enter the Online Ranked queue to
                          set the inaugural #1 score.
                        </>
                      ) : (
                        <>No players match &ldquo;{searchQuery}&rdquo; in {pool}.</>
                      )}
                    </td>
                  </tr>
                ) : (
                  filteredEntries.map((row) => (
                    <tr key={`${row.pool}-${row.account_id}`}>
                      <td className="cw-mono" style={{ color: row.rank <= 3 ? '#e8c987' : '#8e86ab', fontWeight: 700 }}>
                        {row.rank}
                      </td>
                      <td style={{ fontWeight: 700, color: '#f6f2ff' }}>{row.display_name}</td>
                      <td style={{ color: getLeagueColor(row.league), fontWeight: 600 }}>{row.league_label}</td>
                      <td className="is-num" style={{ color: '#f6f2ff', fontWeight: 700 }}>
                        {row.rating}{row.provisional ? '?' : ''}
                      </td>
                      <td className="is-num">±{row.rd}</td>
                      <td className="is-num">{row.peak_rating}</td>
                      <td className="is-num">{row.wins}-{row.draws}-{row.losses}</td>
                      <td className="is-num" style={{ color: '#34d399' }}>{row.win_rate_pct.toFixed(1)}%</td>
                      <td
                        className="is-num"
                        style={{
                          color: row.streak > 0 ? '#34d399' : row.streak < 0 ? '#fb7185' : '#8e86ab',
                        }}
                      >
                        {row.streak > 0 ? `W${row.streak}` : row.streak < 0 ? `L${Math.abs(row.streak)}` : '—'}
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>

          <div style={{ marginTop: 34 }}>
            <h2 className="cw-h2" style={{ fontSize: '1.25rem', marginBottom: 14 }}>
              Nocturne League Tiers
            </h2>
            <div className="cw-league-strip">
              {CHESS_LEAGUE_TIERS.map((tier) => (
                <div key={tier.id} className="cw-league-pill">
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                    <span style={{ fontWeight: 700, fontSize: 13.5, color: tier.color }}>{tier.label}</span>
                    <span className="cw-mono" style={{ fontSize: 11.5, color: '#c5bedb' }}>{tier.rangeLabel}</span>
                  </div>
                  <span style={{ fontSize: 12, color: '#8e86ab' }}>{tier.motto}</span>
                </div>
              ))}
            </div>
          </div>
        </div>
      </section>
    </ChessWorldShell>
  );
}
