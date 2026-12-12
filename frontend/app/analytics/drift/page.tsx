// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { RankingsDriftClient } from '@/components/rankings/RankingsDriftClient';
import { AnalyticsAuthGate } from '@/components/rankings/AnalyticsAuthGate';
import '../../rankings/rankings.css';
import '../../rankings/rankings-shell.css';

export const metadata: Metadata = {
  title: 'Drift Watch & Regression Chronicle — Analytics | MEOW/ACC',
  description:
    'Multi-period velocity vs. token trajectories, overnight cache-cliff and latency drift alerts, model movers, and scheduled publication revision logs.',
  alternates: { canonical: '/analytics/drift' },
};

export default function AnalyticsDriftPage() {
  return (
    <>
      <StudioHeader tone="blush" current="analytics" />
      <AnalyticsAuthGate section="drift">
        <RankingsDriftClient />
      </AnalyticsAuthGate>
      <StudioFooter />
    </>
  );
}
