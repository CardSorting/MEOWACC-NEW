// [LAYER: UI]
import type { Metadata } from 'next';
import {
  CHESS_CHARACTER_SLUGS,
  getCharacterBySlug,
} from '../../../src/chess/schemas/characters';
import { ChessCharacterDossierView } from '../../../src/components/chess/ChessCharacterDossierView';

export { ChessCharacterDossierView };

export function buildCharacterStaticParams(): Array<{ slug: string }> {
  return CHESS_CHARACTER_SLUGS.map((slug) => ({ slug }));
}

export function resolveCharacterBySlug(slug: string) {
  return getCharacterBySlug(slug);
}

export function buildCharacterPageMetadata(slug: string): Metadata {
  const character = getCharacterBySlug(slug);
  if (!character) {
    return { title: 'Strategist Not Found — MEOW/ACC Chess' };
  }
  return {
    title: `${character.name} (${character.pieceAffinity}) — ${character.styleTitle} | MEOW/ACC Chess`,
    description: `${character.personalitySummary} Tier ${character.engineSpec.tierNumber} Atelier Strategist with depth-${character.engineSpec.searchDepth} search (${character.engineSpec.maxNodes / 1000}k nodes).`,
    alternates: { canonical: `/chess/characters/${character.id}` },
  };
}
