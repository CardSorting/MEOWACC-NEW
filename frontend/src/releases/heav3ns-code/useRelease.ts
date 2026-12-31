// [LAYER: UI]
'use client';

import { useEffect, useState } from 'react';
import { type Arch, type ReleaseInfo, LIVE_MANIFEST_URL, fallbackRelease, parseLiveManifest } from './release';

let manifestPromise: Promise<unknown | null> | null = null;

function loadManifest(): Promise<unknown | null> {
  if (!manifestPromise) {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 6000);
    manifestPromise = fetch(LIVE_MANIFEST_URL, { headers: { Accept: 'application/json' }, cache: 'no-cache', signal: controller.signal })
      .then((r) => (r.ok ? r.json() : null))
      .catch(() => null)
      .finally(() => clearTimeout(timer));
  }
  return manifestPromise;
}

/** Best-effort architecture guess. Safari and Firefox don't expose it, so Apple Silicon is the default. */
export function useDetectedArch(): [Arch, (a: Arch) => void] {
  const [arch, setArch] = useState<Arch>('arm64');
  useEffect(() => {
    const uad = (navigator as Navigator & { userAgentData?: { getHighEntropyValues?: (h: string[]) => Promise<{ architecture?: string }> } }).userAgentData;
    uad?.getHighEntropyValues?.(['architecture'])
      .then((v) => { if (v.architecture === 'x86') setArch('x86_64'); })
      .catch(() => {});
  }, []);
  return [arch, setArch];
}

/** Verified fallback first, upgraded to the live manifest when it validates. */
export function useRelease(arch: Arch): ReleaseInfo {
  const [release, setRelease] = useState<ReleaseInfo>(() => fallbackRelease(arch));
  useEffect(() => {
    let alive = true;
    setRelease(fallbackRelease(arch));
    loadManifest().then((data) => {
      const live = parseLiveManifest(data, arch);
      if (alive && live) setRelease(live);
    });
    return () => { alive = false; };
  }, [arch]);
  return release;
}
