// [LAYER: UI]
import type { Metadata } from 'next';
import { AnalyticsPathRedirect } from '../../../src/components/rankings/LegacyAnalyticsRedirect';
import '../rankings.css';

export const metadata: Metadata = {
  title: 'Pro Desk Access — Moved to Analytics | MEOW/ACC',
  alternates: { canonical: '/analytics/desk' },
  robots: { index: false, follow: true },
};

export default function RankingsDeskRedirectPage() {
  return <AnalyticsPathRedirect section="desk" />;
}
