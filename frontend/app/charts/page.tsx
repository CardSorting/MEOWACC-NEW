// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../src/components/studio/StudioPageFrame';
import { GlobalChartsClient } from '../../src/components/rankings/GlobalChartsClient';
import '../rankings/rankings-shell.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'Global AI Tokenomics Charts & Dominance — MEOW/ACC',
  description:
    'Live global AI tokenomics charts: Verified Token Cap vs Raw Token Volume waste gap, provider dominance share, KV-cache discipline, and Velocity Sentiment Index.',
  alternates: { canonical: 'https://meowacc.com/charts' },
};

export default function GlobalChartsPage() {
  return (
    <StudioPageFrame current="rankings">
      <GlobalChartsClient />
    </StudioPageFrame>
  );
}
