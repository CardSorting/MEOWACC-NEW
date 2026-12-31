// [LAYER: UI]
import type { Metadata } from 'next';
import { AnalyticsPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { RankingsModelsClient } from '../../../src/components/rankings/RankingsModelsClient';
import '../../rankings/rankings.css';
import '../../rankings/rankings-shell.css';

export const metadata: Metadata = {
  title: 'Model Velocity Leaderboard — Analytics | MEOW/ACC',
  description:
    'Filterable multi-lens coding model analytics powered by scheduled HEAV3NS-MICRO telemetry: verified ship rate, p50/p95 latency, prompt-cache discipline, and 5-pillar attribution.',
  alternates: { canonical: '/analytics/models' },
};

export default function AnalyticsModelsPage() {
  return (
    <AnalyticsPageFrame section="models">
      <RankingsModelsClient />
    </AnalyticsPageFrame>
  );
}
