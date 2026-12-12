// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { CategoriesClient } from '@/components/rankings/CategoriesClient';
import '../rankings/rankings-shell.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'AI Model Tokenomics Categories & Sectors — MEOW/ACC',
  description:
    'CoinMarketCap-style AI model tokenomics sectors ranked by Verified Token Cap, ship rate, KV-cache reuse, and active provider exchanges.',
  alternates: { canonical: 'https://meowacc.com/categories' },
};

export default function CategoriesPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <CategoriesClient />
      <StudioFooter />
    </>
  );
}
