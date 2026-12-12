// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { HarnessDetailClient } from '@/components/rankings/HarnessDetailClient';
import { rankingHarnessFactory } from '@/rankings/harnesses';
import '../../rankings/rankings.css';
import '../../rankings/rankings-shell.css';
import '../../rankings/tokenomics-market.css';

export function generateStaticParams() {
  return rankingHarnessFactory.catalogGuides().map((h) => ({ id: h.id }));
}

export async function generateMetadata({
  params,
}: {
  params: Promise<{ id: string }>;
}): Promise<Metadata> {
  const { id } = await params;
  const guide = rankingHarnessFactory.getGuide(id);
  return {
    title: `${guide.displayName} Tokenomics, Providers & Models — MEOW/ACC`,
    description: `Live provider routing breakdown, (Provider × Model) token matrix, Verified Token Cap, KV-cache hit rate, and MCP sync setup for ${guide.displayName}.`,
    alternates: { canonical: `/harnesses/${guide.id}` },
  };
}

export default async function HarnessDetailPage({
  params,
}: {
  params: Promise<{ id: string }>;
}) {
  const { id } = await params;
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <HarnessDetailClient harnessId={id} />
      <StudioFooter />
    </>
  );
}
