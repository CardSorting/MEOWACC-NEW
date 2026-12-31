// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../src/components/studio/StudioPageFrame';
import { MeowIndexClient } from '../../src/components/rankings/MeowIndexClient';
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
    <StudioPageFrame current="rankings">
      <MeowIndexClient />
    </StudioPageFrame>
  );
}
