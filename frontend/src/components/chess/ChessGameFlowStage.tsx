// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import { CHESS_POOLS, type ChessArenaOverviewPayload } from '@/chess/schemas/arena';
import { CHESS_CHARACTER_ROSTER } from '@/chess/schemas/characters';
import { MATCHMAKING_WINDOW_STEPS } from '@/chess/schemas/rules';
import { buildReplayFrames, SHOWCASE_OPERA_MOVES } from '@/chess/schemas/replayBoard';
import { AstralStarIcon, CrownEmblem, PoolTempoIcon, ShieldCheckIcon } from './ChessEmblems';

type FlowStepIndex = 0 | 1 | 2 | 3;

const FLOW_STAGES: ReadonlyArray<{
  index: FlowStepIndex;
  roman: string;
  label: string;
  title: string;
  summary: string;
}> = [
  {
    index: 0,
    roman: 'I',
    label: 'Conduit',
    title: 'Choose Your Tempo Conduit',
    summary:
      'Pick any of the 7 official time controls across Bullet, Blitz, or Rapid — each tracked by an isolated Glicko-2 ladder.',
  },
  {
    index: 1,
    roman: 'II',
    label: 'Pairing',
    title: 'Expanding-Window Radar or Friend Seal',
    summary:
      'Automated matchmaking sweeps outward from ±100 to ±900 ELO with color-balance parity, or forge a 6-character Rated/Casual friend invite.',
  },
  {
    index: 2,
    roman: 'III',
    label: 'Duel',
    title: 'Server-Authoritative FIDE Board',
    summary:
      'Play on custom Nocturne Staunton pieces with premoves, tactical right-click arrows, 120ms lag grace, and tenth-of-a-second endgame clocks.',
  },
  {
    index: 3,
    roman: 'IV',
    label: 'Ascension',
    title: 'Idempotent Glicko-2 Settlement & PGN',
    summary:
      'Every finished game settles atomically into Cloudflare D1, updates your League Crest, unlocks post-game review, and archives signed FIDE PGN.',
  },
];

export function ChessGameFlowStage({
  overview,
}: {
  overview: ChessArenaOverviewPayload | null;
}) {
  const [step, setStep] = useState<FlowStepIndex>(0);
  const [selectedControlId, setSelectedControlId] = useState<string>('blitz_3_2');
  const [demoPly, setDemoPly] = useState<number>(10);

  const demoFrames = useMemo(() => buildReplayFrames(SHOWCASE_OPERA_MOVES), []);
  const activeFrame = demoFrames[Math.min(demoPly, demoFrames.length - 1)] ?? demoFrames[0];
  const activeNote =
    demoPly > 0 ? SHOWCASE_OPERA_MOVES[demoPly - 1]?.note : 'Starting position — step forward to inspect tactical flow.';

  const kuroha = CHESS_CHARACTER_ROSTER[0];
  const currentStage = FLOW_STAGES[step];

  return (
    <section className="cw-section cw-flow-section">
      <div className="cw-shell">
        <div className="cw-heading-row">
          <div>
            <h2 className="cw-h2">Competitive Game Flow</h2>
            <p className="cw-lead" style={{ marginTop: 6 }}>
              Follow the four-stage ritual from queue entry to sovereign Glicko-2 ascension —
              synchronized live between the macOS Nocturne client and Cloudflare Edge.
            </p>
          </div>
          <Link href="/code" className="cw-btn-mini">
            Launch Native Chess (<kbd className="cw-kbd">⇧⌘J</kbd>)
          </Link>
        </div>

        <div className="cw-flow-tabs" role="tablist" aria-label="Competitive chess game flow stages">
          {FLOW_STAGES.map((s) => {
            const active = s.index === step;
            return (
              <button
                key={s.roman}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => setStep(s.index)}
                className={`cw-flow-tab${active ? ' cw-flow-tab--active' : ''}`}
              >
                <span className="cw-flow-tab__roman cw-mono">{s.roman}</span>
                <span className="cw-flow-tab__label">{s.label}</span>
              </button>
            );
          })}
        </div>

        <div className="cw-flow-panel cw-astral-panel cw-astral-panel--gold">
          <div className="cw-flow-panel__copy">
            <h3 className="cw-h2" style={{ fontSize: '1.5rem' }}>
              {currentStage.roman}. {currentStage.title}
            </h3>
            <div style={{ display: 'inline-flex', alignItems: 'center', gap: 7, color: '#e8c987', fontSize: 12.5, fontWeight: 700, marginTop: 8 }}>
              <AstralStarIcon size={11} color="#e8c987" />
              <span>Phase {currentStage.roman} · {currentStage.label}</span>
            </div>
            <p className="cw-lead" style={{ marginTop: 10, fontSize: 14.5 }}>
              {currentStage.summary}
            </p>

            <div style={{ marginTop: 22, display: 'flex', gap: 10, flexWrap: 'wrap' }}>
              {step > 0 && (
                <button
                  type="button"
                  onClick={() => setStep((step - 1) as FlowStepIndex)}
                  className="cw-btn-secondary"
                  style={{ padding: '9px 14px', fontSize: 13 }}
                >
                  ← Previous Stage
                </button>
              )}
              {step < 3 ? (
                <button
                  type="button"
                  onClick={() => setStep((step + 1) as FlowStepIndex)}
                  className="cw-btn-primary"
                  style={{ padding: '9px 16px', fontSize: 13 }}
                >
                  Next Stage ({FLOW_STAGES[step + 1].label}) →
                </button>
              ) : (
                <Link
                  href="/chess/leaderboard"
                  className="cw-btn-primary"
                  style={{ padding: '9px 16px', fontSize: 13 }}
                >
                  Inspect Live Hall of Ranks →
                </Link>
              )}
            </div>
          </div>

          <div className="cw-flow-panel__visual">
            {step === 0 && (
              <div>
                <div className="cw-tc-grid">
                  {CHESS_POOLS.flatMap((pool) =>
                    pool.controls.map((ctrl) => {
                      const active = selectedControlId === ctrl.id;
                      const live = overview?.pools.find((p) => p.pool === pool.id);
                      return (
                        <button
                          key={ctrl.id}
                          type="button"
                          onClick={() => setSelectedControlId(ctrl.id)}
                          className={`cw-tc-tile${active ? ' cw-tc-tile--active' : ''}`}
                          style={{ '--cw-tc-accent': pool.accent } as React.CSSProperties}
                        >
                          <span className="cw-tc-tile__clock cw-mono">{ctrl.label}</span>
                          <span className="cw-tc-tile__pool">
                            <PoolTempoIcon pool={pool.id} size={12} />
                            {pool.label}
                          </span>
                          <span className="cw-mono" style={{ fontSize: 10.5, color: '#8e86ab' }}>
                            {live?.queued_players ?? 0} queued
                          </span>
                        </button>
                      );
                    })
                  )}
                </div>
                <div style={{ marginTop: 12, fontSize: 12.5, color: '#c5bedb', display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 8 }}>
                  <span>
                    Selected preset: <strong className="cw-mono" style={{ color: '#e8c987' }}>{selectedControlId}</strong>
                  </span>
                  <Link
                    href={`/chess/leaderboard?pool=${selectedControlId.split('_')[0]}`}
                    className="cw-btn-mini"
                  >
                    Open Pool Ladder →
                  </Link>
                </div>
              </div>
            )}

            {step === 1 && (
              <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                {MATCHMAKING_WINDOW_STEPS.map((w, idx) => (
                  <div key={w.waitRange} className="cw-radar-row">
                    <span className="cw-mono" style={{ color: '#e8c987', fontWeight: 700, minWidth: 68 }}>
                      {w.waitRange}
                    </span>
                    <div className="cw-radar-bar">
                      <div
                        className="cw-radar-bar__fill"
                        style={{ width: `${Math.min(100, 22 + idx * 19)}%` }}
                      />
                    </div>
                    <span className="cw-mono" style={{ color: '#34d399', fontWeight: 700, minWidth: 74, textAlign: 'right' }}>
                      {w.spread}
                    </span>
                  </div>
                ))}
                <div className="cw-astral-panel" style={{ padding: '10px 14px', marginTop: 4, display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
                  <span style={{ fontSize: 12.5, color: '#c5bedb' }}>
                    Direct Friend Seal (Rated or Casual)
                  </span>
                  <span className="cw-mono" style={{ fontSize: 13, letterSpacing: '0.18em', color: '#e8c987', fontWeight: 700 }}>
                    K9M4X2
                  </span>
                </div>
              </div>
            )}

            {step === 2 && (
              <div className="cw-duel-preview">
                <div className="cw-mini-board" style={{ maxWidth: 248 }} aria-label="Interactive Nocturne Staunton board preview">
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
                          <img src={`/chess/pieces/${piece}.webp`} alt={piece} width={30} height={30} />
                        )}
                      </div>
                    );
                  })}
                </div>

                <div style={{ display: 'flex', flexDirection: 'column', gap: 10, flex: 1, minWidth: 190 }}>
                  <div className="cw-hud-strip">
                    <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                      <img src={kuroha.portraitPath} alt={kuroha.name} width={28} height={28} style={{ borderRadius: 7 }} />
                      <span style={{ fontSize: 12.5, fontWeight: 700, color: '#f6f2ff' }}>{kuroha.name}</span>
                    </div>
                    <span className="cw-mono cw-clock-pill cw-clock-pill--low">0:14.8</span>
                  </div>
                  <div className="cw-mono" style={{ fontSize: 12, color: '#e8c987' }}>
                    Ply {activeFrame.ply} / {demoFrames.length - 1}{activeFrame.san ? ` · ${activeFrame.san}` : ''}
                  </div>
                  <p style={{ margin: 0, fontSize: 12.5, lineHeight: 1.5, color: '#c5bedb' }}>
                    {activeNote}
                  </p>
                  <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                    <button
                      type="button"
                      className="cw-btn-mini"
                      disabled={demoPly <= 0}
                      onClick={() => setDemoPly((p) => Math.max(0, p - 1))}
                    >
                      ◀ Prev
                    </button>
                    <button
                      type="button"
                      className="cw-btn-mini"
                      disabled={demoPly >= demoFrames.length - 1}
                      onClick={() => setDemoPly((p) => Math.min(demoFrames.length - 1, p + 1))}
                    >
                      Next ▶
                    </button>
                    <Link href="/chess/matches" className="cw-btn-mini">
                      Full Replayer →
                    </Link>
                  </div>
                </div>
              </div>
            )}

            {step === 3 && (
              <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
                <div className="cw-astral-panel" style={{ padding: 16, display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 12, flexWrap: 'wrap' }}>
                  <div>
                    <div style={{ display: 'inline-flex', alignItems: 'center', gap: 7, color: '#34d399', fontSize: 12.5, fontWeight: 700 }}>
                      <ShieldCheckIcon size={15} color="#34d399" />
                      <span>Checkmate · Glicko-2 Settled</span>
                    </div>
                    <div style={{ fontSize: 22, fontWeight: 800, color: '#f6f2ff', marginTop: 6 }} className="cw-mono">
                      1520 → 1544 <span style={{ color: '#34d399' }}>+24</span>
                    </div>
                    <div className="cw-mono" style={{ fontSize: 11.5, color: '#8e86ab', marginTop: 4 }}>
                      RD 88 → 79 · Platinum Crest · Blitz Pool
                    </div>
                  </div>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '8px 14px', borderRadius: 12, background: 'rgba(110, 231, 245, 0.12)', border: '1px solid rgba(110, 231, 245, 0.35)' }}>
                    <CrownEmblem size={16} color="#6ee7f5" />
                    <span style={{ color: '#6ee7f5', fontWeight: 700, fontSize: 13 }}>Platinum</span>
                  </div>
                </div>
                <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, minmax(0, 1fr))', gap: 8 }}>
                  <div className="cw-astral-panel" style={{ padding: 12 }}>
                    <div className="cw-mono" style={{ fontSize: 13, fontWeight: 700, color: '#e8c987' }}>I4 Safe</div>
                    <div style={{ fontSize: 11.5, color: '#8e86ab', marginTop: 2 }}>History-ID dedup</div>
                  </div>
                  <div className="cw-astral-panel" style={{ padding: 12 }}>
                    <div className="cw-mono" style={{ fontSize: 13, fontWeight: 700, color: '#a78bfa' }}>Eval Unlock</div>
                    <div style={{ fontSize: 11.5, color: '#8e86ab', marginTop: 2 }}>Post-game review</div>
                  </div>
                  <div className="cw-astral-panel" style={{ padding: 12 }}>
                    <div className="cw-mono" style={{ fontSize: 13, fontWeight: 700, color: '#34d399' }}>FIDE PGN</div>
                    <div style={{ fontSize: 11.5, color: '#8e86ab', marginTop: 2 }}>1-click export</div>
                  </div>
                </div>
              </div>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}
