// [LAYER: UI]
import type { Metadata } from 'next';
import { AnalyticsPathRedirect } from '../../../src/components/rankings/LegacyAnalyticsRedirect';
import '../rankings.css';

export const metadata: Metadata = {
  title: 'Workday Comparator — Moved to Analytics | MEOW/ACC',
  alternates: { canonical: '/analytics/compare' },
  robots: { index: false, follow: true },
};

export default function RankingsCompareRedirectPage() {
  return <AnalyticsPathRedirect section="compare" />;
}
