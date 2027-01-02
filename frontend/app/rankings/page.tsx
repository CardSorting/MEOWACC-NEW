// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../src/components/studio/StudioPageFrame';
import { TokenomicsMarketClient } from '../../src/components/rankings/TokenomicsMarketClient';
import './rankings.css';
import './rankings-shell.css';
import './tokenomics-market.css';
import './home-arena-showcase.css';

export const metadata: Metadata = {
  title: 'Rankings — AI Model Tokenomics & Verified Market Cap | MEOW/ACC',
  description:
    'CoinMarketCap-style live AI coding model tokenomics: Verified Token Cap, Unit Ship Cost, KV-Cache Supply Reuse, Velocity Sentiment Index, and real HEAV3NS-MICRO sparklines.',
  alternates: { canonical: '/' },
  openGraph: {
    type: 'website',
    siteName: 'MEOW/ACC',
    url: '/rankings',
    title: 'Rankings — AI Model Tokenomics & Verified Market Cap | MEOW/ACC',
    description:
      'Live AI model tokenomics exchange powered by HEAV3NS-MICRO telemetry: Verified Token Cap, KV-cache supply reuse, unit ship cost, and rank inversions.',
    images: [
      {
        url: '/og/home.png',
        width: 1200,
        height: 630,
        alt: 'MEOW/ACC AI Model Tokenomics Rankings',
      },
    ],
  },
};

export default function RankingsPage() {
  return (
    <StudioPageFrame current="rankings">
      <TokenomicsMarketClient />
    </StudioPageFrame>
  );
}
