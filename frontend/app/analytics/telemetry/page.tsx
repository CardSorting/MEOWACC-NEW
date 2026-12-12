// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { RankingsTelemetryClient } from '@/components/rankings/RankingsTelemetryClient';
import { AnalyticsAuthGate } from '@/components/rankings/AnalyticsAuthGate';
import '../../rankings/rankings.css';
import '../../rankings/rankings-shell.css';

export const metadata: Metadata = {
  title: 'HEAV3NS-MICRO Runtime & DAG Telemetry — Analytics | MEOW/ACC',
  description:
    'Six-pillar runtime observability from heav3ns.telemetry/v2: HDR latency waterfalls, MEOW DAG tool reliability, zero-warm ergonomics, CAS safety gates, and GLXB v3 codec health.',
  alternates: { canonical: '/analytics/telemetry' },
};

export default function AnalyticsTelemetryPage() {
  return (
    <>
      <StudioHeader tone="blush" current="analytics" />
      <AnalyticsAuthGate section="telemetry">
        <RankingsTelemetryClient />
      </AnalyticsAuthGate>
      <StudioFooter />
    </>
  );
}
