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

export const metadata: Metadata = {
  title: 'HEAV3NS-CODE — a native workspace for LUMI',
  description: 'MA-001 from MEOW/ACC. Tell LUMI what you want, watch every step, approve before anything ships. Native macOS app, signed and notarized for Apple Silicon and Intel.',
  openGraph: { images: ['/releases/heav3ns-code/film-poster.webp'] },
};

export default function Heav3nsCodePage() {
  return (
    <div className="release-code">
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
