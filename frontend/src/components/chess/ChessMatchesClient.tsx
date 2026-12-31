// [LAYER: UI]
'use client';

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import Link from 'next/link';
import {
  formatOutcomeToken,
  formatSignedDelta,
  formatTerminationLabel,
  type ChessArenaOverviewPayload,
  type ChessPoolId,
} from '../../chess/schemas/arena';
import { buildReplayFrames, SHOWCASE_OPERA_MOVES } from '../../chess/schemas/replayBoard';
import { fetchArenaOverview, fetchMatchPgn } from '../../chess/api/arenaClient';
import { ChessWorldShell } from './ChessWorldShell';

export function ChessMatchesClient() {
  const [overview, setOverview] = useState<ChessArenaOverviewPayload | null>(null);
  const [poolFilter, setPoolFilter] = useState<'all' | ChessPoolId>('all');
  const [ratedFilter, setRatedFilter] = useState<'all' | 'rated' | 'casual'>('all');
  const [selectedMatchId, setSelectedMatchId] = useState<string | null>(null);
  const [ply, setPly] = useState<number>(10);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const abortRef = useRef<AbortController | null>(null);

  const loadMatches = useCallback(async () => {
    abortRef.current?.abort();
    const ctrl = new AbortController();
    abortRef.current = ctrl;
    setError(null);
    try {
      const ov = await fetchArenaOverview(ctrl.signal);
      if (ctrl.signal.aborted) return;
      setOverview(ov);
      setSelectedMatchId((curr) => curr ?? ov.recent_matches[0]?.match_id ?? null);
    } catch (err) {
      if (ctrl.signal.aborted) return;
      setError(err instanceof Error ? err.message : 'Unable to load match archive.');
    } finally {
      if (!ctrl.signal.aborted) setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadMatches();
    return () => abortRef.current?.abort();
  }, [loadMatches]);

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

  const handleDownloadPgn = useCallback(async (matchId: string) => {
    try {
      const pgn = await fetchMatchPgn(matchId);
      const blob = new Blob([pgn], { type: 'application/x-chess-pgn;charset=utf-8' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `${matchId}.pgn`;
      a.click();
      URL.revokeObjectURL(url);
    } catch {
      // Ignore transient failures
    }
  }, []);

  const allMatches = overview?.recent_matches ?? [];
  const filteredMatches = allMatches.filter((m) => {
    if (poolFilter !== 'all' && m.pool !== poolFilter) return false;
    if (ratedFilter === 'rated' && m.rated === false) return false;
    if (ratedFilter === 'casual' && m.rated !== false) return false;
    return true;
  });

  const selectedMatch =
    filteredMatches.find((m) => m.match_id === selectedMatchId) ?? filteredMatches[0] ?? null;

  const isShowcaseMode = !selectedMatch;
  const activeMoves = useMemo(
    () => (selectedMatch ? selectedMatch.moves : SHOWCASE_OPERA_MOVES),
    [selectedMatch]
  );
  const frames = useMemo(() => buildReplayFrames(activeMoves), [activeMoves]);
  const maxPly = Math.max(0, frames.length - 1);

  // Reset ply to final move whenever a different live match is selected
  useEffect(() => {
    setPly(selectedMatch ? Math.max(0, selectedMatch.moves.length) : Math.min(10, SHOWCASE_OPERA_MOVES.length));
  }, [selectedMatch]);

  // Keyboard scrubbing (Left/Right/Home/End) when not typing inside a form field
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
      if (e.key === 'ArrowLeft') {
        e.preventDefault();
        setPly((p) => Math.max(0, p - 1));
      } else if (e.key === 'ArrowRight') {
        e.preventDefault();
        setPly((p) => Math.min(maxPly, p + 1));
      } else if (e.key === 'Home') {
        setPly(0);
      } else if (e.key === 'End') {
        setPly(maxPly);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [maxPly]);

  const currentPly = Math.min(ply, maxPly);
  const activeFrame = frames[currentPly] ?? frames[0];
  const showcaseNote =
    isShowcaseMode && currentPly > 0
      ? SHOWCASE_OPERA_MOVES[currentPly - 1]?.note
      : isShowcaseMode
        ? 'Starting position — step forward or use ← / → arrow keys to replay.'
        : null;

  return (
    <ChessWorldShell active="matches">
      <section className="cw-hero cw-hero--library">
        <div className="cw-shell cw-banner-head">
          <div className="cw-heading-row" style={{ marginBottom: 0 }}>
            <div>
              <h1 className="cw-h1" style={{ fontSize: 'clamp(1.95rem, 3.4vw, 2.85rem)' }}>
                Match Archive &amp; PGN Ledger
              </h1>
              <p className="cw-lead" style={{ marginTop: 10 }}>
                Step through every move on our Nocturne Staunton board with keyboard navigation,
                verified ELO deltas, and 1-click official FIDE PGN export.
              </p>
            </div>
            <button type="button" onClick={() => void loadMatches()} className="cw-btn-mini">
              Refresh Archive
            </button>
          </div>
        </div>
      </section>

      <section className="cw-section" style={{ paddingTop: 28 }}>
        <div className="cw-shell">
          <div className="cw-controls-bar">
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
              {(['all', 'bullet', 'blitz', 'rapid'] as const).map((p) => (
                <button
                  key={p}
                  type="button"
                  onClick={() => setPoolFilter(p)}
                  className={`cw-btn-mini${poolFilter === p ? ' cw-btn-mini--live' : ''}`}
                >
                  {p === 'all' ? 'All Pools' : p[0].toUpperCase() + p.slice(1)}
                </button>
              ))}
            </div>
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
              {(['all', 'rated', 'casual'] as const).map((r) => (
                <button
                  key={r}
                  type="button"
                  onClick={() => setRatedFilter(r)}
                  className={`cw-btn-mini${ratedFilter === r ? ' cw-btn-mini--live' : ''}`}
                >
                  {r === 'all' ? 'All Modes' : r === 'rated' ? 'Rated Only' : 'Casual Only'}
                </button>
              ))}
            </div>
          </div>

          {error && (
            <div
              className="cw-astral-panel"
              style={{
                padding: '12px 16px',
                marginBottom: 16,
                borderColor: 'rgba(251, 113, 133, 0.42)',
                color: '#fda4af',
                display: 'flex',
                justifyContent: 'space-between',
                alignItems: 'center',
              }}
            >
              <span>{error}</span>
              <button type="button" onClick={() => void loadMatches()} className="cw-btn-mini">
                Retry
              </button>
            </div>
          )}

          <div className="cw-dossier-grid" style={{ alignItems: 'start' }}>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              {loading ? (
                <div className="cw-astral-panel" style={{ padding: 24, color: '#8e86ab' }}>
                  Loading completed match records…
                </div>
              ) : filteredMatches.length === 0 ? (
                <div className="cw-astral-panel" style={{ padding: 24, color: '#c5bedb', fontSize: 13.5, lineHeight: 1.6 }}>
                  <div style={{ fontWeight: 700, color: '#f6f2ff', marginBottom: 6 }}>
                    No live finished games in this filter yet
                  </div>
                  Start a rated game or direct friend challenge inside the native MEOW/ACC app
                  (<kbd className="cw-kbd">⇧⌘J</kbd>). Meanwhile, explore the interactive Opera
                  Game showcase loaded in the FIDE Replayer on the right, or browse the{' '}
                  <Link href="/chess/leaderboard" style={{ color: '#e8c987' }}>
                    Hall of Ranks
                  </Link>
                  .
                </div>
              ) : (
                filteredMatches.map((m) => {
                  const isSelected = selectedMatch?.match_id === m.match_id;
                  return (
                    <div
                      key={m.match_id}
                      onClick={() => setSelectedMatchId(m.match_id)}
                      role="button"
                      tabIndex={0}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter' || e.key === ' ') {
                          e.preventDefault();
                          setSelectedMatchId(m.match_id);
                        }
                      }}
                      className={`cw-astral-panel${isSelected ? ' cw-astral-panel--gold' : ''}`}
                      style={{ padding: '14px 16px', cursor: 'pointer' }}
                    >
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
                          {m.rated === false ? ' · CASUAL' : ' · RATED'}
                        </span>
                        <span style={{ color: '#c5bedb' }}>
                          {formatOutcomeToken(m.outcome)} · {formatTerminationLabel(m.termination)} · {m.moves.length} ply
                        </span>
                      </div>
                      <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 13.5 }}>
                        <span style={{ color: '#f6f2ff', fontWeight: 700 }}>
                          White: {m.white_name} <span className="cw-mono" style={{ color: '#8e86ab' }}>({m.white_rating_before})</span>
                        </span>
                        <span className="cw-mono" style={{ color: (m.white_delta ?? 0) >= 0 ? '#34d399' : '#fb7185' }}>
                          {formatSignedDelta(m.white_delta)}
                        </span>
                      </div>
                      <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 13.5, marginTop: 4 }}>
                        <span style={{ color: '#c5bedb', fontWeight: 600 }}>
                          Black: {m.black_name} <span className="cw-mono" style={{ color: '#8e86ab' }}>({m.black_rating_before})</span>
                        </span>
                        <span className="cw-mono" style={{ color: (m.black_delta ?? 0) >= 0 ? '#34d399' : '#fb7185' }}>
                          {formatSignedDelta(m.black_delta)}
                        </span>
                      </div>
                    </div>
                  );
                })
              )}
            </div>

            <div className="cw-astral-panel cw-astral-panel--gold" style={{ padding: 20 }}>
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 14, gap: 10, flexWrap: 'wrap' }}>
                <div>
                  <h2 className="cw-h3">
                    {selectedMatch
                      ? `${selectedMatch.white_name} vs ${selectedMatch.black_name}`
                      : 'Interactive Nocturne Showcase (Opera Game)'}
                  </h2>
                  <div className="cw-mono" style={{ fontSize: 11.5, color: '#e8c987', marginTop: 4 }}>
                    {selectedMatch
                      ? `${selectedMatch.match_id} · ${formatOutcomeToken(selectedMatch.outcome)} · ${formatTerminationLabel(selectedMatch.termination)}`
                      : 'Classical Morphy 1858 Study · Click any move or press ← / →'}
                  </div>
                </div>
                {selectedMatch && (
                  <div style={{ display: 'flex', gap: 6 }}>
                    <button
                      type="button"
                      onClick={() => void handleCopyPgn(selectedMatch.match_id)}
                      className="cw-btn-mini"
                    >
                      {copiedId === selectedMatch.match_id ? 'Copied PGN' : 'Copy PGN'}
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleDownloadPgn(selectedMatch.match_id)}
                      className="cw-btn-mini"
                    >
                      Download .pgn
                    </button>
                  </div>
                )}
              </div>

              <div style={{ display: 'flex', justifyContent: 'center', marginBottom: 14 }}>
                <div className="cw-mini-board" aria-label="Interactive Nocturne Staunton board replayer">
                  {activeFrame.squares.map((piece, idx) => {
                    const row = Math.floor(idx / 8);
                    const col = idx % 8;
                    const isLight = (row + col) % 2 === 0;
                    const isLast = idx === activeFrame.lastFrom || idx === activeFrame.lastTo;
                    return (
                      <div
                        key={idx}
                        className={`cw-sq ${isLight ? 'cw-sq--light' : 'cw-sq--dark'}${isLast ? ' cw-sq--last' : ''}`}
                      >
                        {piece && (
                          <img src={`/chess/pieces/${piece}.webp`} alt={piece} width={40} height={40} />
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>

              <div className="cw-replay-bar">
                <span className="cw-mono" style={{ fontSize: 12, color: '#e8c987' }}>
                  Ply {currentPly} / {maxPly}
                  {activeFrame.san ? ` · ${activeFrame.san}` : ' · Start'}
                </span>
                <div style={{ display: 'flex', gap: 6 }}>
                  <button
                    type="button"
                    className="cw-btn-mini"
                    disabled={currentPly <= 0}
                    onClick={() => setPly(0)}
                    aria-label="Jump to start position"
                  >
                    |◀
                  </button>
                  <button
                    type="button"
                    className="cw-btn-mini"
                    disabled={currentPly <= 0}
                    onClick={() => setPly((p) => Math.max(0, p - 1))}
                    aria-label="Previous move"
                  >
                    ◀
                  </button>
                  <button
                    type="button"
                    className="cw-btn-mini"
                    disabled={currentPly >= maxPly}
                    onClick={() => setPly((p) => Math.min(maxPly, p + 1))}
                    aria-label="Next move"
                  >
                    ▶
                  </button>
                  <button
                    type="button"
                    className="cw-btn-mini"
                    disabled={currentPly >= maxPly}
                    onClick={() => setPly(maxPly)}
                    aria-label="Jump to final move"
                  >
                    ▶|
                  </button>
                </div>
              </div>

              {showcaseNote && (
                <p style={{ margin: '0 0 12px', fontSize: 12.5, color: '#c5bedb', lineHeight: 1.5 }}>
                  {showcaseNote}
                </p>
              )}

              {activeMoves.length === 0 ? (
                <div className="cw-san-grid cw-mono" style={{ color: '#8e86ab', fontSize: 12 }}>
                  No moves recorded (aborted prior to move 1).
                </div>
              ) : (
                <div className="cw-san-grid" role="list" aria-label="Move list">
                  {activeMoves.map((mv, idx) => {
                    const movePly = idx + 1;
                    const isWhite = idx % 2 === 0;
                    const moveNo = Math.floor(idx / 2) + 1;
                    const isActive = currentPly === movePly;
                    return (
                      <button
                        key={`${movePly}-${mv.san}`}
                        type="button"
                        onClick={() => setPly(movePly)}
                        className={`cw-san-chip cw-mono${isActive ? ' cw-san-chip--active' : ''}`}
                      >
                        {isWhite && <span style={{ color: '#8e86ab' }}>{moveNo}.</span>}
                        <span>{mv.san}</span>
                      </button>
                    );
                  })}
                </div>
              )}
            </div>
          </div>
        </div>
      </section>
    </ChessWorldShell>
  );
}
