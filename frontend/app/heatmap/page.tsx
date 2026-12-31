// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../src/components/studio/StudioPageFrame';
import { HeatmapClient } from '../../src/components/rankings/HeatmapClient';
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
    <StudioPageFrame current="rankings">
      <HeatmapClient />
    </StudioPageFrame>
  );
}
