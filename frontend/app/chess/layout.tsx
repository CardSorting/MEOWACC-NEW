// [LAYER: UI]
import type { ReactNode } from 'react';
import { StudioHeader } from '../../src/components/studio/StudioHeader';
import { StudioFooter } from '../../src/components/studio/StudioFooter';
import './chess-world.css';
import './chess-interactive.css';
import './chess-fide-ide.css';

export default function ChessWorldLayout({ children }: { children: ReactNode }) {
  return (
    <>
      <StudioHeader tone="blush" current="chess" />
      <main id="main">{children}</main>
      <StudioFooter />
    </>
  );
}
