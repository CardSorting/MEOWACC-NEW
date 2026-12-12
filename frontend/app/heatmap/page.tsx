// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { HeatmapClient } from '@/components/rankings/HeatmapClient';
import '../rankings/rankings-shell.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'AI Tokenomics Market Heatmap — MEOW/ACC',
  description:
    'CoinMarketCap-style proportional market heatmap of AI models and provider exchanges sized by Verified Token Cap and colored by Verified Ship Rate, Velocity, or KV-Cache Reuse.',
  alternates: { canonical: 'https://meowacc.com/heatmap' },
};

export default function HeatmapPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <HeatmapClient />
      <StudioFooter />
    </>
  );
}
