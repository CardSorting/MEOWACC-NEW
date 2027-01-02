// [LAYER: UI]
import { Suspense, type ReactNode } from 'react';
import { StudioHeader } from '../../src/components/studio/StudioHeader';
import { StudioFooter } from '../../src/components/studio/StudioFooter';
import './arena.css';

export default function AgentArenaLayout({ children }: { children: ReactNode }) {
  return (
    <>
      <StudioHeader tone="blush" current="arena" />
      <main id="main" className="arena-world">
        <Suspense fallback={<div style={{ minHeight: '100vh', background: '#05060a' }} />}>
          {children}
        </Suspense>
      </main>
      <StudioFooter />
    </>
  );
}
