// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { LegacyAnalyticsRedirect } from '@/components/rankings/LegacyAnalyticsRedirect';
import '../rankings.css';

export const metadata: Metadata = {
  title: 'Run Economics & Failure Waste Tax — Moved to Analytics | MEOW/ACC',
  alternates: { canonical: '/analytics/economics' },
  robots: { index: false, follow: true },
};

export default function LegacyRankingsEconomicsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="analytics" />
      <LegacyAnalyticsRedirect to="/analytics/economics" label="Run Economics" />
      <StudioFooter />
    </>
  );
}
