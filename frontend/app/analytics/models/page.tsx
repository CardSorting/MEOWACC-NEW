// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { RankingsModelsClient } from '@/components/rankings/RankingsModelsClient';
import { AnalyticsAuthGate } from '@/components/rankings/AnalyticsAuthGate';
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
    <>
      <StudioHeader tone="blush" current="analytics" />
      <AnalyticsAuthGate section="models">
        <RankingsModelsClient />
      </AnalyticsAuthGate>
      <StudioFooter />
    </>
  );
}
