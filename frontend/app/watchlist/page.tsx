// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../src/components/studio/StudioPageFrame';
import { WatchlistPortfolioClient } from '../../src/components/rankings/WatchlistPortfolioClient';
import '../rankings/rankings-shell.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'Watchlist & AI Model Fleet Portfolio Simulator — MEOW/ACC',
  description:
    'CoinMarketCap-style personal watchlist and multi-model fleet routing simulator: star models, assign traffic weights, and forecast blended ship rate, latency, KV-cache reuse, and monthly spend.',
  alternates: { canonical: 'https://meowacc.com/watchlist' },
};

export default function WatchlistPage() {
  return (
    <StudioPageFrame current="rankings">
      <WatchlistPortfolioClient />
    </StudioPageFrame>
  );
}
