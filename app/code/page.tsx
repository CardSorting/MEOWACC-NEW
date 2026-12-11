import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { ReleaseProvider } from '@/components/code/ReleaseContext';
import { CodeHero } from '@/components/code/CodeHero';
import { ProductTheater } from '@/components/code/ProductTheater';
import { Checkpoints } from '@/components/code/Checkpoints';
import { Pods } from '@/components/code/Pods';
import { Inspect } from '@/components/code/Inspect';
import { ColorCuts } from '@/components/code/ColorCuts';
import { NativeStack } from '@/components/code/NativeStack';
import { Film } from '@/components/code/Film';
import { CloseAndInstall } from '@/components/code/CloseAndInstall';
import './code.css';

const CODE_TITLE = 'HEAV3NS-CODE — a native workspace for LUMI';
const CODE_DESCRIPTION =
  'MA-001 from MEOW/ACC. Tell LUMI what you want, watch every step, approve before anything ships. Native macOS app, signed and notarized for Apple Silicon and Intel.';

export const metadata: Metadata = {
  title: CODE_TITLE,
  description: CODE_DESCRIPTION,
  alternates: { canonical: '/code' },
  openGraph: {
    type: 'website',
    siteName: 'MEOW/ACC',
    url: '/code',
    title: `${CODE_TITLE} · MEOW/ACC`,
    description: CODE_DESCRIPTION,
    images: [
      {
        url: '/og/code.png',
        width: 1200,
        height: 630,
        alt: 'HEAV3NS-CODE — a native workspace for LUMI',
      },
    ],
  },
  twitter: {
    card: 'summary_large_image',
    title: `${CODE_TITLE} · MEOW/ACC`,
    description: CODE_DESCRIPTION,
    images: ['/og/code.png'],
  },
};

const appJsonLd = {
  '@context': 'https://schema.org',
  '@type': 'SoftwareApplication',
  name: 'HEAV3NS-CODE',
  operatingSystem: 'macOS 14.0+',
  applicationCategory: 'DeveloperApplication',
  url: 'https://meowacc.com/code',
  description: CODE_DESCRIPTION,
  publisher: {
    '@type': 'Organization',
    name: 'MEOW/ACC',
    url: 'https://meowacc.com',
  },
};

export default function Heav3nsCodePage() {
  return (
    <div className="release-code">
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(appJsonLd) }}
      />
      <StudioHeader tone="pink" current="code" />
      <ReleaseProvider>
        <main id="main">
          <CodeHero />
          <ProductTheater />
          <Checkpoints />
          <Pods />
          <Inspect />
          <ColorCuts />
          <NativeStack />
          <Film />
          <CloseAndInstall />
        </main>
      </ReleaseProvider>
      <div className="release-code__credit">
        <span>MA-001</span> · Published by MEOW/ACC, the publishing studio of HEAV3NS
      </div>
      <StudioFooter />
    </div>
  );
}
