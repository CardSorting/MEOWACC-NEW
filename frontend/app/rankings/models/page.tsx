// [LAYER: UI]
import type { Metadata } from 'next';
import { AnalyticsPathRedirect } from '../../../src/components/rankings/LegacyAnalyticsRedirect';
import '../rankings.css';

export const metadata: Metadata = {
  title: 'Model Velocity Leaderboard — Moved to Analytics | MEOW/ACC',
  alternates: { canonical: '/analytics/models' },
  robots: { index: false, follow: true },
};

export default function RankingsModelsRedirectPage() {
  return <AnalyticsPathRedirect section="models" />;
}
