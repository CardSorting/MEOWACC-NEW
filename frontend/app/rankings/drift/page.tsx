// [LAYER: UI]
import type { Metadata } from 'next';
import { AnalyticsPathRedirect } from '../../../src/components/rankings/LegacyAnalyticsRedirect';
import '../rankings.css';

export const metadata: Metadata = {
  title: 'Drift Watch & Regression Chronicle — Moved to Analytics | MEOW/ACC',
  alternates: { canonical: '/analytics/drift' },
  robots: { index: false, follow: true },
};

export default function RankingsDriftRedirectPage() {
  return <AnalyticsPathRedirect section="drift" />;
}
