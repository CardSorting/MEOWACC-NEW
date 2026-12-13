// [LAYER: UI]
import type { Metadata } from 'next';
import { notFound } from 'next/navigation';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { HarnessTrendViewClient } from '@/components/rankings/HarnessTrendViewClient';
import {
  HARNESS_TREND_SLUGS,
  isHarnessTrendSlug,
  type HarnessTrendSlug,
} from '@/rankings/paretoEngine';
import { getTrendsDict } from '@/rankings/trendsI18n';
import '../../../rankings/rankings.css';
import '../../../rankings/tokenomics-market.css';
import '../../../rankings/harness-trends.css';

export function generateStaticParams(): Array<{ trend: HarnessTrendSlug }> {
  return HARNESS_TREND_SLUGS.map((trend) => ({ trend }));
}

export async function generateMetadata({
  params,
}: {
  params: Promise<{ trend: string }>;
}): Promise<Metadata> {
  const { trend } = await params;
  if (!isHarnessTrendSlug(trend)) {
    return { title: 'Harness Trend Not Found — MEOW/ACC' };
  }
  const copy = getTrendsDict('en').trends[trend];
  return {
    title: `${copy.title} — Harness Trends | MEOW/ACC`,
    description: copy.pedagogyLead,
    alternates: { canonical: `/harnesses/trends/${trend}` },
  };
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
    <>
      <StudioHeader tone="blush" current="harnesses" />
      <HarnessTrendViewClient mode="detail" trendSlug={trend} />
      <StudioFooter />
    </>
  );
}
