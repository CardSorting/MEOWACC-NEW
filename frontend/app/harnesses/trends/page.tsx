// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { HarnessTrendViewClient } from '../../../src/components/rankings/HarnessTrendViewClient';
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
    <StudioPageFrame current="harnesses">
      <HarnessTrendViewClient />
    </StudioPageFrame>
  );
}
