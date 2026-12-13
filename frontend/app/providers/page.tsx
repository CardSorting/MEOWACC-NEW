// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { ProviderExchangesClient } from '@/components/rankings/ProviderExchangesClient';
import '../rankings/rankings.css';
import '../rankings/tokenomics-market.css';
import '../creditwatch/creditwatch.css';

export const metadata: Metadata = {
  title: 'Provider Exchanges — 65 AI Labs, Routers & Local Runtimes | MEOW/ACC',
  description:
    'CoinMarketCap-style ranking of 65 AI model providers, subscription engines, multi-model routers, and local runtimes by verified token volume, KV-cache reuse, and wall-clock latency.',
  alternates: { canonical: '/providers' },
};

export default function ProvidersPage() {
  return (
    <>
      <StudioHeader tone="blush" current="providers" />
      <ProviderExchangesClient />
      <StudioFooter />
    </>
  );
}
