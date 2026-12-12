// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { ScreenerClient } from '@/components/rankings/ScreenerClient';
import '../rankings/rankings-shell.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'AI Execution Pair Screener & Natural-Language Filters — MEOW/ACC',
  description:
    'CoinMarketCap DexScan-style multi-facet AI execution pair screener: filter every model @ provider venue by ship %, latency p50, KV-cache %, billing rail, and natural-language queries.',
  alternates: { canonical: 'https://meowacc.com/screener' },
};

export default function ScreenerPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <ScreenerClient />
      <StudioFooter />
    </>
  );
}
