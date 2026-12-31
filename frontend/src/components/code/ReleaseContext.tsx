// [LAYER: UI]
'use client';

import { createContext, useContext, type ReactNode } from 'react';
import type { Arch, ReleaseInfo } from '../../releases/heav3ns-code/release';
import { useDetectedArch, useRelease } from '../../releases/heav3ns-code/useRelease';

interface Ctx { arch: Arch; setArch: (a: Arch) => void; release: ReleaseInfo }
const ReleaseContext = createContext<Ctx | null>(null);

export function ReleaseProvider({ children }: { children: ReactNode }) {
  const [arch, setArch] = useDetectedArch();
  const release = useRelease(arch);
  return <ReleaseContext.Provider value={{ arch, setArch, release }}>{children}</ReleaseContext.Provider>;
}

export function useReleaseContext(): Ctx {
  const ctx = useContext(ReleaseContext);
  if (!ctx) throw new Error('useReleaseContext must be used inside ReleaseProvider');
  return ctx;
}
