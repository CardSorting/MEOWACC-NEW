// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { PublicCompareClient } from '@/components/rankings/PublicCompareClient';
import '../rankings/rankings.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'Compare AI Models & Provider Exchanges — Head-to-Head Tokenomics | MEOW/ACC',
  description:
    'Compare 2 to 4 AI coding models or provider exchanges side-by-side by Verified Token Cap, ship rate, KV-cache reuse, unit cost per ship, and 40-turn workday speed.',
  alternates: { canonical: '/compare' },
};

export default function PublicComparePage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <PublicCompareClient />
      <StudioFooter />
    </>
  );
}
