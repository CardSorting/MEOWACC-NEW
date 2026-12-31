// [LAYER: UI]
import type { Metadata } from 'next';
import { AnalyticsPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { RankingsCompareClient } from '../../../src/components/rankings/RankingsCompareClient';
import '../../rankings/rankings.css';
import '../../rankings/rankings-shell.css';

export const metadata: Metadata = {
  title: 'Workday Comparator & Methodology Lab — Analytics | MEOW/ACC',
  description:
    'Compare any two coding models across a 40-turn workday, stress-test prompt-cache cost cliffs, challenge scoring weights, and audit our zero-PII methodology.',
  alternates: { canonical: '/analytics/compare' },
};

export default function AnalyticsComparePage() {
  return (
    <AnalyticsPageFrame section="compare">
      <RankingsCompareClient />
    </AnalyticsPageFrame>
  );
}
