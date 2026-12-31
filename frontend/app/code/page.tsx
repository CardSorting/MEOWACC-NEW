// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '../../src/components/studio/StudioHeader';
import { StudioFooter } from '../../src/components/studio/StudioFooter';
import { ReleaseProvider } from '../../src/components/code/ReleaseContext';
import { CodeHero } from '../../src/components/code/CodeHero';
import { Film } from '../../src/components/code/Film';
import { ProductTheater } from '../../src/components/code/ProductTheater';
import { Checkpoints } from '../../src/components/code/Checkpoints';
import { Pods } from '../../src/components/code/Pods';
import { Inspect } from '../../src/components/code/Inspect';
import { ColorCuts } from '../../src/components/code/ColorCuts';
import { NativeStack } from '../../src/components/code/NativeStack';
import { ClassicVsNative } from '../../src/components/code/ClassicVsNative';
import { CloseAndInstall } from '../../src/components/code/CloseAndInstall';
import './code.css';

const CODE_TITLE = 'MEOWACC — Your Accelerated Nekomimi Coding Cockpit';
const CODE_DESCRIPTION =
  'MA-001 from MEOW/ACC. Watch the anime launch film, tell MEOWACC what you want, watch every diff stream live, approve before anything ships, and rewind any turn. Native macOS app & Rust DAG runtime, signed and notarized for Apple Silicon and Intel.';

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
        alt: 'MEOWACC — Your accelerated nekomimi coding cockpit',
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
  name: 'MEOWACC',
  alternateName: 'MEOW/ACC Code',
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

export default function MeowaccCodePage() {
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
          <Film />
          <ProductTheater />
          <Checkpoints />
          <Pods />
          <Inspect />
          <ColorCuts />
          <NativeStack />
          <ClassicVsNative />
          <CloseAndInstall />
        </main>
      </ReleaseProvider>
      <div className="release-code__credit">
        <span>MA-001</span> · MEOWACC · Published by MEOW/ACC
      </div>
      <StudioFooter />
    </div>
  );
}
