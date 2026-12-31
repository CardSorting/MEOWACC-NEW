// [LAYER: UI]
import type { Metadata } from 'next';
import {
  StudioPageFrame,
  buildCatalogEntityMetadata,
  buildCatalogIdParams,
} from '../../../src/components/studio/StudioPageFrame';
import { HarnessDetailClient } from '../../../src/components/rankings/HarnessDetailClient';
import { rankingHarnessFactory } from '../../../src/rankings/harnesses';
import '../../rankings/rankings.css';
import '../../rankings/rankings-shell.css';
import '../../rankings/tokenomics-market.css';

export function generateStaticParams() {
  return buildCatalogIdParams(rankingHarnessFactory.catalogGuides());
}

export function generateMetadata({
  params,
}: {
  params: Promise<{ id: string }>;
}): Promise<Metadata> {
  return buildCatalogEntityMetadata(
    params,
    rankingHarnessFactory.getGuide.bind(rankingHarnessFactory),
    (g) => ({
      title: `${g.displayName} Tokenomics, Providers & Models — MEOW/ACC`,
      description: `Live provider routing breakdown, (Provider × Model) token matrix, Verified Token Cap, KV-cache hit rate, and MCP sync setup for ${g.displayName}.`,
      alternates: { canonical: `/harnesses/${g.id}` },
    }),
  );
}

export default async function HarnessDetailPage({
  params,
}: {
  params: Promise<{ id: string }>;
}) {
  return (
    <StudioPageFrame current="rankings">
      <HarnessDetailClient harnessId={(await params).id} />
    </StudioPageFrame>
  );
}
