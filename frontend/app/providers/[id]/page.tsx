// [LAYER: UI]
import type { Metadata } from 'next';
import {
  StudioPageFrame,
  buildCatalogIdParams,
} from '../../../src/components/studio/StudioPageFrame';
import { ProviderDetailClient } from '../../../src/components/rankings/ProviderDetailClient';
import { rankingProviderFactory } from '../../../src/rankings/factory';
import '../../rankings/rankings.css';
import '../../rankings/tokenomics-market.css';
import '../../creditwatch/creditwatch.css';

export function generateStaticParams() {
  return buildCatalogIdParams(rankingProviderFactory.catalogGuides());
}

export async function generateMetadata({
  params,
}: {
  params: Promise<{ id: string }>;
}): Promise<Metadata> {
  const { id } = await params;
  const g = rankingProviderFactory.getGuide(id);
  return {
    title: `${g.displayName} — AI Provider Exchange & Telemetry | MEOW/ACC`,
    description: `Live HEAV3NS-MICRO verified ship rates, KV-cache reuse, wall-clock latency, and catalog models for ${g.displayName} (${g.billingHint}).`,
    alternates: { canonical: `/providers/${g.id}` },
  };
}

export default async function ProviderDetailPage({
  params,
}: {
  params: Promise<{ id: string }>;
}) {
  const { id } = await params;
  return (
    <StudioPageFrame current="providers">
      <ProviderDetailClient providerId={id} />
    </StudioPageFrame>
  );
}
