// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { RankingsDriftClient } from '@/components/rankings/RankingsDriftClient';
import '../rankings.css';
import '../rankings-shell.css';

export const metadata: Metadata = {
  title: 'Drift Watch & Regression Chronicle — Curated Rankings | MEOW/ACC',
  description:
    'Multi-period velocity vs. token trajectories, overnight cache-cliff and latency drift alerts, model movers, and scheduled publication revision logs.',
  alternates: { canonical: '/rankings/drift' },
};

export default function RankingsDriftPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <RankingsDriftClient />
      <StudioFooter />
    </>
  );
}
