// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { LegacyAnalyticsRedirect } from '@/components/rankings/LegacyAnalyticsRedirect';
import '../rankings.css';

export const metadata: Metadata = {
  title: 'Pro Desk Access — Moved to Analytics | MEOW/ACC',
  alternates: { canonical: '/analytics/desk' },
  robots: { index: false, follow: true },
};

export default function LegacyRankingsDeskPage() {
  return (
    <>
      <StudioHeader tone="blush" current="analytics" />
      <LegacyAnalyticsRedirect to="/analytics/desk" label="Pro Desk Access" />
      <StudioFooter />
    </>
  );
}
