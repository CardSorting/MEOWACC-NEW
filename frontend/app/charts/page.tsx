// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { GlobalChartsClient } from '@/components/rankings/GlobalChartsClient';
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
    <>
      <StudioHeader tone="blush" current="rankings" />
      <GlobalChartsClient />
      <StudioFooter />
    </>
  );
}
