// [LAYER: UI]
import type { Metadata } from 'next';
import { AnalyticsPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { RankingsDriftClient } from '../../../src/components/rankings/RankingsDriftClient';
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
    <AnalyticsPageFrame section="drift">
      <RankingsDriftClient />
    </AnalyticsPageFrame>
  );
}
