// [LAYER: UI]
'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import Link from 'next/link';
import {
  CHESS_POOLS,
  formatOutcomeToken,
  formatSignedDelta,
  formatTerminationLabel,
  getLeagueColor,
  type ChessArenaOverviewPayload,
  type ChessLeaderboardEntry,
} from '@/chess/schemas/arena';
import { CHESS_CHARACTER_ROSTER, type ChessCharacterId } from '@/chess/schemas/characters';
import { fetchArenaOverview, fetchMatchPgn, fetchPoolLeaderboard } from '@/chess/api/arenaClient';
import { AstralStarIcon, CrownEmblem, PoolTempoIcon, RarityStars } from './ChessEmblems';
import { ChessGameFlowStage } from './ChessGameFlowStage';
import { ChessWorldShell } from './ChessWorldShell';

export function ChessSanctuaryClient() {
  const [featuredId, setFeaturedId] = useState<ChessCharacterId>('kuroha');
  const [overview, setOverview] = useState<ChessArenaOverviewPayload | null>(null);
  const [topBlitz, setTopBlitz] = useState<ChessLeaderboardEntry[]>([]);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const abortRef = useRef<AbortController | null>(null);

  const featured =
    CHESS_CHARACTER_ROSTER.find((c) => c.id === featuredId) ?? CHESS_CHARACTER_ROSTER[0];

  const loadSnapshot = useCallback(async () => {
    abortRef.current?.abort();
    const ctrl = new AbortController();
    abortRef.current = ctrl;
    setError(null);
    try {
      const [ov, lb] = await Promise.all([
        fetchArenaOverview(ctrl.signal),
        fetchPoolLeaderboard('blitz', true, 5, ctrl.signal),
      ]);
      if (ctrl.signal.aborted) return;
      setOverview(ov);
      setTopBlitz(lb.entries);
    } catch (err) {
      if (ctrl.signal.aborted) return;
      setError(err instanceof Error ? err.message : 'Unable to reach Chess Arena.');
    }
  }, []);

  useEffect(() => {
    void loadSnapshot();
    const timer = window.setInterval(() => void loadSnapshot(), 20_000);
    return () => {
      window.clearInterval(timer);
      abortRef.current?.abort();
    };
  }, [loadSnapshot]);

  const handleCopyPgn = useCallback(async (matchId: string) => {
    try {
      const pgn = await fetchMatchPgn(matchId);
      if (typeof navigator !== 'undefined' && navigator.clipboard) {
        await navigator.clipboard.writeText(pgn);
        setCopiedId(matchId);
        window.setTimeout(() => setCopiedId((cur) => (cur === matchId ? null : cur)), 2000);
      }
    } catch {
      // Ignore transient clipboard failures
    }
  }, []);

  return (
    <ChessWorldShell active="sanctuary">
      <section
        className="cw-hero"
        style={
          {
            '--cw-char-accent': featured.accentColor,
            '--cw-char-glow': featured.glowRgba,
          } as React.CSSProperties
        }
      >
        <div className="cw-shell cw-hero__grid">
          <div>
            <h1 className="cw-h1">The Nocturne Parlor</h1>
            <p className="cw-lead">
              Server-authoritative FIDE chess, Mark Glickman Glicko-2 rating pools, and six
              Nekomimi Atelier strategists — unified between this web sanctum and the native
              MEOW/ACC macOS client.
            </p>
            <div className="cw-actions">
              <Link href="/chess/leaderboard" className="cw-btn-primary">
                <CrownEmblem size={15} color="#141022" />
                <span>Enter Hall of Ranks</span>
              </Link>
              <Link href="/chess/characters" className="cw-btn-secondary">
                <AstralStarIcon size={12} color="#e8c987" />
                <span>Meet the Order of Six</span>
              </Link>
              <Link href="/chess/codex" className="cw-btn-secondary">
                <span>Read Astral Codex</span>
              </Link>
            </div>
          </div>

          <div className="cw-stage" aria-live="polite">
            <div className="cw-stage__frame">
              <div className="cw-stage__portrait-wrap">
                <img
                  src={featured.portraitPath}
                  alt={`${featured.name} — ${featured.styleTitle} holding ${featured.pieceAffinity}`}
                  className="cw-stage__portrait"
                  width={512}
                  height={512}
                />
                <div className="cw-stage__piece-badge" title={`Signature piece: ${featured.pieceAffinity}`}>
                  <img src={featured.pieceSpritePath} alt={featured.pieceAffinity} width={28} height={28} />
                </div>
              </div>

              <div className="cw-stage__meta">
                <div className="cw-stage__name-row">
                  <h2 className="cw-stage__name">{featured.name}</h2>
                  <RarityStars count={featured.rarity} color={featured.accentColor} />
                </div>
                <div className="cw-stage__jp">{featured.jpTitle}</div>
                <div style={{ fontSize: 13, fontWeight: 700, color: featured.accentColor }}>
                  {featured.styleTitle} · {featured.pieceAffinity} Affinity
                </div>
                <p className="cw-stage__quote">&ldquo;{featured.openingQuip}&rdquo;</p>
                <div className="cw-stage__spec-line cw-mono">
                  <span>Tier {featured.engineSpec.tierNumber}</span>
                  <span>·</span>
                  <span>Depth {featured.engineSpec.searchDepth}</span>
                  <span>·</span>
                  <span>{featured.engineSpec.maxNodes / 1000}k nodes</span>
                </div>
                <div style={{ marginTop: 6 }}>
                  <Link href={`/chess/characters/${featured.id}`} className="cw-btn-mini">
                    <span>Inspect Dossier →</span>
                  </Link>
                </div>
              </div>
            </div>

            <div className="cw-stage__selector" role="tablist" aria-label="Select featured Nekomimi strategist">
              {CHESS_CHARACTER_ROSTER.map((char) => {
                const isSelected = char.id === featured.id;
                return (
                  <button
                    key={char.id}
                    type="button"
                    role="tab"
                    aria-selected={isSelected}
                    onClick={() => setFeaturedId(char.id)}
                    className={`cw-thumb-btn${isSelected ? ' cw-thumb-btn--active' : ''}`}
                  >
                    <img src={char.portraitPath} alt={char.name} width={44} height={44} />
                    <span>{char.name}</span>
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </section>

      <ChessGameFlowStage overview={overview} />

      <section className="cw-section">
        <div className="cw-shell">
          <div className="cw-heading-row">
            <div>
              <h2 className="cw-h2">Live Rating Conduits</h2>
              <p className="cw-lead" style={{ marginTop: 6 }}>
                Three independent Glicko-2 ladders synchronized directly with Cloudflare D1 and the
                native matchmaking queue.
              </p>
            </div>
            <Link href="/chess/leaderboard" className="cw-btn-mini">
              Full Hall of Ranks →
            </Link>
          </div>

          {error && (
            <div
              className="cw-astral-panel"
              style={{
                padding: '12px 16px',
                marginBottom: 16,
                borderColor: 'rgba(251, 113, 133, 0.4)',
                color: '#fda4af',
                display: 'flex',
                justifyContent: 'space-between',
                alignItems: 'center',
                gap: 12,
              }}
            >
              <span>{error}</span>
              <button type="button" onClick={() => void loadSnapshot()} className="cw-btn-mini">
                Retry
              </button>
            </div>
          )}

          <div className="cw-pool-grid">
            {CHESS_POOLS.map((poolSpec) => {
              const live = overview?.pools.find((p) => p.pool === poolSpec.id);
              return (
                <Link
                  key={poolSpec.id}
                  href={`/chess/leaderboard?pool=${poolSpec.id}`}
                  className="cw-pool-card"
                >
                  <div>
                    <div className="cw-pool-card__top">
                      <span
                        style={{
                          display: 'inline-flex',
                          alignItems: 'center',
                          gap: 8,
                          fontFamily: 'var(--font-display, Archivo, sans-serif)',
                          fontSize: 19,
                          fontWeight: 800,
                          color: poolSpec.accent,
                        }}
                      >
                        <PoolTempoIcon pool={poolSpec.id} size={17} />
                        {poolSpec.label}
                      </span>
                      <span className="cw-mono" style={{ fontSize: 12, color: '#e8c987' }}>
                        {poolSpec.controlsLabel}
                      </span>
                    </div>
                    <p style={{ margin: '10px 0 0', fontSize: 13.5, lineHeight: 1.55, color: '#c5bedb' }}>
                      {poolSpec.summary}
                    </p>
                  </div>

                  <div className="cw-pool-card__stats">
                    <div className="cw-stat-cell">
                      <span className="cw-stat-cell__val">{live?.queued_players ?? 0}</span>
                      <span className="cw-stat-cell__lbl">In Queue</span>
                    </div>
                    <div className="cw-stat-cell">
                      <span className="cw-stat-cell__val">{live?.active_matches ?? 0}</span>
                      <span className="cw-stat-cell__lbl">Live Games</span>
                    </div>
                    <div className="cw-stat-cell">
                      <span className="cw-stat-cell__val">{live?.ranked_players ?? 0}</span>
                      <span className="cw-stat-cell__lbl">Ranked</span>
                    </div>
                  </div>
                </Link>
              );
            })}
          </div>
        </div>
      </section>

      <section className="cw-section">
        <div className="cw-shell">
          <div className="cw-heading-row">
            <div>
              <h2 className="cw-h2">Order of Six — Atelier Strategists</h2>
              <p className="cw-lead" style={{ marginTop: 6 }}>
                Each Nekomimi companion embodies one of the six chess pieces and a calibrated offline
                search profile inside MEOW/ACC Chess.
              </p>
            </div>
            <Link href="/chess/characters" className="cw-btn-mini">
              Open Character Archive →
            </Link>
          </div>

          <div className="cw-splash-showcase" style={{ marginBottom: 22 }}>
            <div style={{ padding: '24px 26px' }}>
              <h3 className="cw-h2" style={{ fontSize: '1.5rem' }}>
                Queen, Knight, Bishop, Rook, Pawn &amp; King
              </h3>
              <div className="cw-mono" style={{ fontSize: 12, color: '#e8c987', marginTop: 6 }}>
                Six Pieces · Six Nekomimi Companions · Zero Paywalls
              </div>
              <p className="cw-lead" style={{ marginTop: 10, fontSize: 14 }}>
                Every strategist in the Nocturne Parlor holds her signature Staunton piece and runs a
                deterministic Negamax + Quiescence search tier inside MEOW/ACC — unlocked from day one
                with zero paywalls.
              </p>
              <div style={{ marginTop: 18 }}>
                <Link href="/chess/characters" className="cw-btn-primary" style={{ padding: '9px 16px', fontSize: 13 }}>
                  Explore Full Order of Six →
                </Link>
              </div>
            </div>
            <img
              src="/chess/scenes/order-of-six-splash.webp"
              alt="Kuroha holding the luminous violet crystal Queen surrounded by the five orbiting chess emblems of the Order of Six"
              className="cw-splash-showcase__art"
              width={960}
              height={540}
            />
          </div>

          <div className="cw-roster-grid">
            {CHESS_CHARACTER_ROSTER.map((char) => (
              <Link key={char.id} href={`/chess/characters/${char.id}`} className="cw-char-tile">
                <img
                  src={char.portraitPath}
                  alt={`${char.name} portrait`}
                  className="cw-char-tile__img"
                  width={96}
                  height={96}
                />
                <div style={{ minWidth: 0 }}>
                  <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 6 }}>
                    <span className="cw-h3">{char.name}</span>
                    <RarityStars count={char.rarity} color={char.accentColor} />
                  </div>
                  <div style={{ fontSize: 12.5, fontWeight: 700, color: char.accentColor, marginTop: 2 }}>
                    {char.pieceAffinity} · {char.styleTitle}
                  </div>
                  <div className="cw-mono" style={{ fontSize: 11.5, color: '#8e86ab', marginTop: 6 }}>
                    Tier {char.engineSpec.tierNumber} · Depth {char.engineSpec.searchDepth} · {char.engineSpec.maxNodes / 1000}k nodes
                  </div>
                </div>
              </Link>
            ))}
          </div>
        </div>
      </section>

      <section className="cw-section">
        <div className="cw-shell cw-dossier-grid">
          <div>
            <div className="cw-heading-row" style={{ marginBottom: 14 }}>
              <h2 className="cw-h2" style={{ fontSize: '1.35rem' }}>Blitz Vanguard</h2>
              <Link href="/chess/leaderboard?pool=blitz" className="cw-btn-mini">
                View All →
              </Link>
            </div>
            <div className="cw-table-wrap">
              <table className="cw-table">
                <thead>
                  <tr>
                    <th>#</th>
                    <th>Player</th>
                    <th>League</th>
                    <th className="is-num">ELO</th>
                    <th className="is-num">W-D-L</th>
                  </tr>
                </thead>
                <tbody>
                  {topBlitz.length === 0 ? (
                    <tr>
                      <td colSpan={5} style={{ textAlign: 'center', padding: 24, color: '#8e86ab' }}>
                        No ranked Blitz games finished yet. Queue in MEOW/ACC (<kbd className="cw-kbd">⇧⌘J</kbd>) to claim #1.
                      </td>
                    </tr>
                  ) : (
                    topBlitz.map((row) => (
                      <tr key={row.account_id}>
                        <td className="cw-mono" style={{ color: row.rank <= 3 ? '#e8c987' : '#8e86ab', fontWeight: 700 }}>
                          {row.rank}
                        </td>
                        <td style={{ fontWeight: 700, color: '#f6f2ff' }}>{row.display_name}</td>
                        <td style={{ color: getLeagueColor(row.league) }}>{row.league_label}</td>
                        <td className="is-num" style={{ color: '#f6f2ff', fontWeight: 700 }}>
                          {row.rating}{row.provisional ? '?' : ''}
                        </td>
                        <td className="is-num">{row.wins}-{row.draws}-{row.losses}</td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </div>

          <div>
            <div className="cw-heading-row" style={{ marginBottom: 14 }}>
              <h2 className="cw-h2" style={{ fontSize: '1.35rem' }}>Recent Parlor Records</h2>
              <Link href="/chess/matches" className="cw-btn-mini">
                Match Archive →
              </Link>
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              {!overview || overview.recent_matches.length === 0 ? (
                <div className="cw-astral-panel" style={{ padding: 24, color: '#8e86ab', fontSize: 13.5 }}>
                  Completed rated and casual matches appear here immediately with downloadable FIDE
                  PGN records.
                </div>
              ) : (
                overview.recent_matches.slice(0, 4).map((m) => (
                  <div key={m.match_id} className="cw-astral-panel" style={{ padding: '12px 14px' }}>
                    <div
                      className="cw-mono"
                      style={{
                        display: 'flex',
                        justifyContent: 'space-between',
                        alignItems: 'center',
                        fontSize: 11.5,
                        color: '#e8c987',
                        marginBottom: 8,
                      }}
                    >
                      <span>
                        {m.pool.toUpperCase()} · {m.time_control_label}
                        {m.rated === false ? ' · CASUAL' : ''}
                      </span>
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                        <span style={{ color: '#c5bedb' }}>
                          {formatOutcomeToken(m.outcome)} · {formatTerminationLabel(m.termination)}
                        </span>
                        <button
                          type="button"
                          onClick={() => void handleCopyPgn(m.match_id)}
                          className="cw-btn-mini"
                          style={{ padding: '3px 9px', fontSize: 11 }}
                        >
                          {copiedId === m.match_id ? 'Copied' : 'PGN'}
                        </button>
                      </span>
                    </div>
                    <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 13 }}>
                      <span style={{ color: '#f6f2ff', fontWeight: 600 }}>
                        White: {m.white_name} <span className="cw-mono" style={{ color: '#8e86ab' }}>({m.white_rating_before})</span>
                      </span>
                      <span className="cw-mono" style={{ color: (m.white_delta ?? 0) >= 0 ? '#34d399' : '#fb7185' }}>
                        {formatSignedDelta(m.white_delta)}
                      </span>
                    </div>
                    <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 13, marginTop: 4 }}>
                      <span style={{ color: '#c5bedb', fontWeight: 600 }}>
                        Black: {m.black_name} <span className="cw-mono" style={{ color: '#8e86ab' }}>({m.black_rating_before})</span>
                      </span>
                      <span className="cw-mono" style={{ color: (m.black_delta ?? 0) >= 0 ? '#34d399' : '#fb7185' }}>
                        {formatSignedDelta(m.black_delta)}
                      </span>
                    </div>
                  </div>
                ))
              )}
            </div>
          </div>
        </div>
      </section>
    </ChessWorldShell>
  );
}
