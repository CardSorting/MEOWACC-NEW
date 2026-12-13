// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { ProviderDetailClient } from '@/components/rankings/ProviderDetailClient';
import { rankingProviderFactory } from '@/rankings/factory';
import '../../rankings/rankings.css';
import '../../rankings/tokenomics-market.css';
import '../../creditwatch/creditwatch.css';

export function generateStaticParams() {
  return rankingProviderFactory.catalogGuides().map((g) => ({ id: g.id }));
}

export async function generateMetadata({
  params,
}: {
  params: Promise<{ id: string }>;
}): Promise<Metadata> {
  const { id } = await params;
  const guide = rankingProviderFactory.getGuide(id);
  return {
    title: `${guide.displayName} — AI Provider Exchange & Telemetry | MEOW/ACC`,
    description: `Live HEAV3NS-MICRO verified ship rates, KV-cache reuse, wall-clock latency, and catalog models for ${guide.displayName} (${guide.billingHint}).`,
    alternates: { canonical: `/providers/${guide.id}` },
  };
}

export default async function ProviderDetailPage({
  params,
}: {
  params: Promise<{ id: string }>;
}) {
  const { id } = await params;
  return (
    <>
      <StudioHeader tone="blush" current="providers" />
      <ProviderDetailClient providerId={id} />
      <StudioFooter />
    </>
  );
}
