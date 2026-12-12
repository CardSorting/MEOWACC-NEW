// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { SignalsClient } from '@/components/rankings/SignalsClient';
import '../rankings/rankings-shell.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'Quantitative AI Tokenomics Signals & Live SSE Tape — MEOW/ACC',
  description:
    'CoinMarketCap Signals-style real-time AI tokenomics intelligence: cross-provider arbitrage spreads, cap inversions, KV-cache breakouts, spend-trap risk audits, and live SSE telemetry stream.',
  alternates: { canonical: 'https://meowacc.com/signals' },
};

export default function SignalsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <SignalsClient />
      <StudioFooter />
    </>
  );
}
