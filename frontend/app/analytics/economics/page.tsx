// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { RankingsEconomicsClient } from '@/components/rankings/RankingsEconomicsClient';
import { AnalyticsAuthGate } from '@/components/rankings/AnalyticsAuthGate';
import '../../rankings/rankings.css';
import '../../rankings/rankings-shell.css';

export const metadata: Metadata = {
  title: 'Run Economics & Failure Waste Tax — Analytics | MEOW/ACC',
  description:
    'Cost vs. Velocity Efficient Frontier, Failure Waste Tax metering, honest billing mix, and blended org routing simulation derived from HEAV3NS-MICRO telemetry.',
  alternates: { canonical: '/analytics/economics' },
};

export default function AnalyticsEconomicsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="analytics" />
      <AnalyticsAuthGate section="economics">
        <RankingsEconomicsClient />
      </AnalyticsAuthGate>
      <StudioFooter />
    </>
  );
}
