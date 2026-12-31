// [LAYER: UI]
import Link from 'next/link';
import {
  CHESS_CHARACTER_ROSTER,
  type ChessCharacterDossier,
} from '../../chess/schemas/characters';
import { RarityStars } from './ChessEmblems';
import { ChessWorldShell } from './ChessWorldShell';

export function ChessCharacterDossierView({
  character,
}: {
  character: ChessCharacterDossier;
}) {
  const idx = CHESS_CHARACTER_ROSTER.findIndex((c) => c.id === character.id);
  const prevChar =
    CHESS_CHARACTER_ROSTER[(idx - 1 + CHESS_CHARACTER_ROSTER.length) % CHESS_CHARACTER_ROSTER.length];
  const nextChar = CHESS_CHARACTER_ROSTER[(idx + 1) % CHESS_CHARACTER_ROSTER.length];

  const depthPct = Math.round((character.engineSpec.searchDepth / 3) * 100);
  const nodePct = Math.round((character.engineSpec.maxNodes / 48_000) * 100);
  const aggPct = Math.round((character.engineSpec.aggressionBonus / 14) * 100);
  const posPct = Math.round((character.engineSpec.positionalBonus / 14) * 100);

  return (
    <ChessWorldShell active="characters">
      <section
        className="cw-hero"
        style={
          {
            '--cw-char-accent': character.accentColor,
            '--cw-char-glow': character.glowRgba,
          } as React.CSSProperties
        }
      >
        <div className="cw-shell">
          <div style={{ paddingTop: 22 }}>
            <Link href="/chess/characters" className="cw-btn-mini">
              ← Back to Order of Six
            </Link>
          </div>

          <div className="cw-dossier-hero">
            <div className="cw-dossier-portrait">
              <img
                src={character.portraitPath}
                alt={`${character.name} — ${character.styleTitle} holding ${character.pieceAffinity}`}
                width={512}
                height={512}
              />
              <div className="cw-stage__piece-badge" style={{ width: 52, height: 52, right: 14, bottom: 14 }}>
                <img
                  src={character.pieceSpritePath}
                  alt={character.pieceAffinity}
                  width={36}
                  height={36}
                />
              </div>
            </div>

            <div>
              <div style={{ display: 'flex', alignItems: 'center', gap: 12, flexWrap: 'wrap' }}>
                <h1 className="cw-h1">{character.name}</h1>
                <RarityStars count={character.rarity} color={character.accentColor} />
              </div>
              <div style={{ marginTop: 6, fontSize: 14, color: '#e8c987', letterSpacing: '0.04em' }}>
                {character.jpTitle} · {character.elementName}
              </div>
              <div style={{ marginTop: 6, fontSize: 16, fontWeight: 700, color: character.accentColor }}>
                Tier {character.engineSpec.tierNumber} · {character.styleTitle} · {character.pieceAffinity} Affinity
              </div>
              <p className="cw-lead">{character.personalitySummary}</p>
              <p className="cw-lead" style={{ marginTop: 10, fontSize: 14.5 }}>
                {character.tacticalDoctrine}
              </p>

              <div className="cw-actions">
                <Link href="/code" className="cw-btn-primary">
                  Challenge {character.name} in Native App
                </Link>
                <Link href="/chess/leaderboard" className="cw-btn-secondary">
                  Enter Online Hall of Ranks
                </Link>
              </div>
            </div>
          </div>
        </div>
      </section>

      <section className="cw-section">
        <div className="cw-shell cw-dossier-grid">
          <div className="cw-astral-panel" style={{ padding: 22 }}>
            <h2 className="cw-h2" style={{ fontSize: '1.25rem', marginBottom: 16 }}>
              Verified Engine Search Parameters
            </h2>
            <div className="cw-attr-list">
              <div>
                <div className="cw-attr-row__top">
                  <span>Search Depth</span>
                  <span className="cw-mono" style={{ color: character.accentColor }}>
                    Depth {character.engineSpec.searchDepth}
                    {character.engineSpec.quiescence ? ' + Quiescence' : ''}
                  </span>
                </div>
                <div className="cw-attr-track">
                  <div className="cw-attr-fill" style={{ width: `${depthPct}%`, background: character.accentColor }} />
                </div>
              </div>
              <div>
                <div className="cw-attr-row__top">
                  <span>Node Budget</span>
                  <span className="cw-mono" style={{ color: character.accentColor }}>
                    {character.engineSpec.maxNodes.toLocaleString()} nodes
                  </span>
                </div>
                <div className="cw-attr-track">
                  <div className="cw-attr-fill" style={{ width: `${nodePct}%`, background: character.accentColor }} />
                </div>
              </div>
              <div>
                <div className="cw-attr-row__top">
                  <span>Aggression Bias</span>
                  <span className="cw-mono" style={{ color: '#fb923c' }}>
                    +{character.engineSpec.aggressionBonus}
                  </span>
                </div>
                <div className="cw-attr-track">
                  <div className="cw-attr-fill" style={{ width: `${Math.max(8, aggPct)}%`, background: '#fb923c' }} />
                </div>
              </div>
              <div>
                <div className="cw-attr-row__top">
                  <span>Positional Bias</span>
                  <span className="cw-mono" style={{ color: '#60a5fa' }}>
                    +{character.engineSpec.positionalBonus}
                  </span>
                </div>
                <div className="cw-attr-track">
                  <div className="cw-attr-fill" style={{ width: `${Math.max(8, posPct)}%`, background: '#60a5fa' }} />
                </div>
              </div>
              <div style={{ display: 'flex', justifyContent: 'space-between', paddingTop: 10, borderTop: '1px solid rgba(196, 181, 253, 0.12)', fontSize: 13 }}>
                <span style={{ color: '#8e86ab' }}>Move Exploration Variance</span>
                <span className="cw-mono" style={{ color: '#f6f2ff' }}>
                  ±{character.engineSpec.randomnessBandCp} cp
                </span>
              </div>
              <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 13 }}>
                <span style={{ color: '#8e86ab' }}>Illustrative Offline Benchmark</span>
                <span className="cw-mono" style={{ color: '#e8c987' }}>
                  ~{character.engineSpec.estimatedOfflineStrength} (Non-FIDE)
                </span>
              </div>
            </div>
          </div>

          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <div className="cw-astral-panel" style={{ padding: 22 }}>
              <h2 className="cw-h2" style={{ fontSize: '1.25rem', marginBottom: 12 }}>
                Voice Lines &amp; Signature Repertoire
              </h2>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 10, fontSize: 13.5, color: '#c5bedb' }}>
                <div>
                  <span className="cw-mono" style={{ fontSize: 11, color: '#e8c987' }}>OPENING QUIP</span>
                  <div style={{ fontStyle: 'italic', color: '#f6f2ff', marginTop: 2 }}>
                    &ldquo;{character.openingQuip}&rdquo;
                  </div>
                </div>
                <div>
                  <span className="cw-mono" style={{ fontSize: 11, color: '#e8c987' }}>ATELIER GREETING</span>
                  <div style={{ fontStyle: 'italic', marginTop: 2 }}>
                    &ldquo;{character.welcomeLine}&rdquo;
                  </div>
                </div>
                <div>
                  <span className="cw-mono" style={{ fontSize: 11, color: '#e8c987' }}>SIGNATURE OPENINGS</span>
                  <div style={{ marginTop: 4, display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                    {character.signatureOpenings.map((op) => (
                      <span
                        key={op}
                        style={{
                          padding: '4px 10px',
                          borderRadius: 999,
                          background: 'rgba(232, 201, 135, 0.10)',
                          border: '1px solid rgba(232, 201, 135, 0.24)',
                          color: '#f6f2ff',
                          fontSize: 12,
                        }}
                      >
                        {op}
                      </span>
                    ))}
                  </div>
                </div>
              </div>
            </div>

            <div className="cw-astral-panel" style={{ padding: 22 }}>
              <h2 className="cw-h2" style={{ fontSize: '1.25rem', marginBottom: 12 }}>
                Atelier Outfit &amp; Relic Sheet
              </h2>
              <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, minmax(0, 1fr))', gap: 10, fontSize: 13, color: '#c5bedb' }}>
                <div><strong style={{ color: '#f6f2ff' }}>Hairstyle:</strong><br />{character.wardrobe.hairstyle}</div>
                <div><strong style={{ color: '#f6f2ff' }}>Ear Accessory:</strong><br />{character.wardrobe.earAccessory}</div>
                <div><strong style={{ color: '#f6f2ff' }}>Collection:</strong><br />{character.wardrobe.outfitCollection}</div>
                <div><strong style={{ color: '#f6f2ff' }}>Desk Relic:</strong><br />{character.wardrobe.deskRelic}</div>
              </div>
              <p style={{ margin: '12px 0 0', fontSize: 12.5, color: '#8e86ab' }}>
                {character.wardrobe.outfitNote}
              </p>
            </div>
          </div>
        </div>

        <div
          className="cw-shell"
          style={{
            marginTop: 32,
            display: 'flex',
            justifyContent: 'space-between',
            gap: 12,
            flexWrap: 'wrap',
          }}
        >
          <Link href={`/chess/characters/${prevChar.id}`} className="cw-btn-secondary">
            ← {prevChar.name} ({prevChar.pieceAffinity})
          </Link>
          <Link href={`/chess/characters/${nextChar.id}`} className="cw-btn-secondary">
            {nextChar.name} ({nextChar.pieceAffinity}) →
          </Link>
        </div>
      </section>
    </ChessWorldShell>
  );
}
