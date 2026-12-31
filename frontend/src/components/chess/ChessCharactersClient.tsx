// [LAYER: UI]
'use client';

import { useState } from 'react';
import Link from 'next/link';
import { CHESS_CHARACTER_ROSTER, type ChessCharacterId } from '../../chess/schemas/characters';
import { RarityStars } from './ChessEmblems';
import { ChessWorldShell } from './ChessWorldShell';

export function ChessCharactersClient() {
  const [activeId, setActiveId] = useState<ChessCharacterId>('kuroha');
  const current =
    CHESS_CHARACTER_ROSTER.find((c) => c.id === activeId) ?? CHESS_CHARACTER_ROSTER[0];

  const depthPct = Math.round((current.engineSpec.searchDepth / 3) * 100);
  const nodePct = Math.round((current.engineSpec.maxNodes / 48_000) * 100);
  const aggPct = Math.round((current.engineSpec.aggressionBonus / 14) * 100);
  const posPct = Math.round((current.engineSpec.positionalBonus / 14) * 100);

  return (
    <ChessWorldShell active="characters">
      <section
        className="cw-hero cw-hero--splash"
        style={
          {
            '--cw-char-accent': current.accentColor,
            '--cw-char-glow': current.glowRgba,
          } as React.CSSProperties
        }
      >
        <div className="cw-shell">
          <div className="cw-dossier-hero">
            <div className="cw-dossier-portrait">
              <img
                src={current.portraitPath}
                alt={`${current.name} — ${current.styleTitle}`}
                width={512}
                height={512}
              />
              <div className="cw-stage__piece-badge" style={{ width: 48, height: 48, right: 12, bottom: 12 }}>
                <img
                  src={current.pieceSpritePath}
                  alt={current.pieceAffinity}
                  width={34}
                  height={34}
                />
              </div>
            </div>

            <div>
              <div style={{ display: 'flex', alignItems: 'center', gap: 12, flexWrap: 'wrap' }}>
                <h1 className="cw-h1" style={{ fontSize: 'clamp(2rem, 3.6vw, 3rem)' }}>
                  {current.name}
                </h1>
                <RarityStars count={current.rarity} color={current.accentColor} />
              </div>
              <div style={{ marginTop: 6, fontSize: 13.5, color: '#e8c987', letterSpacing: '0.04em' }}>
                {current.jpTitle} · {current.elementName}
              </div>
              <div style={{ marginTop: 6, fontSize: 15, fontWeight: 700, color: current.accentColor }}>
                Tier {current.engineSpec.tierNumber} · {current.styleTitle} · {current.pieceAffinity} Emblem
              </div>
              <p className="cw-lead" style={{ marginTop: 14 }}>
                {current.personalitySummary}
              </p>
              <blockquote
                style={{
                  margin: '16px 0 0',
                  padding: '12px 16px',
                  borderRadius: 12,
                  background: 'rgba(14, 12, 27, 0.86)',
                  border: '1px solid rgba(232, 201, 135, 0.24)',
                  color: '#f6f2ff',
                  fontStyle: 'italic',
                  fontSize: 14,
                }}
              >
                &ldquo;{current.openingQuip}&rdquo;
              </blockquote>

              <div className="cw-dossier-grid" style={{ marginTop: 22 }}>
                <div className="cw-astral-panel" style={{ padding: 16 }}>
                  <h2 className="cw-h3" style={{ marginBottom: 12 }}>Offline Search Profile</h2>
                  <div className="cw-attr-list">
                    <div>
                      <div className="cw-attr-row__top">
                        <span>Search Horizon</span>
                        <span className="cw-mono" style={{ color: current.accentColor }}>
                          Depth {current.engineSpec.searchDepth}{current.engineSpec.quiescence ? ' + Q-Search' : ''}
                        </span>
                      </div>
                      <div className="cw-attr-track">
                        <div className="cw-attr-fill" style={{ width: `${depthPct}%`, background: current.accentColor }} />
                      </div>
                    </div>
                    <div>
                      <div className="cw-attr-row__top">
                        <span>Node Cap</span>
                        <span className="cw-mono" style={{ color: current.accentColor }}>
                          {(current.engineSpec.maxNodes / 1000).toFixed(1)}k nodes
                        </span>
                      </div>
                      <div className="cw-attr-track">
                        <div className="cw-attr-fill" style={{ width: `${nodePct}%`, background: current.accentColor }} />
                      </div>
                    </div>
                    <div>
                      <div className="cw-attr-row__top">
                        <span>Aggression Weight</span>
                        <span className="cw-mono" style={{ color: '#fb923c' }}>+{current.engineSpec.aggressionBonus}</span>
                      </div>
                      <div className="cw-attr-track">
                        <div className="cw-attr-fill" style={{ width: `${Math.max(8, aggPct)}%`, background: '#fb923c' }} />
                      </div>
                    </div>
                    <div>
                      <div className="cw-attr-row__top">
                        <span>Positional Weight</span>
                        <span className="cw-mono" style={{ color: '#60a5fa' }}>+{current.engineSpec.positionalBonus}</span>
                      </div>
                      <div className="cw-attr-track">
                        <div className="cw-attr-fill" style={{ width: `${Math.max(8, posPct)}%`, background: '#60a5fa' }} />
                      </div>
                    </div>
                  </div>
                </div>

                <div className="cw-astral-panel" style={{ padding: 16 }}>
                  <h2 className="cw-h3" style={{ marginBottom: 10 }}>Atelier Wardrobe &amp; Lines</h2>
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 6, fontSize: 13, color: '#c5bedb' }}>
                    <div><strong style={{ color: '#f6f2ff' }}>Hairstyle:</strong> {current.wardrobe.hairstyle}</div>
                    <div><strong style={{ color: '#f6f2ff' }}>Accessory:</strong> {current.wardrobe.earAccessory}</div>
                    <div><strong style={{ color: '#f6f2ff' }}>Outfit:</strong> {current.wardrobe.outfitCollection}</div>
                    <div><strong style={{ color: '#f6f2ff' }}>Desk Relic:</strong> {current.wardrobe.deskRelic}</div>
                    <div style={{ marginTop: 6 }}>
                      <strong style={{ color: '#e8c987' }}>Signature Openings:</strong>{' '}
                      {current.signatureOpenings.join(' · ')}
                    </div>
                  </div>
                  <div style={{ marginTop: 14 }}>
                    <Link href={`/chess/characters/${current.id}`} className="cw-btn-primary" style={{ padding: '9px 16px', fontSize: 13 }}>
                      Open Full {current.name} Dossier →
                    </Link>
                  </div>
                </div>
              </div>
            </div>
          </div>

          <div
            className="cw-stage__selector"
            style={{ marginTop: 0, paddingBottom: 28, borderTop: 'none' }}
            role="tablist"
            aria-label="Switch Nekomimi strategist"
          >
            {CHESS_CHARACTER_ROSTER.map((char) => {
              const isSelected = char.id === current.id;
              return (
                <button
                  key={char.id}
                  type="button"
                  role="tab"
                  aria-selected={isSelected}
                  onClick={() => setActiveId(char.id)}
                  className={`cw-thumb-btn${isSelected ? ' cw-thumb-btn--active' : ''}`}
                >
                  <img src={char.portraitPath} alt={char.name} width={52} height={52} style={{ width: 52, height: 52 }} />
                  <span>{char.name} · {char.pieceAffinity}</span>
                </button>
              );
            })}
          </div>
        </div>
      </section>

      <section className="cw-section">
        <div className="cw-shell">
          <div className="cw-heading-row">
            <h2 className="cw-h2">Complete Order of Six Directory</h2>
            <span className="cw-mono" style={{ fontSize: 12, color: '#8e86ab' }}>
              All 6 companions unlocked by default — zero gacha paywalls
            </span>
          </div>
          <div className="cw-roster-grid">
            {CHESS_CHARACTER_ROSTER.map((char) => (
              <Link key={char.id} href={`/chess/characters/${char.id}`} className="cw-char-tile">
                <img src={char.portraitPath} alt={char.name} className="cw-char-tile__img" width={96} height={96} />
                <div>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                    <span className="cw-h3">{char.name}</span>
                    <RarityStars count={char.rarity} color={char.accentColor} />
                  </div>
                  <div style={{ fontSize: 12.5, fontWeight: 700, color: char.accentColor, marginTop: 2 }}>
                    {char.pieceAffinity} · {char.styleTitle}
                  </div>
                  <p style={{ margin: '6px 0 0', fontSize: 12, color: '#8e86ab', lineHeight: 1.45 }}>
                    {char.tacticalDoctrine.slice(0, 88)}…
                  </p>
                </div>
              </Link>
            ))}
          </div>
        </div>
      </section>
    </ChessWorldShell>
  );
}
