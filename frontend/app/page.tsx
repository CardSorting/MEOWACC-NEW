// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { TokenomicsMarketClient } from '@/components/rankings/TokenomicsMarketClient';
import './rankings/rankings.css';
import './rankings/rankings-shell.css';
import './rankings/tokenomics-market.css';

export const metadata: Metadata = {
  title: 'MEOW/ACC — AI Model Tokenomics & Verified Market Cap',
  description:
    'Live AI coding model tokenomics by Verified Cap: unit ship cost, KV-cache supply reuse, velocity sentiment index, and HEAV3NS-MICRO sparklines.',
  alternates: { canonical: '/' },
  openGraph: {
    type: 'website',
    siteName: 'MEOW/ACC',
    url: '/',
    title: 'MEOW/ACC — AI Model Tokenomics & Verified Market Cap',
    description:
      'Live AI model tokenomics exchange powered by HEAV3NS-MICRO telemetry: Verified Token Cap, KV-cache supply reuse, unit ship cost, and rank inversions.',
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
      'Live AI coding model tokenomics by Verified Cap: unit ship cost, KV-cache supply reuse, velocity sentiment index, and HEAV3NS-MICRO sparklines.',
    images: ['/og/home.png'],
  },
};

const orgJsonLd = {
  '@context': 'https://schema.org',
  '@type': 'Organization',
  name: 'MEOW/ACC',
  url: 'https://meowacc.com',
  description:
    'AI model tokenomics exchange and publishing studio of HEAV3NS, an experimental media lab.',
  parentOrganization: {
    '@type': 'Organization',
    name: 'HEAV3NS',
    url: 'https://heav3ns.com',
  },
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
