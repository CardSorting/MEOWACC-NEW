// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../src/components/studio/StudioPageFrame';
import { WidgetsStudioClient } from '../../src/components/rankings/WidgetsStudioClient';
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
    <StudioPageFrame current="rankings">
      <WidgetsStudioClient />
    </StudioPageFrame>
  );
}
