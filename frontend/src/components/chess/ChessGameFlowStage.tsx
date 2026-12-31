// [LAYER: UI]
'use client';

import { useEffect, useMemo, useState } from 'react';
import Link from 'next/link';
import { CHESS_POOLS, type ChessArenaOverviewPayload } from '../../chess/schemas/arena';
import { CHESS_CHARACTER_ROSTER } from '../../chess/schemas/characters';
import { MATCHMAKING_WINDOW_STEPS } from '../../chess/schemas/rules';
import { buildReplayFrames, SHOWCASE_OPERA_MOVES } from '../../chess/schemas/replayBoard';
import { AstralStarIcon, CrownEmblem, PoolTempoIcon, ShieldCheckIcon } from './ChessEmblems';

type FlowStepIndex = 0 | 1 | 2 | 3;

type PairingEdgeState = 'searching' | 'matched' | 'cancelled' | 'timeout' | 'abort';

const PAIRING_EDGE_STATES: Record<PairingEdgeState, { label: string; detail: string; tone: string }> = {
  searching: {
    label: 'Searching',
    detail: 'Ticket held in single-lock ArenaCoordinator; heartbeat renews every 5s while brackets sweep ±100 → ±900 ELO.',
    tone: '#a78bfa',
  },
  matched: {
    label: 'Matched',
    detail: 'Atomic reservation assigns color-balanced White/Black seats and opens the realtime SSE stream prior to ply 0.',
    tone: '#34d399',
  },
  cancelled: {
    label: 'Cancelled',
    detail: 'Leaving queue releases your slot immediately with zero rating change or cooldown penalty.',
    tone: '#c5bedb',
  },
  timeout: {
    label: '45s Timeout',
    detail: 'If a client disconnects mid-queue, stale tickets auto-evict after 45s without heartbeat (Invariant I2).',
    tone: '#fb923c',
  },
  abort: {
    label: '30s First-Move Abort',
    detail: 'Matches with fewer than 2 plies automatically abort after 30s of inactivity with 0 ELO change.',
    tone: '#fb7185',
  },
};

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
      'Pick any of the 7 official time controls across Bullet, Blitz, or Rapid — each tracked by an isolated Glicko-2 ladder. Test the live clock demo to feel Fischer increments and low-time tension.',
  },
  {
    index: 1,
    roman: 'II',
    label: 'Pairing',
    title: 'Expanding-Window Radar or Friend Seal',
    summary:
      'Automated matchmaking sweeps outward from ±100 to ±900 ELO with repeat-opponent diversity and color-balance parity — or forge a 6-character Rated/Casual friend seal.',
  },
  {
    index: 2,
    roman: 'III',
    label: 'Duel',
    title: 'Server-Authoritative FIDE Board',
    summary:
      'Play on custom Nocturne Staunton pieces with premoves, right-click tactical arrows, 120ms lag grace, and tenth-of-a-second endgame clocks.',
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

function formatClockMs(ms: number): string {
  const clamped = Math.max(0, ms);
  const totalSecs = Math.floor(clamped / 1000);
  const mins = Math.floor(totalSecs / 60);
  const secs = totalSecs % 60;
  if (clamped < 20_000) {
    const tenths = Math.floor((clamped % 1000) / 100);
    return `${mins}:${String(secs).padStart(2, '0')}.${tenths}`;
  }
  return `${mins}:${String(secs).padStart(2, '0')}`;
}

export function ChessGameFlowStage({
  overview,
}: {
  overview: ChessArenaOverviewPayload | null;
}) {
  const [step, setStep] = useState<FlowStepIndex>(0);
  const [selectedControlId, setSelectedControlId] = useState<string>('blitz_3_2');
  const [pairingState, setPairingState] = useState<PairingEdgeState>('searching');
  const [demoPly, setDemoPly] = useState<number>(10);

  // Interactive Clock Tempo Simulator state (local demo)
  const allControls = useMemo(
    () => CHESS_POOLS.flatMap((pool) => pool.controls.map((c) => ({ ...c, pool }))),
    []
  );
  const selectedCtrl =
    allControls.find((c) => c.id === selectedControlId) ?? allControls[3];

  const [clockRunning, setClockRunning] = useState(false);
  const [activeSide, setActiveSide] = useState<'w' | 'b'>('w');
  const [whiteMs, setWhiteMs] = useState(selectedCtrl.initialSecs * 1000);
  const [blackMs, setBlackMs] = useState(selectedCtrl.initialSecs * 1000);
  const [incrementFlash, setIncrementFlash] = useState<string | null>(null);

  const selectControl = (id: string) => {
    const ctrl = allControls.find((c) => c.id === id) ?? selectedCtrl;
    setSelectedControlId(id);
    setClockRunning(false);
    setActiveSide('w');
    setWhiteMs(ctrl.initialSecs * 1000);
    setBlackMs(ctrl.initialSecs * 1000);
    setIncrementFlash(null);
  };

  const flaggedSide: 'w' | 'b' | null =
    whiteMs === 0 ? 'w' : blackMs === 0 ? 'b' : null;

  // Pause clock automatically when leaving Stage I or once a flag occurs
  useEffect(() => {
    if (!clockRunning || step !== 0 || flaggedSide) return;
    const timer = window.setInterval(() => {
      if (activeSide === 'w') {
        setWhiteMs((ms) => {
          const next = Math.max(0, ms - 100);
          if (next === 0) setClockRunning(false);
          return next;
        });
      } else {
        setBlackMs((ms) => {
          const next = Math.max(0, ms - 100);
          if (next === 0) setClockRunning(false);
          return next;
        });
      }
    }, 100);
    return () => window.clearInterval(timer);
  }, [clockRunning, activeSide, step, flaggedSide]);

  const handleClockTapMove = () => {
    if (flaggedSide) {
      selectControl(selectedControlId);
      return;
    }
    const incMs = selectedCtrl.incrementSecs * 1000;
    if (!clockRunning) {
      setClockRunning(true);
    }
    if (activeSide === 'w') {
      if (incMs > 0) {
        setWhiteMs((ms) => ms + incMs);
        setIncrementFlash(`White +${selectedCtrl.incrementSecs}s`);
      } else {
        setIncrementFlash(null);
      }
      setActiveSide('b');
    } else {
      if (incMs > 0) {
        setBlackMs((ms) => ms + incMs);
        setIncrementFlash(`Black +${selectedCtrl.incrementSecs}s`);
      } else {
        setIncrementFlash(null);
      }
      setActiveSide('w');
    }
  };

  const demoFrames = useMemo(() => buildReplayFrames(SHOWCASE_OPERA_MOVES), []);
  const activeFrame = demoFrames[Math.min(demoPly, demoFrames.length - 1)] ?? demoFrames[0];
  const activeNote =
    demoPly > 0
      ? SHOWCASE_OPERA_MOVES[demoPly - 1]?.note
      : 'Starting position — step forward to inspect tactical flow.';

  const kuroha = CHESS_CHARACTER_ROSTER[0];
  const currentStage = FLOW_STAGES[step];

  return (
    <section id="game-flow" className="cw-section cw-flow-section">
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
                  {allControls.map((ctrl) => {
                    const active = selectedControlId === ctrl.id;
                    const live = overview?.pools.find((p) => p.pool === ctrl.pool.id);
                    return (
                      <button
                        key={ctrl.id}
                        type="button"
                        onClick={() => selectControl(ctrl.id)}
                        className={`cw-tc-tile${active ? ' cw-tc-tile--active' : ''}`}
                        style={{ '--cw-tc-accent': ctrl.pool.accent } as React.CSSProperties}
                      >
                        <span className="cw-tc-tile__clock cw-mono">{ctrl.label}</span>
                        <span className="cw-tc-tile__pool">
                          <PoolTempoIcon pool={ctrl.pool.id} size={12} />
                          {ctrl.pool.label}
                        </span>
                        <span className="cw-mono" style={{ fontSize: 10.5, color: '#8e86ab' }}>
                          {live?.queued_players ?? 0} queued
                        </span>
                      </button>
                    );
                  })}
                </div>

                {/* Live Interactive Clock Tempo Simulator */}
                <div className="cw-clock-sim">
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                    <span className="cw-mono" style={{ fontSize: 11.5, color: '#e8c987' }}>
                      Clock Tempo Demo ({selectedCtrl.label} · {selectedCtrl.pool.paceTag})
                    </span>
                    {incrementFlash && (
                      <span className="cw-mono" style={{ fontSize: 11.5, color: '#34d399', fontWeight: 700 }}>
                        {incrementFlash}
                      </span>
                    )}
                  </div>
                  <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8, marginTop: 8 }}>
                    <div className={`cw-clock-face${clockRunning && activeSide === 'w' ? ' cw-clock-face--active' : ''}`}>
                      <span style={{ fontSize: 11, color: '#8e86ab' }}>White</span>
                      <span className={`cw-mono cw-clock-face__time${whiteMs < 20_000 ? ' cw-clock-face__time--low' : ''}`}>
                        {formatClockMs(whiteMs)}
                      </span>
                    </div>
                    <div className={`cw-clock-face${clockRunning && activeSide === 'b' ? ' cw-clock-face--active' : ''}`}>
                      <span style={{ fontSize: 11, color: '#8e86ab' }}>Black</span>
                      <span className={`cw-mono cw-clock-face__time${blackMs < 20_000 ? ' cw-clock-face__time--low' : ''}`}>
                        {formatClockMs(blackMs)}
                      </span>
                    </div>
                  </div>
                  {flaggedSide && (
                    <div className="cw-mono" style={{ marginTop: 8, padding: '7px 10px', borderRadius: 8, background: 'rgba(251, 113, 133, 0.14)', border: '1px solid rgba(251, 113, 133, 0.38)', color: '#fda4af', fontSize: 11.5 }}>
                      {flaggedSide === 'w' ? 'White' : 'Black'} flagged (0:00.0) — Server verifies FIDE Art. 6.9 mating material before awarding timeout win.
                    </div>
                  )}
                  <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', marginTop: 10, justifyContent: 'space-between', alignItems: 'center' }}>
                    <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                      <button
                        type="button"
                        onClick={handleClockTapMove}
                        className="cw-btn-primary"
                        style={{ padding: '6px 12px', fontSize: 12 }}
                      >
                        {flaggedSide
                          ? 'Restart Clock Demo'
                          : clockRunning
                            ? `Tap Move (${activeSide === 'w' ? 'White' : 'Black'} →)`
                            : 'Start Clock & Tap Move'}
                      </button>
                      <button
                        type="button"
                        onClick={() => {
                          setWhiteMs(15_400);
                          setClockRunning(true);
                          setActiveSide('w');
                        }}
                        className="cw-btn-mini"
                      >
                        Test Low-Time (0:15.4)
                      </button>
                      <button
                        type="button"
                        onClick={() => selectControl(selectedControlId)}
                        className="cw-btn-mini"
                      >
                        Reset
                      </button>
                    </div>
                    <Link href={`/chess/leaderboard?pool=${selectedCtrl.pool.id}`} className="cw-btn-mini">
                      Open {selectedCtrl.pool.label} Ladder →
                    </Link>
                  </div>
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

                <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', marginTop: 4 }}>
                  {(Object.keys(PAIRING_EDGE_STATES) as PairingEdgeState[]).map((key) => (
                    <button
                      key={key}
                      type="button"
                      onClick={() => setPairingState(key)}
                      className={`cw-btn-mini${pairingState === key ? ' cw-btn-mini--live' : ''}`}
                    >
                      {PAIRING_EDGE_STATES[key].label}
                    </button>
                  ))}
                </div>
                <div className="cw-astral-panel" style={{ padding: '10px 14px', fontSize: 12.5, lineHeight: 1.5, color: '#c5bedb' }}>
                  <strong style={{ color: PAIRING_EDGE_STATES[pairingState].tone }}>
                    {PAIRING_EDGE_STATES[pairingState].label}:
                  </strong>{' '}
                  {PAIRING_EDGE_STATES[pairingState].detail}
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
                    Illustrative Study · Ply {activeFrame.ply} / {demoFrames.length - 1}{activeFrame.san ? ` · ${activeFrame.san}` : ''}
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
                      <span>Illustrative Settlement Example</span>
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
