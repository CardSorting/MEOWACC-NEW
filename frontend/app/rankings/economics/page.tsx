// [LAYER: UI]
import type { Metadata } from 'next';
import { AnalyticsPathRedirect } from '../../../src/components/rankings/LegacyAnalyticsRedirect';
import '../rankings.css';

export const metadata: Metadata = {
  title: 'Run Economics & Failure Waste Tax — Moved to Analytics | MEOW/ACC',
  alternates: { canonical: '/analytics/economics' },
  robots: { index: false, follow: true },
};

export default function RankingsEconomicsRedirectPage() {
  return <AnalyticsPathRedirect section="economics" />;
}
