// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { RankingsModelsClient } from '@/components/rankings/RankingsModelsClient';
import '../rankings.css';
import '../rankings-shell.css';

export const metadata: Metadata = {
  title: 'Model Velocity Leaderboard — Curated Rankings | MEOW/ACC',
  description:
    'Filterable multi-lens coding model rankings powered by scheduled HEAV3NS-MICRO telemetry: verified ship rate, p50/p95 latency, prompt-cache discipline, and 5-pillar attribution.',
  alternates: { canonical: '/rankings/models' },
};

export default function RankingsModelsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <RankingsModelsClient />
      <StudioFooter />
    </>
  );
}
