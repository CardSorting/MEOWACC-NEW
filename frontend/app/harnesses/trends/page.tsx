// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { HarnessTrendViewClient } from '@/components/rankings/HarnessTrendViewClient';
import '../../rankings/rankings.css';
import '../../rankings/tokenomics-market.css';
import '../../rankings/harness-trends.css';

export const metadata: Metadata = {
  title: 'Harness Telemetry Trends & Pareto Frontiers — MEOW/ACC',
  description:
    'Dedicated, uncluttered Pareto frontier trend pages comparing AI coding harnesses across cost vs. velocity, latency vs. ship rate, KV-cache reuse, verified yield, and multi-model portability.',
  alternates: { canonical: '/harnesses/trends' },
};

export default function HarnessTrendsHubPage() {
  return (
    <>
      <StudioHeader tone="blush" current="harnesses" />
      <HarnessTrendViewClient mode="hub" trendSlug="frontier" />
      <StudioFooter />
    </>
  );
}
