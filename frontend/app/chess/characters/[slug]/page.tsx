// [LAYER: UI]
import type { Metadata } from 'next';
import { notFound } from 'next/navigation';
import {
  ChessCharacterDossierView,
  buildCharacterPageMetadata,
  buildCharacterStaticParams,
  resolveCharacterBySlug,
} from '../characterRouteDeps';

export function generateStaticParams() {
  return buildCharacterStaticParams();
}

export async function generateMetadata({
  params,
}: {
  params: Promise<{ slug: string }>;
}): Promise<Metadata> {
  const { slug } = await params;
  return buildCharacterPageMetadata(slug);
}

export default async function ChessCharacterDetailPage({
  params,
}: {
  params: Promise<{ slug: string }>;
}) {
  const { slug } = await params;
  const character = resolveCharacterBySlug(slug);
  if (!character) {
    notFound();
  }
  return <ChessCharacterDossierView character={character} />;
}
