// [LAYER: UI]
'use client';

import { useCallback, useEffect, useState } from 'react';
import Link from 'next/link';

type ChessPool = 'bullet' | 'blitz' | 'rapid';

interface ChessPoolSummary {
  pool: ChessPool;
  label: string;
  queued_players: number;
  active_matches: number;
  ranked_players: number;
  completed_matches: number;
  average_rating: number;
  top_rating: number | null;
}

interface ChessLeaderboardEntry {
  rank: number;
  account_id: string;
  display_name: string;
  pool: ChessPool;
  rating: number;
  rd: number;
  provisional: boolean;
  league: string;
  league_label: string;
  peak_rating: number;
  games: number;
  wins: number;
  draws: number;
  losses: number;
  win_rate_pct: number;
  streak: number;
  best_streak: number;
}

interface ChessRecentMatch {
  match_id: string;
  pool: ChessPool;
  time_control_label: string;
  white_name: string;
  black_name: string;
  white_rating_before: number;
  black_rating_before: number;
  white_delta: number | null;
  black_delta: number | null;
  outcome: string | null;
  termination: string | null;
  moves: Array<{ san: string }>;
}

interface ArenaOverview {
  pools: ChessPoolSummary[];
  recent_matches: ChessRecentMatch[];
}

const POOL_TABS: Array<{ id: ChessPool; label: string; controls: string }> = [
  { id: 'bullet', label: 'Bullet', controls: '1+0 · 2+1' },
  { id: 'blitz', label: 'Blitz', controls: '3+0 · 3+2 · 5+0' },
  { id: 'rapid', label: 'Rapid', controls: '10+0 · 15+10' },
];

function formatDelta(delta: number | null): string {
  if (delta === null || delta === undefined) return '0';
  return delta > 0 ? `+${delta}` : `${delta}`;
}

export function ChessArenaClient() {
  const [pool, setPool] = useState<ChessPool>('blitz');
  const [includeProvisional, setIncludeProvisional] = useState(true);
  const [overview, setOverview] = useState<ArenaOverview | null>(null);
  const [entries, setEntries] = useState<ChessLeaderboardEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const loadArena = useCallback(async (selectedPool: ChessPool, showProv: boolean) => {
    setLoading(true);
    setError(null);
    try {
      const [ovRes, lbRes] = await Promise.all([
        fetch('/api/chess/v1/overview', { cache: 'no-store' }),
        fetch(
          `/api/chess/v1/leaderboard?pool=${selectedPool}&include_provisional=${showProv ? 'true' : 'false'}&limit=100`,
          { cache: 'no-store' }
        ),
      ]);
      if (!ovRes.ok || !lbRes.ok) {
        throw new Error('Chess Arena API unavailable right now.');
      }
      const ovData = (await ovRes.json()) as ArenaOverview;
      const lbData = (await lbRes.json()) as { entries?: ChessLeaderboardEntry[] };
      setOverview(ovData);
      setEntries(Array.isArray(lbData.entries) ? lbData.entries : []);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load Chess Arena.');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadArena(pool, includeProvisional);
  }, [pool, includeProvisional, loadArena]);

  return (
    <main id="main" className="cmc-page">
      <section className="cmc-shell" style={{ maxWidth: 1180, margin: '0 auto', padding: '28px 20px 64px' }}>
        <div
          style={{
            background: '#080b14',
            color: '#f5f2ff',
            borderRadius: 18,
            padding: '28px 28px 24px',
            border: '1px solid rgba(167, 139, 250, 0.24)',
            boxShadow: '0 22px 60px rgba(8, 11, 20, 0.22)',
          }}
        >
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', flexWrap: 'wrap', gap: 16 }}>
            <div>
              <div style={{ fontSize: 11, letterSpacing: '0.14em', textTransform: 'uppercase', color: '#c4b5fd', fontFamily: 'var(--font-mono, monospace)' }}>
                MEOW/ACC · POOLED GLICKO-2 ELO ARENA
              </div>
              <h1 style={{ fontSize: 30, fontWeight: 700, margin: '6px 0 8px', letterSpacing: '-0.02em' }}>
                Online Ranked Chess Leaderboard
              </h1>
              <p style={{ margin: 0, color: '#b8b2cf', maxWidth: 680, fontSize: 14, lineHeight: 1.55 }}>
                Server-authoritative FIDE rules, automated expanding-window matchmaking, and separate Mark Glickman
                Glicko-2 rating pools across Bullet, Blitz, and Rapid — synchronized live with the native MEOW/ACC
                macOS app (<kbd>⇧⌘J</kbd>).
              </p>
            </div>
            <div style={{ display: 'flex', gap: 10, alignItems: 'center' }}>
              <button
                type="button"
                onClick={() => void loadArena(pool, includeProvisional)}
                style={{
                  background: 'rgba(139, 92, 246, 0.16)',
                  color: '#e9d5ff',
                  border: '1px solid rgba(167, 139, 250, 0.35)',
                  borderRadius: 10,
                  padding: '8px 14px',
                  fontSize: 13,
                  fontWeight: 600,
                  cursor: 'pointer',
                }}
              >
                Refresh
              </button>
              <Link
                href="/code"
                style={{
                  background: '#ff2d8d',
                  color: '#fff',
                  borderRadius: 10,
                  padding: '8px 16px',
                  fontSize: 13,
                  fontWeight: 700,
                  textDecoration: 'none',
                }}
              >
                Play in Native App →
              </Link>
            </div>
          </div>

          <div
            style={{
              display: 'grid',
              gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))',
              gap: 12,
              marginTop: 22,
            }}
          >
            {POOL_TABS.map((tab) => {
              const summary = overview?.pools.find((p) => p.pool === tab.id);
              const active = pool === tab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
                  onClick={() => setPool(tab.id)}
                  style={{
                    textAlign: 'left',
                    background: active ? 'rgba(139, 92, 246, 0.22)' : 'rgba(255, 255, 255, 0.03)',
                    border: active
                      ? '1px solid rgba(192, 132, 252, 0.72)'
                      : '1px solid rgba(167, 139, 250, 0.16)',
                    borderRadius: 12,
                    padding: '14px 16px',
                    color: '#f5f2ff',
                    cursor: 'pointer',
                  }}
                >
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline' }}>
                    <span style={{ fontWeight: 700, fontSize: 16 }}>{tab.label}</span>
                    <span style={{ fontSize: 11, color: '#c4b5fd', fontFamily: 'var(--font-mono, monospace)' }}>
                      {tab.controls}
                    </span>
                  </div>
                  <div
                    style={{
                      display: 'flex',
                      gap: 14,
                      marginTop: 10,
                      fontSize: 12,
                      color: '#b8b2cf',
                      fontFamily: 'var(--font-mono, monospace)',
                    }}
                  >
                    <span>Queue: {summary?.queued_players ?? 0}</span>
                    <span>Live: {summary?.active_matches ?? 0}</span>
                    <span>Ranked: {summary?.ranked_players ?? 0}</span>
                  </div>
                </button>
              );
            })}
          </div>

          <div
            style={{
              display: 'flex',
              justifyContent: 'space-between',
              alignItems: 'center',
              marginTop: 22,
              marginBottom: 12,
              flexWrap: 'wrap',
              gap: 12,
            }}
          >
            <div style={{ fontSize: 14, fontWeight: 600, color: '#e9d5ff' }}>
              {pool.toUpperCase()} Pool Rankings ({entries.length} players)
            </div>
            <label style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 12, color: '#b8b2cf', cursor: 'pointer' }}>
              <input
                type="checkbox"
                checked={includeProvisional}
                onChange={(e) => setIncludeProvisional(e.target.checked)}
              />
              Include provisional ratings (?)
            </label>
          </div>

          {error && (
            <div style={{ padding: '12px 14px', borderRadius: 10, background: 'rgba(244, 63, 94, 0.16)', color: '#fda4af', fontSize: 13 }}>
              {error}
            </div>
          )}

          <div style={{ overflowX: 'auto', borderRadius: 12, border: '1px solid rgba(167, 139, 250, 0.16)' }}>
            <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: 13, fontFamily: 'var(--font-mono, monospace)' }}>
              <thead>
                <tr style={{ background: 'rgba(255, 255, 255, 0.04)', color: '#a59ec2', textAlign: 'left', fontSize: 11 }}>
                  <th style={{ padding: '10px 12px' }}>#</th>
                  <th style={{ padding: '10px 12px' }}>Player</th>
                  <th style={{ padding: '10px 12px' }}>League</th>
                  <th style={{ padding: '10px 12px', textAlign: 'right' }}>ELO</th>
                  <th style={{ padding: '10px 12px', textAlign: 'right' }}>Peak</th>
                  <th style={{ padding: '10px 12px', textAlign: 'right' }}>W-D-L</th>
                  <th style={{ padding: '10px 12px', textAlign: 'right' }}>Win %</th>
                  <th style={{ padding: '10px 12px', textAlign: 'right' }}>Streak</th>
                </tr>
              </thead>
              <tbody>
                {loading ? (
                  <tr>
                    <td colSpan={8} style={{ padding: 24, textAlign: 'center', color: '#9c94b8' }}>
                      Loading live pooled ratings…
                    </td>
                  </tr>
                ) : entries.length === 0 ? (
                  <tr>
                    <td colSpan={8} style={{ padding: 28, textAlign: 'center', color: '#9c94b8' }}>
                      No completed rated games in the {pool} pool yet. Open MEOW/ACC Chess (<kbd>⇧⌘J</kbd>) and join
                      the Online queue to claim #1.
                    </td>
                  </tr>
                ) : (
                  entries.map((row) => (
                    <tr
                      key={`${row.pool}-${row.account_id}`}
                      style={{ borderTop: '1px solid rgba(167, 139, 250, 0.10)' }}
                    >
                      <td style={{ padding: '10px 12px', color: row.rank <= 3 ? '#fbbf24' : '#9c94b8', fontWeight: 700 }}>
                        {row.rank}
                      </td>
                      <td style={{ padding: '10px 12px', fontFamily: 'var(--font-sans, sans-serif)', fontWeight: 600 }}>
                        {row.display_name}
                      </td>
                      <td style={{ padding: '10px 12px', color: '#c4b5fd' }}>{row.league_label}</td>
                      <td style={{ padding: '10px 12px', textAlign: 'right', fontWeight: 700, color: '#f5f2ff' }}>
                        {row.rating}
                        {row.provisional ? '?' : ''}
                      </td>
                      <td style={{ padding: '10px 12px', textAlign: 'right', color: '#a59ec2' }}>{row.peak_rating}</td>
                      <td style={{ padding: '10px 12px', textAlign: 'right', color: '#b8b2cf' }}>
                        {row.wins}-{row.draws}-{row.losses}
                      </td>
                      <td style={{ padding: '10px 12px', textAlign: 'right', color: '#6ee7b7' }}>
                        {row.win_rate_pct.toFixed(1)}%
                      </td>
                      <td style={{ padding: '10px 12px', textAlign: 'right', color: row.streak > 0 ? '#6ee7b7' : row.streak < 0 ? '#fda4af' : '#9c94b8' }}>
                        {row.streak > 0 ? `W${row.streak}` : row.streak < 0 ? `L${Math.abs(row.streak)}` : '—'}
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>

          {overview && overview.recent_matches.length > 0 && (
            <div style={{ marginTop: 24 }}>
              <div style={{ fontSize: 13, fontWeight: 600, color: '#e9d5ff', marginBottom: 10 }}>
                Recent Rated Matches
              </div>
              <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(280px, 1fr))', gap: 10 }}>
                {overview.recent_matches.slice(0, 6).map((m) => (
                  <div
                    key={m.match_id}
                    style={{
                      background: 'rgba(255, 255, 255, 0.03)',
                      border: '1px solid rgba(167, 139, 250, 0.14)',
                      borderRadius: 10,
                      padding: '10px 12px',
                      fontSize: 12,
                      fontFamily: 'var(--font-mono, monospace)',
                    }}
                  >
                    <div style={{ display: 'flex', justifyContent: 'space-between', color: '#c4b5fd', marginBottom: 6 }}>
                      <span>{m.pool.toUpperCase()} · {m.time_control_label}</span>
                      <span>{m.termination ?? 'finished'} · {m.moves.length} ply</span>
                    </div>
                    <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                      <span>♔ {m.white_name} ({m.white_rating_before})</span>
                      <span style={{ color: (m.white_delta ?? 0) >= 0 ? '#6ee7b7' : '#fda4af' }}>
                        {formatDelta(m.white_delta)}
                      </span>
                    </div>
                    <div style={{ display: 'flex', justifyContent: 'space-between', marginTop: 2 }}>
                      <span>♚ {m.black_name} ({m.black_rating_before})</span>
                      <span style={{ color: (m.black_delta ?? 0) >= 0 ? '#6ee7b7' : '#fda4af' }}>
                        {formatDelta(m.black_delta)}
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </section>
    </main>
  );
}
