// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { RankingsCompareClient } from '@/components/rankings/RankingsCompareClient';
import '../rankings.css';
import '../rankings-shell.css';

export const metadata: Metadata = {
  title: 'Workday Comparator & Methodology Lab — Curated Rankings | MEOW/ACC',
  description:
    'Compare any two coding models across a 40-turn workday, stress-test prompt-cache cost cliffs, challenge scoring weights, and audit our zero-PII methodology.',
  alternates: { canonical: '/rankings/compare' },
};

export default function RankingsComparePage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <RankingsCompareClient />
      <StudioFooter />
    </>
  );
}
