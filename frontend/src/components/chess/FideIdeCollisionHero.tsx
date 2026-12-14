// [LAYER: UI]
'use client';

import { useState } from 'react';
import Link from 'next/link';
import { CHESS_CHARACTER_ROSTER, type ChessCharacterId } from '@/chess/schemas/characters';
import { AstralStarIcon, CrownEmblem, RarityStars, ShieldCheckIcon } from './ChessEmblems';

type ConvergenceView = 'collision' | 'ide' | 'fide';

const IDE_PILLARS: ReadonlyArray<{ token: string; label: string; detail: string }> = [
  { token: 'edit', label: 'Editors & Diffs', detail: 'Multi-file editing, fuzzy patching, and reviewable unified diffs.' },
  { token: 'agent', label: 'Autonomous Agents', detail: 'HEAV3NS-MICRO multi-provider orchestration with scoped tool governance.' },
  { token: 'test', label: 'Builds & Tests', detail: 'Cargo, Swift, and TypeScript verification loops in isolated workspaces.' },
  { token: 'ship', label: 'Edge Deployments', detail: 'Cloudflare Workers, D1 ledgers, and deterministic release pipelines.' },
];

const FIDE_PILLARS: ReadonlyArray<{ token: '1+0' | 'ELO' | 'PGN' | 'FIDE'; label: string; detail: string }> = [
  { token: '1+0', label: 'Seven Clocks', detail: 'Bullet (1+0, 2+1), Blitz (3+0, 3+2, 5+0), and Rapid (10+0, 15+10).' },
  { token: 'ELO', label: 'Pooled Glicko-2', detail: 'Independent Mark Glickman ratings, RD uncertainty, and league crests.' },
  { token: 'FIDE', label: 'Server Authority', detail: 'FIDE Art. 6.9 timeout material rules, Art. 9.2.2 en passant, 120ms lag grace.' },
  { token: 'PGN', label: 'Lasting Archives', detail: 'Every finished game sealed in Cloudflare D1 with 1-click signed PGN export.' },
];

export function FideIdeCollisionHero({
  featuredId,
  onSelectFeatured,
}: {
  featuredId: ChessCharacterId;
  onSelectFeatured: (id: ChessCharacterId) => void;
}) {
  const [hasF, setHasF] = useState(true);
  const [worldView, setWorldView] = useState<ConvergenceView>('collision');

  const featured =
    CHESS_CHARACTER_ROSTER.find((c) => c.id === featuredId) ?? CHESS_CHARACTER_ROSTER[0];

  return (
    <>
      {/* ACT I — THE MISSING LETTER */}
      <section
        className={`cw-hero ${hasF ? 'cw-hero--collision' : 'cw-hero--plain-ide'}`}
        style={
          {
            '--cw-char-accent': featured.accentColor,
            '--cw-char-glow': featured.glowRgba,
          } as React.CSSProperties
        }
      >
        <div className="cw-shell cw-hero__grid">
          <div>
            <div className="cw-wordmark-stage" aria-live="polite">
              <div className="cw-wordmark-lockup">
                <span
                  className={`cw-wordmark-f${hasF ? ' cw-wordmark-f--active' : ' cw-wordmark-f--absent'}`}
                  aria-hidden={!hasF}
                >
                  F
                </span>
                <span className="cw-wordmark-ide">IDE</span>
                <span className="cw-wordmark-eq cw-mono">
                  {hasF ? '× IDE' : 'missing one letter'}
                </span>
              </div>

              <button
                type="button"
                onClick={() => setHasF((prev) => !prev)}
                className={`cw-f-toggle${hasF ? ' cw-f-toggle--engaged' : ''}`}
                aria-pressed={hasF}
              >
                <AstralStarIcon size={12} color={hasF ? '#141022' : '#e8c987'} />
                <span>{hasF ? 'Remove the F (Plain IDE)' : 'Add the F (Summon FIDE)'}</span>
              </button>
            </div>

            <h1 className="cw-h1" style={{ marginTop: 18 }}>
              {hasF
                ? 'The FIDE Operating Inside the IDE.'
                : 'An Ordinary IDE — Missing One Crucial Letter.'}
            </h1>

            <p className="cw-lead">
              {hasF
                ? 'We added an F to an IDE, and the International Chess Federation moved into the Nocturne Parlor. Server-authoritative FIDE chess, Mark Glickman Glicko-2 pools, and six Nekomimi Atelier strategists — colliding live with your engineering workspace.'
                : 'Without the F, it is just editors, diffs, tests, and deployments. Click "Add the F" above to watch the Nocturne Parlor materialize directly inside MEOW/ACC.'}
            </p>

            <div className="cw-actions">
              <Link href="/chess/leaderboard" className="cw-btn-primary">
                <CrownEmblem size={15} color="#141022" />
                <span>Enter Hall of Ranks</span>
              </Link>
              <a href="#interactive-chess-lab" className="cw-btn-secondary">
                <AstralStarIcon size={12} color="#e8c987" />
                <span>Try Interactive Board</span>
              </a>
              <Link href="/chess/characters" className="cw-btn-secondary">
                <span>Meet the Order of Six</span>
              </Link>
            </div>
          </div>

          <div className="cw-stage" aria-live="polite">
            {!hasF ? (
              <div className="cw-plain-ide-card">
                <div className="cw-plain-ide-card__bar cw-mono">
                  <span>meowacc-workspace — cargo test</span>
                  <span style={{ color: '#34d399' }}>294 passed</span>
                </div>
                <pre className="cw-plain-ide-card__code cw-mono">
{`$ git status --short
 M src/core/chess/coordinator.rs
 M src/domain/chess/glicko2.rs
$ cargo test --quiet
test result: ok. 37 passed; 0 failed
// Wait... something is missing.
// Press "Add the F" or ⇧⌘J inside MEOW/ACC.`}
                </pre>
                <div style={{ padding: '12px 16px', display: 'flex', justifyContent: 'space-between', alignItems: 'center', borderTop: '1px solid rgba(196, 181, 253, 0.14)' }}>
                  <span style={{ fontSize: 12.5, color: '#8e86ab' }}>
                    Plain IDE Mode · 0 chessboards summoned
                  </span>
                  <button
                    type="button"
                    onClick={() => setHasF(true)}
                    className="cw-btn-primary"
                    style={{ padding: '7px 14px', fontSize: 12.5 }}
                  >
                    + Add F
                  </button>
                </div>
              </div>
            ) : (
              <>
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
                        onClick={() => onSelectFeatured(char.id)}
                        className={`cw-thumb-btn${isSelected ? ' cw-thumb-btn--active' : ''}`}
                      >
                        <img src={char.portraitPath} alt={char.name} width={44} height={44} />
                        <span>{char.name}</span>
                      </button>
                    );
                  })}
                </div>
              </>
            )}
          </div>
        </div>
      </section>

      {/* ACT II — TWO WORLDS, ONE ARENA */}
      <section className="cw-section">
        <div className="cw-shell">
          <div className="cw-heading-row">
            <div>
              <h2 className="cw-h2">Two Worlds, One Arena</h2>
              <p className="cw-lead" style={{ marginTop: 6 }}>
                Neither software engineering nor competitive chess is a guest tab here. One native
                macOS shortcut (<kbd className="cw-kbd">⇧⌘J</kbd>) bridges your coding workspace
                directly into the Nocturne Parlor — sharing your account, identity, and edge ledger.
              </p>
            </div>
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }} role="tablist" aria-label="Compare IDE and FIDE worlds">
              {(
                [
                  { id: 'collision', label: 'FIDE × IDE Convergence' },
                  { id: 'ide', label: 'The IDE Half' },
                  { id: 'fide', label: 'The FIDE Half' },
                ] as const
              ).map((mode) => (
                <button
                  key={mode.id}
                  type="button"
                  role="tab"
                  aria-selected={worldView === mode.id}
                  onClick={() => setWorldView(mode.id)}
                  className={`cw-btn-mini${worldView === mode.id ? ' cw-btn-mini--live' : ''}`}
                >
                  {mode.label}
                </button>
              ))}
            </div>
          </div>

          <div className="cw-collision-grid">
            {(worldView === 'collision' || worldView === 'ide') && (
              <div className="cw-astral-panel" style={{ padding: 22 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 14 }}>
                  <h3 className="cw-h3" style={{ color: '#60a5fa' }}>The IDE — Engineering Execution</h3>
                  <span className="cw-mono" style={{ fontSize: 11.5, color: '#8e86ab' }}>MEOW/ACC · HEAV3NS-MICRO</span>
                </div>
                <div className="cw-pillar-list">
                  {IDE_PILLARS.map((item) => (
                    <div key={item.token} className="cw-pillar-row">
                      <span className="cw-pillar-tag cw-mono" style={{ color: '#60a5fa', borderColor: 'rgba(96, 165, 250, 0.35)' }}>
                        {item.token}
                      </span>
                      <div>
                        <div style={{ fontWeight: 700, fontSize: 13.5, color: '#f6f2ff' }}>{item.label}</div>
                        <div style={{ fontSize: 12.5, color: '#c5bedb', marginTop: 2, lineHeight: 1.48 }}>{item.detail}</div>
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {(worldView === 'collision' || worldView === 'fide') && (
              <div className="cw-astral-panel cw-astral-panel--gold" style={{ padding: 22 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 14 }}>
                  <h3 className="cw-h3" style={{ color: '#e8c987' }}>The FIDE — Competitive Parlor</h3>
                  <span className="cw-mono" style={{ fontSize: 11.5, color: '#e8c987' }}>meowacc.chess/v1</span>
                </div>
                <div className="cw-pillar-list">
                  {FIDE_PILLARS.map((item) => (
                    <div key={item.token} className="cw-pillar-row">
                      <span className="cw-pillar-tag cw-mono" style={{ color: '#e8c987', borderColor: 'rgba(232, 201, 135, 0.35)' }}>
                        {item.token}
                      </span>
                      <div>
                        <div style={{ fontWeight: 700, fontSize: 13.5, color: '#f6f2ff' }}>{item.label}</div>
                        <div style={{ fontSize: 12.5, color: '#c5bedb', marginTop: 2, lineHeight: 1.48 }}>{item.detail}</div>
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>

          <div className="cw-truth-bar">
            <ShieldCheckIcon size={15} color="#34d399" />
            <span>
              <strong>Engineering clarity:</strong> Your Glicko-2 rating measures competitive chess
              performance across Bullet, Blitz, and Rapid — never your coding ability. Both worlds
              share one MEOW/ACC account, native session, and Cloudflare D1 ledger, while keeping
              engineering metrics and chess ELO strictly separate.
            </span>
          </div>
        </div>
      </section>
    </>
  );
}
