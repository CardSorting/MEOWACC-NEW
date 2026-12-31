// [LAYER: UI]
import { Suspense } from 'react';
import type { Metadata } from 'next';
import { StudioHeader } from '../../src/components/studio/StudioHeader';
import { StudioFooter } from '../../src/components/studio/StudioFooter';
import { CreditWatchTerminalClient } from '../../src/components/creditwatch/CreditWatchTerminalClient';
import '../rankings/rankings.css';
import '../rankings/tokenomics-market.css';
import './creditwatch.css';

export const metadata: Metadata = {
  title: 'MEOW/ACC CreditWatch — Independent AI Inference Provider Ratings Agency',
  description:
    'Institutional credit ratings (AAA–D, NR), CreditWatch surveillance, forward-looking Rating Outlooks, six-pillar non-linear methodology CW-METH-2026.1, Rating Committee actions, and auditable credit opinions for AI inference providers.',
  alternates: { canonical: '/creditwatch' },
};

export default function CreditWatchPage() {
  return (
    <>
      <StudioHeader tone="blush" current="creditwatch" />
      <Suspense fallback={<main id="main" className="cmc-page" />}>
        <CreditWatchTerminalClient />
      </Suspense>
      <StudioFooter />
    </>
  );
}
