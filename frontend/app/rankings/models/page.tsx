// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { LegacyAnalyticsRedirect } from '@/components/rankings/LegacyAnalyticsRedirect';
import '../rankings.css';

export const metadata: Metadata = {
  title: 'Model Velocity Leaderboard — Moved to Analytics | MEOW/ACC',
  alternates: { canonical: '/analytics/models' },
  robots: { index: false, follow: true },
};

export default function LegacyRankingsModelsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="analytics" />
      <LegacyAnalyticsRedirect to="/analytics/models" label="Model Velocity Leaderboard" />
      <StudioFooter />
    </>
  );
}
