// [LAYER: UI]
'use client';

import { useState } from 'react';
import Link from 'next/link';
import type { ChessArenaOverviewPayload } from '../../chess/schemas/arena';
import { AstralStarIcon } from './ChessEmblems';

interface WorldNodeSpec {
  readonly id: string;
  readonly name: string;
  readonly role: string;
  readonly href: string;
  readonly cta: string;
  readonly x: number;
  readonly y: number;
  readonly accent: string;
  readonly detail: string;
}

const WORLD_NODES: readonly WorldNodeSpec[] = [
  {
    id: 'sanctuary',
    name: 'Sanctuary Hub',
    role: 'FIDE × IDE Arrival',
    href: '/chess',
    cta: 'You Are Here',
    x: 240,
    y: 126,
    accent: '#e8c987',
    detail: 'The nocturnal foyer where IDE and FIDE converge — interactive board lab, four-stage lifecycle, and Glicko-2 observatory.',
  },
  {
    id: 'leaderboard',
    name: 'Hall of Ranks',
    role: 'Pooled Glicko-2 Ladders',
    href: '/chess/leaderboard',
    cta: 'Open Hall of Ranks →',
    x: 420,
    y: 52,
    accent: '#fb923c',
    detail: 'Live Bullet, Blitz, and Rapid standings synced from Cloudflare D1 with provisional gates, search filters, and 8 league crests.',
  },
  {
    id: 'characters',
    name: 'Order of Six',
    role: 'Nekomimi Strategists',
    href: '/chess/characters',
    cta: 'Meet the Order of Six →',
    x: 430,
    y: 196,
    accent: '#a78bfa',
    detail: 'Kuroha, Haku, Sora, Yoru, Mikan, and Nori — six canonical companions embodying all six chess pieces with calibrated Negamax tiers.',
  },
  {
    id: 'matches',
    name: 'Match Archive',
    role: 'PGN Ledger & Replayer',
    href: '/chess/matches',
    cta: 'Open Match Archive →',
    x: 68,
    y: 56,
    accent: '#38bdf8',
    detail: 'Interactive move-by-move FIDE board replayer with keyboard scrubbing, rated/casual filters, and 1-click official PGN export.',
  },
  {
    id: 'codex',
    name: 'Astral Codex',
    role: 'Rules & API Schemas',
    href: '/chess/codex',
    cta: 'Read Astral Codex →',
    x: 70,
    y: 198,
    accent: '#34d399',
    detail: 'Complete Mark Glickman Glicko-2 constants, expanding matchmaking brackets, FIDE Art. 6.9 / 9.2.2 rules, and concurrency invariants I1–I4.',
  },
  {
    id: 'native',
    name: 'Native IDE Arena',
    role: 'Live Matchmaking (⇧⌘J)',
    href: '/code',
    cta: 'Get MEOW/ACC macOS →',
    x: 240,
    y: 230,
    accent: '#f472b6',
    detail: 'Play live ranked matchmaking, direct friend seals, or offline sparring against the Order of Six inside the native macOS IDE.',
  },
];

const EDGES: ReadonlyArray<[string, string]> = [
  ['sanctuary', 'leaderboard'],
  ['sanctuary', 'characters'],
  ['sanctuary', 'matches'],
  ['sanctuary', 'codex'],
  ['sanctuary', 'native'],
  ['leaderboard', 'matches'],
  ['characters', 'native'],
  ['codex', 'matches'],
];

export function NocturneWorldMap({
  overview,
}: {
  overview: ChessArenaOverviewPayload | null;
}) {
  const [selectedId, setSelectedId] = useState<string>('leaderboard');
  const current = WORLD_NODES.find((n) => n.id === selectedId) ?? WORLD_NODES[0];

  const totalQueued = overview?.pools.reduce((acc, p) => acc + p.queued_players, 0) ?? 0;
  const totalLive = overview?.pools.reduce((acc, p) => acc + p.active_matches, 0) ?? 0;
  const totalRanked = overview?.pools.reduce((acc, p) => acc + p.ranked_players, 0) ?? 0;

  const nodeMap = new Map(WORLD_NODES.map((n) => [n.id, n]));

  return (
    <section id="world-map" className="cw-section">
      <div className="cw-shell">
        <div className="cw-heading-row">
          <div>
            <h2 className="cw-h2">Nocturne Parlor World Map</h2>
            <p className="cw-lead" style={{ marginTop: 6 }}>
              Six connected chambers forming one explorable realm. Select any star node to inspect
              how web archives, live D1 ladders, and the native macOS IDE link together.
            </p>
          </div>
          <div className="cw-mono" style={{ fontSize: 12, color: '#e8c987' }}>
            Live Edge Pulse: {totalQueued} queued · {totalLive} live · {totalRanked} ranked
          </div>
        </div>

        <div className="cw-worldmap-grid cw-astral-panel">
          <div className="cw-worldmap-canvas">
            <svg
              viewBox="0 0 500 264"
              className="cw-worldmap-svg"
              role="img"
              aria-label="Interactive constellation map of the six Nocturne Parlor destinations"
            >
              <circle cx="240" cy="126" r="96" fill="none" stroke="rgba(232, 201, 135, 0.14)" strokeDasharray="3 5" />
              <circle cx="240" cy="126" r="52" fill="none" stroke="rgba(167, 139, 250, 0.18)" />

              {EDGES.map(([aId, bId]) => {
                const a = nodeMap.get(aId);
                const b = nodeMap.get(bId);
                if (!a || !b) return null;
                const active = aId === selectedId || bId === selectedId;
                return (
                  <line
                    key={`${aId}-${bId}`}
                    x1={a.x}
                    y1={a.y}
                    x2={b.x}
                    y2={b.y}
                    stroke={active ? 'rgba(232, 201, 135, 0.65)' : 'rgba(196, 181, 253, 0.18)'}
                    strokeWidth={active ? 1.8 : 1}
                  />
                );
              })}

              {WORLD_NODES.map((node) => {
                const isActive = node.id === selectedId;
                return (
                  <g
                    key={node.id}
                    className="cw-map-node"
                    onClick={() => setSelectedId(node.id)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' || e.key === ' ') {
                        e.preventDefault();
                        setSelectedId(node.id);
                      }
                    }}
                    tabIndex={0}
                    role="button"
                    aria-label={`${node.name} — ${node.role}`}
                    aria-pressed={isActive}
                  >
                    {isActive && (
                      <circle cx={node.x} cy={node.y} r="18" fill={node.accent} opacity="0.20" />
                    )}
                    <circle
                      cx={node.x}
                      cy={node.y}
                      r={isActive ? 9.5 : 7}
                      fill={isActive ? node.accent : '#151128'}
                      stroke={node.accent}
                      strokeWidth="2"
                    />
                    <text
                      x={node.x}
                      y={node.y > 205 ? node.y + 22 : node.y - 14}
                      textAnchor="middle"
                      fill={isActive ? '#fffdf7' : '#c5bedb'}
                      fontSize="11"
                      fontWeight={isActive ? 700 : 600}
                    >
                      {node.name}
                    </text>
                  </g>
                );
              })}
            </svg>
          </div>

          <div className="cw-worldmap-inspector">
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10, flexWrap: 'wrap' }}>
              <h3 className="cw-h2" style={{ fontSize: '1.35rem', color: current.accent }}>
                {current.name}
              </h3>
              <span className="cw-mono" style={{ fontSize: 11.5, color: '#e8c987' }}>
                {current.role}
              </span>
            </div>
            <p className="cw-lead" style={{ marginTop: 10, fontSize: 14 }}>
              {current.detail}
            </p>

            <div className="cw-worldmap-pills" role="tablist" aria-label="Jump to Nocturne destination info">
              {WORLD_NODES.map((node) => (
                <button
                  key={node.id}
                  type="button"
                  role="tab"
                  aria-selected={node.id === selectedId}
                  onClick={() => setSelectedId(node.id)}
                  className={`cw-btn-mini${node.id === selectedId ? ' cw-btn-mini--live' : ''}`}
                >
                  <AstralStarIcon size={9} color={node.accent} />
                  <span>{node.name}</span>
                </button>
              ))}
            </div>

            <div style={{ marginTop: 18 }}>
              {current.href === '/chess' ? (
                <a href="#interactive-chess-lab" className="cw-btn-primary" style={{ padding: '9px 16px', fontSize: 13 }}>
                  Explore Interactive Board Lab ↓
                </a>
              ) : (
                <Link href={current.href} className="cw-btn-primary" style={{ padding: '9px 16px', fontSize: 13 }}>
                  {current.cta}
                </Link>
              )}
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
