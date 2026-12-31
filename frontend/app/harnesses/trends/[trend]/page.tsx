// [LAYER: UI]
import type { Metadata } from 'next';
import { notFound } from 'next/navigation';
import {
  HarnessTrendViewClient,
  StudioPageFrame,
  buildTrendPageMetadata,
  buildTrendStaticParams,
  isHarnessTrendSlug,
} from '../trendRouteDeps';
import '../../../rankings/rankings.css';
import '../../../rankings/tokenomics-market.css';
import '../../../rankings/harness-trends.css';

export function generateStaticParams() {
  return buildTrendStaticParams();
}

export async function generateMetadata({
  params,
}: {
  params: Promise<{ trend: string }>;
}): Promise<Metadata> {
  const { trend } = await params;
  return buildTrendPageMetadata(trend);
}

export default async function HarnessTrendDetailPage({
  params,
}: {
  params: Promise<{ trend: string }>;
}) {
  const { trend } = await params;
  if (!isHarnessTrendSlug(trend)) {
    notFound();
  }
  return (
    <StudioPageFrame current="harnesses">
      <HarnessTrendViewClient mode="detail" trendSlug={trend} />
    </StudioPageFrame>
  );
}
