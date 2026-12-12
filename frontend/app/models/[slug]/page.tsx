// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { ModelAssetDetailClient } from '@/components/rankings/ModelAssetDetailClient';
import {
  findCatalogModelBySlug,
  listCanonicalCatalogModels,
} from '@/rankings/marketCatalog';
import '../../rankings/rankings.css';
import '../../rankings/rankings-shell.css';
import '../../rankings/tokenomics-market.css';

export function generateStaticParams() {
  return listCanonicalCatalogModels().map((m) => ({ slug: m.slug }));
}

export async function generateMetadata({
  params,
}: {
  params: Promise<{ slug: string }>;
}): Promise<Metadata> {
  const { slug } = await params;
  const info = findCatalogModelBySlug(slug);
  const title = info?.label ?? slug;
  return {
    title: `${title} — Tokenomics, Cross-Provider Markets & Velocity | MEOW/ACC`,
    description: `Live HEAV3NS-MICRO Verified Token Cap, KV-cache supply reuse, unit ship cost, and cross-provider latency spread for ${title}.`,
    alternates: { canonical: `/models/${slug}` },
  };
}

export default async function ModelAssetDetailPage({
  params,
}: {
  params: Promise<{ slug: string }>;
}) {
  const { slug } = await params;
  const info = findCatalogModelBySlug(slug);
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <ModelAssetDetailClient slug={slug} catalogFallback={info} />
      <StudioFooter />
    </>
  );
}
