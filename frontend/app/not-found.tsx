// [LAYER: UI]
import Link from 'next/link';
import { StudioHeader } from '../src/components/studio/StudioHeader';
import { StudioFooter } from '../src/components/studio/StudioFooter';
import { MeowMark } from '../src/components/studio/MeowMark';

export default function NotFound() {
  return (
    <>
      <StudioHeader tone="blush" />
      <main id="main" style={{ minHeight: '60vh', display: 'grid', placeItems: 'center', padding: '96px 24px', textAlign: 'center' }}>
        <div>
          <div style={{ display: 'inline-block', transform: 'rotate(-8deg)' }}><MeowMark size={96} /></div>
          <h1 style={{ fontFamily: 'var(--font-studio)', fontSize: 'clamp(40px, 6vw, 72px)', fontWeight: 700, marginTop: 24 }}>Nothing published here.</h1>
          <p style={{ marginTop: 12, color: 'var(--plum-700)', fontSize: 18 }}>This page isn’t in the catalog. It may still be in the lab.</p>
          <Link href="/" className="btn btn--pink" style={{ marginTop: 28 }}>Back to Tokenomics Rankings</Link>
        </div>
      </main>
      <StudioFooter />
    </>
  );
}
