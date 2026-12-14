// [LAYER: UI]
'use client';

import { useMemo, useRef } from 'react';
import { useInViewOnce } from './motion';

function rng(seed: number) {
  return () => {
    seed = (seed * 1664525 + 1013904223) % 4294967296;
    return seed / 4294967296;
  };
}

const RINGS = [
  { r: 60, n: 5, c: '#64d2ff' },
  { r: 125, n: 9, c: '#ff2d8d' },
  { r: 190, n: 13, c: '#a9b9ff' },
  { r: 250, n: 8, c: '#30d158' },
];

/** Illustrative Joyzoning import graph: files arranged in rings with imports pointing inward and no cycles. */
function ImportGraph({ live }: { live: boolean }) {
  const { nodes, edges } = useMemo(() => {
    const r = rng(42);
    const nodes = RINGS.flatMap((ring, zi) =>
      Array.from({ length: ring.n }, (_, k) => {
        const a = (k / ring.n) * Math.PI * 2 + zi * 0.7;
        return { zi, x: Math.cos(a) * ring.r, y: Math.sin(a) * ring.r, c: ring.c };
      }),
    );
    const edges: { x1: number; y1: number; x2: number; y2: number; c: string; d: number }[] = [];
    nodes.forEach((n) => {
      if (n.zi === 0) return;
      const inner = nodes.filter((m) => m.zi === n.zi - 1 || (n.zi > 1 && m.zi === n.zi - 2));
      for (let k = 0; k < 2; k++) {
        let best = inner[0];
        let bd = Infinity;
        for (let q = 0; q < 5; q++) {
          const m = inner[Math.floor(r() * inner.length)];
          const d = Math.hypot(m.x - n.x, m.y - n.y);
          if (d < bd) {
            bd = d;
            best = m;
          }
        }
        edges.push({ x1: n.x, y1: n.y, x2: best.x, y2: best.y, c: n.c, d: r() });
      }
    });
    return { nodes, edges };
  }, []);

  return (
    <svg
      className={`graph ${live ? 'is-live' : ''}`}
      viewBox="-290 -290 580 580"
      role="img"
      aria-label="Illustrative Joyzoning import graph: files arranged in concentric rings with imports pointing inward and zero cycles"
    >
      {RINGS.map((ring) => (
        <circle
          key={ring.r}
          r={ring.r}
          className="graph__ring"
          style={{ stroke: ring.c, ['--len' as string]: 2 * Math.PI * ring.r }}
        />
      ))}
      {edges.map((e, i) => {
        const len = Math.hypot(e.x2 - e.x1, e.y2 - e.y1);
        return (
          <line
            key={i}
            x1={e.x1}
            y1={e.y1}
            x2={e.x2}
            y2={e.y2}
            className="graph__edge"
            style={{ stroke: e.c, ['--len' as string]: len, ['--d' as string]: `${0.6 + e.d * 0.9}s` }}
          />
        );
      })}
      {nodes.map((n, i) => (
        <circle
          key={i}
          cx={n.x}
          cy={n.y}
          r={n.zi === 3 ? 7 : 5}
          fill={n.c}
          className="graph__node"
          style={{ ['--d' as string]: `${0.3 + n.zi * 0.18 + (i % 7) * 0.03}s` }}
        />
      ))}
      <circle r="9" fill="#f7faff" />
    </svg>
  );
}

export function Inspect() {
  const ref = useRef<HTMLElement>(null);
  const live = useInViewOnce(ref, 0.3);
  return (
    <section ref={ref} className="inspect" aria-labelledby="inspect-title">
      <div className="inspect__inner">
        <div className="inspect__copy">
          <h2 id="inspect-title" className="kin">
            See the shape<br />
            <span className="kin__accent">of your code.</span>
          </h2>
          <p className="inspect__lede">
            MEOWACC Inspect puts files, outlines, 5-zone Joyzoning boundaries, and recorded run evidence in one read-only panel. Spider checks syntax, local imports, and dependency cycles before bad architecture ever lands.
          </p>
          <ul className={`chips ${live ? 'is-live' : ''}`}>
            <li>Read-only by design</li>
            <li>5-Zone Joyzoning</li>
            <li>Import edges</li>
            <li>Zero-cycle gate</li>
          </ul>
        </div>
        <div className="inspect__visual">
          <figure className="inspect__shot">
            <img
              src="/releases/meowacc/02-symbols.webp"
              width={1586}
              height={992}
              loading="lazy"
              alt="The Code tab in MEOWACC: read-only source view of studio_service.rs, symbol outline, and Spider Joyzoning architecture pass"
            />
          </figure>
          <div className="inspect__graph">
            <ImportGraph live={live} />
            <p className="inspect__graph-cap">Illustrative Joyzoning ring graph</p>
          </div>
        </div>
      </div>
    </section>
  );
}
