// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { LegacyAnalyticsRedirect } from '@/components/rankings/LegacyAnalyticsRedirect';
import '../rankings.css';

export const metadata: Metadata = {
  title: 'HEAV3NS-MICRO Runtime Telemetry — Moved to Analytics | MEOW/ACC',
  alternates: { canonical: '/analytics/telemetry' },
  robots: { index: false, follow: true },
};

export default function LegacyRankingsTelemetryPage() {
  return (
    <>
      <StudioHeader tone="blush" current="analytics" />
      <LegacyAnalyticsRedirect to="/analytics/telemetry" label="Runtime Telemetry" />
      <StudioFooter />
    </>
  );
}
