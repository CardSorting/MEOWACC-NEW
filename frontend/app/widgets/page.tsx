// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { WidgetsStudioClient } from '@/components/rankings/WidgetsStudioClient';
import '../rankings/rankings-shell.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'Embeddable AI Tokenomics Widgets & Live SVG Badges — MEOW/ACC',
  description:
    'CoinMarketCap-style embeddable live SVG ticker strips, canonical model shields, and Markdown/HTML snippets backed by edge-cached meowacc.market/v1 telemetry.',
  alternates: { canonical: 'https://meowacc.com/widgets' },
};

export default function WidgetsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <WidgetsStudioClient />
      <StudioFooter />
    </>
  );
}
