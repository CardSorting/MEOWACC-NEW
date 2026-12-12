// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { RankingsEconomicsClient } from '@/components/rankings/RankingsEconomicsClient';
import '../rankings.css';
import '../rankings-shell.css';

export const metadata: Metadata = {
  title: 'Run Economics & Failure Waste Tax — Curated Rankings | MEOW/ACC',
  description:
    'Cost vs. Velocity Efficient Frontier, Failure Waste Tax metering, honest billing mix, and blended org routing simulation derived from HEAV3NS-MICRO telemetry.',
  alternates: { canonical: '/rankings/economics' },
};

export default function RankingsEconomicsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <RankingsEconomicsClient />
      <StudioFooter />
    </>
  );
}
