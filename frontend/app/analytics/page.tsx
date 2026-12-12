// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { RankingsPageClient } from '@/components/rankings/RankingsPageClient';
import { AnalyticsAuthGate } from '@/components/rankings/AnalyticsAuthGate';
import '../rankings/rankings.css';
import '../rankings/rankings-shell.css';

export const metadata: Metadata = {
  title: 'Analytics — Verified Engineering Velocity | MEOW/ACC',
  description:
    'Deep HEAV3NS-MICRO telemetry analytics: interactive turn waterfalls, cost-per-verified-line analysis, drift alerts, and confidence-weighted model velocity.',
  alternates: { canonical: '/analytics' },
  openGraph: {
    type: 'website',
    siteName: 'MEOW/ACC',
    url: '/analytics',
    title: 'Analytics — Verified Engineering Velocity | MEOW/ACC',
    description:
      'Interactive turn waterfalls, prompt-cache economics, and verified velocity analytics for coding models.',
    images: [
      {
        url: '/og/home.png',
        width: 1200,
        height: 630,
        alt: 'MEOW/ACC Verified Velocity Analytics',
      },
    ],
  },
};

export default function AnalyticsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="analytics" />
      <AnalyticsAuthGate section="overview">
        <RankingsPageClient />
      </AnalyticsAuthGate>
      <StudioFooter />
    </>
  );
}
