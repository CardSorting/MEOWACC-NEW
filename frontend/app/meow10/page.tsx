// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { MeowIndexClient } from '@/components/rankings/MeowIndexClient';
import '../rankings/rankings-shell.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'MEOW-10 Verified Tokenomics Benchmark Index — MEOW/ACC',
  description:
    'CoinMarketCap CMC100 equivalent for AI model tokenomics: the MEOW-10 Verified Token Cap weighted composite velocity benchmark, constituent weights, and live embeddable SVG badge.',
  alternates: { canonical: 'https://meowacc.com/meow10' },
};

export default function MeowIndexPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <MeowIndexClient />
      <StudioFooter />
    </>
  );
}
