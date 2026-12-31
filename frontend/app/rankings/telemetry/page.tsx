// [LAYER: UI]
import type { Metadata } from 'next';
import { AnalyticsPathRedirect } from '../../../src/components/rankings/LegacyAnalyticsRedirect';
import '../rankings.css';

export const metadata: Metadata = {
  title: 'HEAV3NS-MICRO Runtime Telemetry — Moved to Analytics | MEOW/ACC',
  alternates: { canonical: '/analytics/telemetry' },
  robots: { index: false, follow: true },
};

export default function RankingsTelemetryRedirectPage() {
  return <AnalyticsPathRedirect section="telemetry" />;
}
