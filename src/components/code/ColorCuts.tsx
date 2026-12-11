'use client';

import { useRef } from 'react';
import { useInViewOnce } from './motion';

const CUTS = [
  { tone: 'ink', lines: ['Bring your', 'own model.'], body: 'Sign in with ChatGPT if you like, or pick your existing provider and model from the workspace. You choose.' },
  { tone: 'ultra', lines: ['Signed.', 'Notarized.', 'Stapled.'], body: 'Developer ID signed builds for Apple Silicon and Intel, verified by Gatekeeper and kept current through signed Sparkle updates.' },
  { tone: 'ivory', lines: ['Your keys.', 'Your machine.', 'Your call.'], body: 'Execution, credentials and permissions stay in the local runtime that ships inside the app. The interface presents; the runtime owns.' },
] as const;

function Cut({ tone, lines, body }: (typeof CUTS)[number]) {
  const ref = useRef<HTMLDivElement>(null);
  const live = useInViewOnce(ref, 0.45);
  return (
    <div ref={ref} className={`cut cut--${tone} ${live ? 'is-live' : ''}`}>
      <div className="cut__inner">
        <h2 className="cut__title">
          {lines.map((l, i) => <span key={l} className="cut__line" style={{ ['--i' as string]: i }}>{l}</span>)}
        </h2>
        <p className="cut__body">{body}</p>
      </div>
    </div>
  );
}

export function ColorCuts() {
  return <section className="cuts" aria-label="Principles">{CUTS.map((c) => <Cut key={c.tone} {...c} />)}</section>;
}
