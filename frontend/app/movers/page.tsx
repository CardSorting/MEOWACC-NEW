// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../src/components/studio/StudioPageFrame';
import { MoversClient } from '../../src/components/rankings/MoversClient';
import '../rankings/rankings-shell.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'Top Gainers, Laggards & Cap Inversions — MEOW/ACC',
  description:
    'CoinMarketCap-style AI model tokenomics movers: top velocity gainers, friction & spend-trap alerts, biggest Verified-vs-Raw Cap inversions, fastest venues, and KV-cache leaders.',
  alternates: { canonical: 'https://meowacc.com/movers' },
};

export default function MoversPage() {
  return (
    <StudioPageFrame current="rankings">
      <MoversClient />
    </StudioPageFrame>
  );
}
