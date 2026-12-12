// [LAYER: UI]
'use client';

import { useEffect, useRef, useState } from 'react';
import { usePathname } from 'next/navigation';

/**
 * Hairline 2.5px top route transition bar (GitHub/Linear/Vercel pattern):
 * - Only becomes visible if navigation takes >65ms (zero flash on instant transitions)
 * - Completes and fades smoothly as soon as the new route commits.
 */
export function RouteProgressBar() {
  const pathname = usePathname();
  const [phase, setPhase] = useState<'idle' | 'loading' | 'done'>('idle');
  const delayTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const doneTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    const clearTimers = () => {
      if (delayTimer.current) {
        clearTimeout(delayTimer.current);
        delayTimer.current = null;
      }
      if (doneTimer.current) {
        clearTimeout(doneTimer.current);
        doneTimer.current = null;
      }
    };

    const onClick = (e: MouseEvent) => {
      if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) {
        return;
      }
      const anchor = (e.target as HTMLElement | null)?.closest('a[href]') as HTMLAnchorElement | null;
      if (!anchor || anchor.target === '_blank' || anchor.hasAttribute('download')) return;
      const rawHref = anchor.getAttribute('href') ?? '';
      if (!rawHref.startsWith('/') || rawHref.startsWith('//')) return;
      const nextPath = rawHref.split(/[?#]/)[0] || '/';
      if (nextPath === window.location.pathname) return;

      clearTimers();
      delayTimer.current = setTimeout(() => {
        setPhase('loading');
      }, 65);
    };

    document.addEventListener('click', onClick, true);
    return () => {
      document.removeEventListener('click', onClick, true);
      clearTimers();
    };
  }, []);

  useEffect(() => {
    if (delayTimer.current) {
      clearTimeout(delayTimer.current);
      delayTimer.current = null;
    }
    setPhase((prev) => {
      if (prev === 'loading') {
        doneTimer.current = setTimeout(() => setPhase('idle'), 220);
        return 'done';
      }
      return 'idle';
    });
  }, [pathname]);

  if (phase === 'idle') return null;

  return (
    <div
      className={`route-progress-bar is-${phase}`}
      aria-hidden="true"
    />
  );
}
