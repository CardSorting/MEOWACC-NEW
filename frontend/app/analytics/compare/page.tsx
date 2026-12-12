// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { RankingsCompareClient } from '@/components/rankings/RankingsCompareClient';
import { AnalyticsAuthGate } from '@/components/rankings/AnalyticsAuthGate';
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
    <>
      <StudioHeader tone="blush" current="analytics" />
      <AnalyticsAuthGate section="compare">
        <RankingsCompareClient />
      </AnalyticsAuthGate>
      <StudioFooter />
    </>
  );
}
