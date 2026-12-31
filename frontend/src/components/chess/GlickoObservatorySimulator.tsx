// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import { CHESS_LEAGUE_TIERS } from '../../chess/schemas/arena';
import {
  resolveLeagueTier,
  simApplyInactivityDecay,
  simPreviewStakes,
  simUpdateGlicko2,
  type SimGlicko2State,
} from '../../chess/schemas/glicko2Sim';
import { CrownEmblem, ShieldCheckIcon } from './ChessEmblems';

interface SimHistoryPoint {
  readonly game: number;
  readonly rating: number;
  readonly rd: number;
  readonly outcome: 'Seed' | 'Win' | 'Draw' | 'Loss' | 'Idle 4w';
  readonly delta: number;
}

const INITIAL_SIM_STATE: SimGlicko2State = {
  rating: 1500,
  rd: 220,
  volatility: 0.06,
};

export function GlickoObservatorySimulator() {
  const [player, setPlayer] = useState<SimGlicko2State>(INITIAL_SIM_STATE);
  const [oppRating, setOppRating] = useState<number>(1560);
  const [oppRd, setOppRd] = useState<number>(80);
  const [history, setHistory] = useState<SimHistoryPoint[]>([
    { game: 0, rating: 1500, rd: 220, outcome: 'Seed', delta: 0 },
  ]);

  const opponent: SimGlicko2State = useMemo(
    () => ({ rating: oppRating, rd: oppRd, volatility: 0.06 }),
    [oppRating, oppRd]
  );

  const stakes = useMemo(() => simPreviewStakes(player, opponent), [player, opponent]);
  const league = useMemo(() => resolveLeagueTier(player.rating, CHESS_LEAGUE_TIERS), [player.rating]);
  const isProvisional = player.rd > 110 || history.length - 1 < 10;

  const applyOutcome = (score: 1 | 0.5 | 0, label: 'Win' | 'Draw' | 'Loss') => {
    const next = simUpdateGlicko2(player, [
      { opponentRating: oppRating, opponentRd: oppRd, score },
    ]);
    const delta = Math.round(next.rating) - Math.round(player.rating);
    setPlayer(next);
    setHistory((prev) => [
      ...prev.slice(-11),
      {
        game: prev[prev.length - 1].game + 1,
        rating: Math.round(next.rating),
        rd: Math.round(next.rd),
        outcome: label,
        delta,
      },
    ]);
  };

  const applyIdleDecay = () => {
    const next = simApplyInactivityDecay(player, 4);
    setPlayer(next);
    setHistory((prev) => [
      ...prev.slice(-11),
      {
        game: prev[prev.length - 1].game + 1,
        rating: Math.round(next.rating),
        rd: Math.round(next.rd),
        outcome: 'Idle 4w',
        delta: 0,
      },
    ]);
  };

  const resetSim = (seedRating = 1500, seedRd = 220) => {
    const seeded: SimGlicko2State = { rating: seedRating, rd: seedRd, volatility: 0.06 };
    setPlayer(seeded);
    setHistory([{ game: 0, rating: seedRating, rd: seedRd, outcome: 'Seed', delta: 0 }]);
  };

  // Compute SVG sparkline coordinates with Y-axis bounds
  const ratings = history.map((h) => h.rating);
  const minR = Math.min(...ratings, 1300) - 40;
  const maxR = Math.max(...ratings, 1700) + 40;
  const midR = Math.round((minR + maxR) / 2);
  const span = Math.max(120, maxR - minR);
  const polylinePoints = history
    .map((pt, idx) => {
      const x = history.length === 1 ? 205 : 44 + (idx / (history.length - 1)) * 316;
      const y = 114 - ((pt.rating - minR) / span) * 92;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(' ');

  return (
    <section id="rating-observatory" className="cw-section">
      <div className="cw-shell">
        <div className="cw-heading-row">
          <div>
            <h2 className="cw-h2">Rating Observatory — Interactive Glicko-2 Lab</h2>
            <p className="cw-lead" style={{ marginTop: 6 }}>
              Test the exact Mark Glickman Glicko-2 equation running on MEOW/ACC’s Rust server.
              Simulate upsets, expected wins, and draws to watch rating uncertainty (RD) tighten
              and League Crests evolve.
            </p>
          </div>
          <span className="cw-mono" style={{ fontSize: 11.5, color: '#e8c987' }}>
            Illustrative Local Simulator · Exact Server Formula (Non-Live)
          </span>
        </div>

        <div className="cw-lab-grid cw-astral-panel">
          {/* Controls Column */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 12, flexWrap: 'wrap' }}>
              <div>
                <div className="cw-mono" style={{ fontSize: 28, fontWeight: 800, color: '#f6f2ff' }}>
                  {Math.round(player.rating)}
                  {isProvisional ? '?' : ''}
                  <span style={{ fontSize: 13, fontWeight: 600, color: '#8e86ab', marginLeft: 10 }}>
                    ±{Math.round(player.rd)} RD
                  </span>
                </div>
                <div style={{ fontSize: 12.5, color: '#c5bedb', marginTop: 2 }}>
                  {isProvisional
                    ? 'Provisional (?) — RD > 110 or fewer than 10 games'
                    : 'Established rating — tight RD confidence interval'}
                </div>
              </div>
              <div
                style={{
                  display: 'inline-flex',
                  alignItems: 'center',
                  gap: 8,
                  padding: '7px 13px',
                  borderRadius: 11,
                  background: 'rgba(255, 255, 255, 0.04)',
                  border: `1px solid ${league.color}`,
                }}
              >
                <CrownEmblem size={15} color={league.color} />
                <span style={{ color: league.color, fontWeight: 700, fontSize: 13 }}>{league.label}</span>
              </div>
            </div>

            <div className="cw-slider-row">
              <div className="cw-attr-row__top">
                <label htmlFor="sim-player-rating">Your Starting ELO</label>
                <span className="cw-mono" style={{ color: '#e8c987' }}>{Math.round(player.rating)}</span>
              </div>
              <input
                id="sim-player-rating"
                type="range"
                min={900}
                max={2400}
                step={10}
                value={Math.round(player.rating)}
                onChange={(e) => resetSim(Number(e.target.value), Math.round(player.rd))}
                className="cw-range"
              />
            </div>

            <div className="cw-slider-row">
              <div className="cw-attr-row__top">
                <label htmlFor="sim-player-rd">Your Uncertainty (RD)</label>
                <span className="cw-mono" style={{ color: '#a78bfa' }}>RD {Math.round(player.rd)}</span>
              </div>
              <input
                id="sim-player-rd"
                type="range"
                min={35}
                max={350}
                step={5}
                value={Math.round(player.rd)}
                onChange={(e) => resetSim(Math.round(player.rating), Number(e.target.value))}
                className="cw-range"
              />
            </div>

            <div className="cw-slider-row">
              <div className="cw-attr-row__top">
                <label htmlFor="sim-opp-rating">Opponent ELO (RD {oppRd})</label>
                <span className="cw-mono" style={{ color: '#38bdf8' }}>{oppRating}</span>
              </div>
              <input
                id="sim-opp-rating"
                type="range"
                min={900}
                max={2400}
                step={10}
                value={oppRating}
                onChange={(e) => setOppRating(Number(e.target.value))}
                className="cw-range"
              />
              <div style={{ display: 'flex', gap: 6, marginTop: 6, flexWrap: 'wrap' }}>
                <button type="button" onClick={() => { setOppRating(1200); setOppRd(75); }} className="cw-btn-mini">
                  Underdog (1200)
                </button>
                <button type="button" onClick={() => { setOppRating(Math.round(player.rating)); setOppRd(75); }} className="cw-btn-mini">
                  Mirror Match
                </button>
                <button type="button" onClick={() => { setOppRating(1950); setOppRd(55); }} className="cw-btn-mini">
                  Master Boss (1950)
                </button>
              </div>
            </div>

            {/* Expected Win Bar & Action Triggers */}
            <div>
              <div className="cw-attr-row__top">
                <span>Expected Score vs {oppRating}</span>
                <span className="cw-mono" style={{ color: '#34d399' }}>{stakes.expectedWinPct}%</span>
              </div>
              <div className="cw-attr-track">
                <div className="cw-attr-fill" style={{ width: `${stakes.expectedWinPct}%`, background: '#34d399' }} />
              </div>
            </div>

            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, minmax(0, 1fr))', gap: 8 }}>
              <button
                type="button"
                onClick={() => applyOutcome(1, 'Win')}
                className="cw-sim-outcome cw-sim-outcome--win"
              >
                <span>Simulate Win</span>
                <strong className="cw-mono">
                  {stakes.winDelta >= 0 ? `+${stakes.winDelta}` : stakes.winDelta}
                </strong>
              </button>
              <button
                type="button"
                onClick={() => applyOutcome(0.5, 'Draw')}
                className="cw-sim-outcome cw-sim-outcome--draw"
              >
                <span>Simulate Draw</span>
                <strong className="cw-mono">
                  {stakes.drawDelta >= 0 ? `+${stakes.drawDelta}` : stakes.drawDelta}
                </strong>
              </button>
              <button
                type="button"
                onClick={() => applyOutcome(0, 'Loss')}
                className="cw-sim-outcome cw-sim-outcome--loss"
              >
                <span>Simulate Loss</span>
                <strong className="cw-mono">
                  {stakes.lossDelta >= 0 ? `+${stakes.lossDelta}` : stakes.lossDelta}
                </strong>
              </button>
            </div>
          </div>

          {/* Trajectory Visualization Column */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
              <h3 className="cw-h3">Simulated Trajectory ({history.length - 1} steps)</h3>
              <div style={{ display: 'flex', gap: 6 }}>
                <button type="button" onClick={applyIdleDecay} className="cw-btn-mini" title="Simulate 4 weeks away — rating stays unchanged while RD expands">
                  +4w Idle (RD↑)
                </button>
                <button type="button" onClick={() => resetSim(1500, 220)} className="cw-btn-mini">
                  Reset
                </button>
              </div>
            </div>

            <div className="cw-sparkline-box">
              <svg viewBox="0 0 380 132" style={{ width: '100%', height: 'auto', display: 'block' }} role="img" aria-label="Simulated Glicko-2 rating progression chart">
                <text x="6" y="25" fill="#8e86ab" fontSize="9.5" fontFamily="monospace">{Math.round(maxR)}</text>
                <text x="6" y="71" fill="#8e86ab" fontSize="9.5" fontFamily="monospace">{midR}</text>
                <text x="6" y="117" fill="#8e86ab" fontSize="9.5" fontFamily="monospace">{Math.round(minR)}</text>
                <line x1="44" y1="22" x2="360" y2="22" stroke="rgba(196, 181, 253, 0.12)" strokeDasharray="3 4" />
                <line x1="44" y1="68" x2="360" y2="68" stroke="rgba(196, 181, 253, 0.12)" strokeDasharray="3 4" />
                <line x1="44" y1="114" x2="360" y2="114" stroke="rgba(196, 181, 253, 0.16)" />

                <polyline
                  fill="none"
                  stroke="#e8c987"
                  strokeWidth="2.4"
                  strokeLinejoin="round"
                  points={polylinePoints}
                />

                {history.map((pt, idx) => {
                  const x = history.length === 1 ? 205 : 44 + (idx / (history.length - 1)) * 316;
                  const y = 114 - ((pt.rating - minR) / span) * 92;
                  const fill =
                    pt.outcome === 'Win'
                      ? '#34d399'
                      : pt.outcome === 'Loss'
                        ? '#fb7185'
                        : pt.outcome === 'Idle 4w'
                          ? '#a78bfa'
                          : '#e8c987';
                  return (
                    <g key={pt.game}>
                      <circle cx={x} cy={y} r="4.4" fill={fill} stroke="#07060f" strokeWidth="1.5">
                        <title>{`${pt.outcome}: ${pt.rating} ELO (RD ${pt.rd})`}</title>
                      </circle>
                    </g>
                  );
                })}
              </svg>
            </div>

            <div className="cw-sim-log">
              {history.slice(-5).reverse().map((entry) => (
                <div key={entry.game} className="cw-sim-log__row cw-mono">
                  <span style={{ color: '#8e86ab' }}>
                    {entry.game === 0 ? 'Seed' : `G${entry.game}`} · {entry.outcome}
                  </span>
                  <span style={{ color: '#f6f2ff', fontWeight: 700 }}>{entry.rating}</span>
                  <span style={{ color: '#a78bfa' }}>RD {entry.rd}</span>
                  <span style={{ color: entry.delta > 0 ? '#34d399' : entry.delta < 0 ? '#fb7185' : '#8e86ab' }}>
                    {entry.delta > 0 ? `+${entry.delta}` : entry.delta}
                  </span>
                </div>
              ))}
            </div>

            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10, flexWrap: 'wrap', paddingTop: 4 }}>
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, fontSize: 12, color: '#8e86ab' }}>
                <ShieldCheckIcon size={14} color="#34d399" />
                <span>Bullet, Blitz &amp; Rapid calculate independently.</span>
              </span>
              <Link href="/chess/codex" className="cw-btn-mini">
                Inspect Full Math Spec →
              </Link>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
