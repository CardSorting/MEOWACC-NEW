// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { LegacyAnalyticsRedirect } from '@/components/rankings/LegacyAnalyticsRedirect';
import '../rankings.css';

export const metadata: Metadata = {
  title: 'Workday Comparator — Moved to Analytics | MEOW/ACC',
  alternates: { canonical: '/analytics/compare' },
  robots: { index: false, follow: true },
};

export default function LegacyRankingsComparePage() {
  return (
    <>
      <StudioHeader tone="blush" current="analytics" />
      <LegacyAnalyticsRedirect to="/analytics/compare" label="Workday Comparator" />
      <StudioFooter />
    </>
  );
}
