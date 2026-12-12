// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { GlobalConverterClient } from '@/components/rankings/GlobalConverterClient';
import '../rankings/rankings-shell.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'AI Tokenomics & Run-Cost Converter — MEOW/ACC',
  description:
    'CoinMarketCap-style AI workload converter comparing observed coding turns, verified ships, token budgets, KV-cache reuse, and USD spend across every model and provider venue.',
  alternates: { canonical: 'https://meowacc.com/converter' },
};

export default function ConverterPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <GlobalConverterClient />
      <StudioFooter />
    </>
  );
}
