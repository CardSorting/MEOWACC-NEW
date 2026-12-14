// [LAYER: UI]
import type { Metadata } from 'next';
import { notFound } from 'next/navigation';
import {
  CHESS_CHARACTER_SLUGS,
  getCharacterBySlug,
} from '@/chess/schemas/characters';
import { ChessCharacterDossierView } from '@/components/chess/ChessCharacterDossierView';

export function generateStaticParams() {
  return CHESS_CHARACTER_SLUGS.map((slug) => ({ slug }));
}

export async function generateMetadata({
  params,
}: {
  params: Promise<{ slug: string }>;
}): Promise<Metadata> {
  const { slug } = await params;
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

export default async function ChessCharacterDetailPage({
  params,
}: {
  params: Promise<{ slug: string }>;
}) {
  const { slug } = await params;
  const character = getCharacterBySlug(slug);
  if (!character) {
    notFound();
  }
  return <ChessCharacterDossierView character={character} />;
}
