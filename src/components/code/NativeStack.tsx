'use client';

import { useRef } from 'react';
import { clamp, easeOut, useEnterProgress, useReducedMotion } from './motion';

const STACK = [
  { src: '/releases/heav3ns-code/07-welcome.webp', alt: 'Welcome to your workspace: give LUMI a task, keep your project in view, stay in control' },
  { src: '/releases/heav3ns-code/06-projects.webp', alt: 'Your projects: pinned and recent workspaces with an Open existing workspace button' },
  { src: '/releases/heav3ns-code/05-changes.webp', alt: 'Changes tab showing a reviewed diff of NavigationSidebar.swift after LUMI finished' },
  { src: '/releases/heav3ns-code/02-symbols.webp', alt: 'Code tab with the outline of WorkspaceWindow and a read-only source view' },
];

// Fanned resting positions: x offset (% of card width), y (px), rotateY, z
const FAN = [[-1.05, 30, 22, -180], [-0.36, -10, 10, -60], [0.36, 10, -10, -60], [1.05, -20, -22, -180]];

export function NativeStack() {
  const ref = useRef<HTMLElement>(null);
  const reduced = useReducedMotion();
  const raw = useEnterProgress(ref);
  const p = reduced ? 1 : easeOut(clamp((raw - 0.15) / 0.65));
  const capB = raw > 0.72 || reduced;

  return (
    <section ref={ref} className="stack" aria-labelledby="stack-title">
      <div className="stack__head">
        <h2 id="stack-title" className="kin kin--center stack__title">
          <span className={`stack__cap ${capB ? '' : 'is-on'}`}>Pure Swift. Pure AppKit.</span>
          <span className={`stack__cap ${capB ? 'is-on' : ''}`}>Native to the <span className="kin__accent">bone.</span></span>
        </h2>
        <p className="stack__lede">System type, semantic colours, real macOS windows, focus and keyboard behaviour. Four independent workspace windows, one process.</p>
      </div>
      <div className="stack__stage">
        {STACK.map((s, i) => {
          const [x, y, ry, z] = FAN[i];
          return (
            <figure key={s.src} className="stack__card" style={{
              transform: `translateX(${x * 100 * p}%) translateY(${(1 - p) * 220 + y * p}px) translateZ(${z * p}px) rotateY(${ry * p}deg) rotateX(${(1 - p) * 30}deg)`,
              opacity: clamp(p * 3 - i * 0.4), zIndex: i < 2 ? i : 3 - i + 2,
            }}>
              <img src={s.src} alt={s.alt} width={1586} height={992} loading="lazy" />
            </figure>
          );
        })}
      </div>
    </section>
  );
}
