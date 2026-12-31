// [LAYER: UI]
import type { Metadata } from 'next';
import { AnalyticsPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { RankingsEconomicsClient } from '../../../src/components/rankings/RankingsEconomicsClient';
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
    <AnalyticsPageFrame section="economics">
      <RankingsEconomicsClient />
    </AnalyticsPageFrame>
  );
}
