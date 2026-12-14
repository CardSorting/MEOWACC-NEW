// [LAYER: UI]
'use client';

import { useRef } from 'react';
import { useInViewOnce } from './motion';

const CUTS = [
  {
    tone: 'ink',
    lines: ['65+ providers.', 'Bring your own model.'],
    body: 'Route across direct frontier labs, subscription engines, fast multi-model routers, or local $0/tok Ollama & vLLM runtimes. Switch models mid-session without breaking flow.',
  },
  {
    tone: 'pink',
    lines: ['Signed.', 'Notarized.', 'Stapled.'],
    body: 'Developer ID signed builds for Apple Silicon and Intel, verified by Gatekeeper with published SHA-256 digests and signed Sparkle updates.',
  },
  {
    tone: 'ivory',
    lines: ['Your keys.', 'Your machine.', 'Your call.'],
    body: 'Execution, credentials, and permissions stay inside the local Rust DAG runtime on your machine. Zero-PII telemetry ships counts and cache ratios — never your source code or secrets.',
  },
] as const;

function Cut({ tone, lines, body }: (typeof CUTS)[number]) {
  const ref = useRef<HTMLDivElement>(null);
  const live = useInViewOnce(ref, 0.45);
  return (
    <div ref={ref} className={`cut cut--${tone} ${live ? 'is-live' : ''}`}>
      <div className="cut__inner">
        <h2 className="cut__title">
          {lines.map((l, i) => (
            <span key={l} className="cut__line" style={{ ['--i' as string]: i }}>
              {l}
            </span>
          ))}
        </h2>
        <p className="cut__body">{body}</p>
      </div>
    </div>
  );
}

export function ColorCuts() {
  return (
    <section className="cuts" aria-label="MEOWACC principles">
      {CUTS.map((c) => (
        <Cut key={c.tone} {...c} />
      ))}
    </section>
  );
}
