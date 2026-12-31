// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../src/components/studio/StudioPageFrame';
import { NewListingsClient } from '../../src/components/rankings/NewListingsClient';
import '../rankings/rankings-shell.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'Newly Observed AI Models & Canonical Registry — MEOW/ACC',
  description:
    'CoinMarketCap-style Recently Added feed for AI model tokenomics: newest models observed in HEAV3NS-MICRO telemetry plus all 35 tracked canonical models across 65 provider exchanges.',
  alternates: { canonical: 'https://meowacc.com/new' },
};

export default function NewListingsPage() {
  return (
    <StudioPageFrame current="rankings">
      <NewListingsClient />
    </StudioPageFrame>
  );
}
