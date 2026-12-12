// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { ProtocolsClient } from '@/components/rankings/ProtocolsClient';
import '../rankings/rankings-shell.css';
import '../rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'AI Wire Protocols & Inference Ecosystem Rankings — MEOW/ACC',
  description:
    'CoinMarketCap Chain Rankings equivalent for AI infrastructure: every inference wire protocol (OpenAI Responses, Anthropic Messages, Gemini, Ollama Native, Bedrock) ranked by Verified Token Cap, ship rate, and active exchanges.',
  alternates: { canonical: 'https://meowacc.com/protocols' },
};

export default function ProtocolsPage() {
  return (
    <>
      <StudioHeader tone="blush" current="rankings" />
      <ProtocolsClient />
      <StudioFooter />
    </>
  );
}
