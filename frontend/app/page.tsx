// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '../src/components/studio/StudioHeader';
import { StudioFooter } from '../src/components/studio/StudioFooter';
import { TokenomicsMarketClient } from '../src/components/rankings/TokenomicsMarketClient';
import './rankings/rankings.css';
import './rankings/rankings-shell.css';
import './rankings/tokenomics-market.css';
import './rankings/home-arena-showcase.css';

export const metadata: Metadata = {
  title: 'MEOW/ACC — AI Model Tokenomics & Verified Market Cap',
  description:
    'Live AI coding model tokenomics by Verified Cap: unit ship cost, KV-cache supply reuse, velocity sentiment index, and live telemetry sparklines.',
  alternates: { canonical: '/' },
  openGraph: {
    type: 'website',
    siteName: 'MEOW/ACC',
    url: '/',
    title: 'MEOW/ACC — AI Model Tokenomics & Verified Market Cap',
    description:
      'Live AI model tokenomics exchange powered by MEOWACC zero-PII structural telemetry: Verified Token Cap, KV-cache supply reuse, unit ship cost, and rank inversions.',
    images: [
      {
        url: '/og/home.png',
        width: 1200,
        height: 630,
        alt: 'MEOW/ACC AI Model Tokenomics Rankings',
      },
    ],
  },
  twitter: {
    card: 'summary_large_image',
    title: 'MEOW/ACC — AI Model Tokenomics & Verified Market Cap',
    description:
      'Live AI coding model tokenomics by Verified Cap: unit ship cost, KV-cache supply reuse, velocity sentiment index, and live telemetry sparklines.',
    images: ['/og/home.png'],
  },
};

const orgJsonLd = {
  '@context': 'https://schema.org',
  '@type': 'Organization',
  name: 'MEOW/ACC',
  url: 'https://meowacc.com',
  description:
    'AI coding model tokenomics exchange, CreditWatch surveillance desk, and zero-PII harness telemetry platform.',
};

export default function StudioHome() {
  return (
    <>
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(orgJsonLd) }}
      />
      <StudioHeader tone="blush" current="rankings" />
      <TokenomicsMarketClient />
      <StudioFooter />
    </>
  );
}
