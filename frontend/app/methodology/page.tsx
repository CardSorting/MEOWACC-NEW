// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { MethodologyClient } from '@/components/rankings/MethodologyClient';
import '../rankings/rankings-shell.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'Tokenomics Methodology, Proof of Telemetry & Glossary — MEOW/ACC',
  description:
    'Authoritative MEOW/ACC ranking methodology: Verified Token Cap formula, 5-Pillar Velocity Score, Proof of Telemetry cryptographic audit, and AI Tokenomics Glossary.',
  alternates: { canonical: 'https://meowacc.com/methodology' },
};

export default function MethodologyPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <MethodologyClient />
      <StudioFooter />
    </>
  );
}
