// [LAYER: UI]
'use client';

import { useEffect, useRef, useState } from 'react';
import { Icon } from '@/components/Icon';
import { clamp, easeInOut, seg, usePinProgress, useReducedMotion } from './motion';

interface Shot {
  src: string;
  alt: string;
  focus: { x: number; y: number; s: number };
  pilotImg: string;
  pilotMood: string;
}

const SHOTS: Shot[] = [
  {
    src: '/releases/meowacc/01-workspace.webp',
    alt: 'MEOWACC asking what you would like to accelerate, with the prompt composer ready in the workspace',
    focus: { x: 0.48, y: 0.88, s: 1.85 },
    pilotImg: '/releases/meowacc/meowacc-welcome.png',
    pilotMood: 'Ready to accelerate!',
  },
  {
    src: '/releases/meowacc/04-working.webp',
    alt: 'MEOWACC streaming SparklineRow.tsx edits at 164 tok/s while the Walkthrough tracks completed steps live',
    focus: { x: 0.85, y: 0.3, s: 1.95 },
    pilotImg: '/releases/meowacc/meowacc-coding.png',
    pilotMood: 'Typing overdrive! 164 tok/s',
  },
  {
    src: '/releases/meowacc/03-approval.webp',
    alt: 'MEOWACC Guardian pausing with Allow this operation for npm run verify:frontend and cargo test, offering Deny and Allow Once',
    focus: { x: 0.56, y: 0.44, s: 1.85 },
    pilotImg: '/releases/meowacc/meowacc-guardian.png',
    pilotMood: 'Shield up — your call!',
  },
];

const STEPS = [
  {
    title: 'Tell MEOWACC what you want.',
    body: 'Describe the outcome in your own words. Conversation leads the cockpit; real code and Joyzoning layers stay one click away.',
  },
  {
    title: 'Watch every step accelerate live.',
    body: 'The Walkthrough follows every edit, file touch, and KV-cache telemetry reading as it streams across your workspace.',
  },
  {
    title: 'Nothing ships without your yes.',
    body: 'Commands that touch your project pause at the Guardian shield. Allow once, allow for the session, or deny.',
  },
];

const PHASES: [number, number, number][] = [
  [0.04, 0.2, 0.31],
  [0.36, 0.5, 0.62],
  [0.67, 0.81, 1.01],
];

const AR = 1586 / 992;

function layerBox(FW: number, FH: number) {
  const LH = Math.max(FH, FW / AR);
  const LW = LH * AR;
  return { LW, LH, left: (FW - LW) / 2, top: (FH - LH) / 2 };
}

function camera(p: number, i: number, FW: number, FH: number) {
  const [a, b] = PHASES[i];
  const z = easeInOut(seg(p, a, b));
  const { LW, LH } = layerBox(FW, FH);
  const f = SHOTS[i].focus;
  const narrow = FW / FH < 1.2;
  const target = narrow ? Math.max(1.15, f.s * 0.8) : f.s;
  const s = 1 + (target - 1) * z;
  const maxX = Math.max(0, (LW * s - FW) / 2);
  const maxY = Math.max(0, (LH * s - FH) / 2);
  const pan = narrow ? Math.max(z, seg(p, a - 0.04, a)) : z;
  const tx = clamp(-(f.x - 0.5) * LW * s * (narrow ? pan : 1), -maxX, maxX);
  const ty = clamp(-(f.y - 0.5) * LH * s * (narrow ? pan : 1), -maxY, maxY);
  return `translate(${tx}px, ${ty}px) scale(${s})`;
}

export function ProductTheater() {
  const reduced = useReducedMotion();
  const pinRef = useRef<HTMLElement>(null);
  const frameRef = useRef<HTMLDivElement>(null);
  const p = usePinProgress(pinRef);
  const [approved, setApproved] = useState(false);
  const [size, setSize] = useState({ w: 1200, h: 750 });

  useEffect(() => {
    const el = frameRef.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setSize({ w: el.clientWidth, h: el.clientHeight }));
    ro.observe(el);
    return () => ro.disconnect();
  }, [reduced]);

  if (reduced) return <StaticTheater approved={approved} onApprove={() => setApproved(true)} />;

  const W = size.w;
  const H = size.h;
  const box = layerBox(W, H);
  const active = p < 0.335 ? 0 : p < 0.645 ? 1 : 2;
  const activeShot = SHOTS[active];

  const opacityFor = (i: number) => {
    if (i === 0) return 1 - seg(p, 0.31, 0.36);
    if (i === 1) return seg(p, 0.31, 0.36) * (1 - seg(p, 0.62, 0.67));
    return seg(p, 0.62, 0.67);
  };

  const jump = (i: number) => {
    const el = pinRef.current;
    if (!el) return;
    const travel = el.offsetHeight - window.innerHeight;
    const target = [0.22, 0.52, 0.84][i];
    window.scrollTo({ top: el.offsetTop + travel * target, behavior: 'smooth' });
  };

  const canApprove = p > 0.78;

  return (
    <section ref={pinRef} className="theater" aria-labelledby="theater-title">
      <h2 id="theater-title" className="visually-hidden">How MEOWACC works: tell, watch, approve</h2>
      <div className="theater__pin">
        <div className="theater__head">
          <ol className="steps" aria-label="Theater steps">
            {['Tell', 'Watch', 'Approve'].map((label, i) => (
              <li key={label}>
                <button
                  type="button"
                  className={`steps__btn ${active === i ? 'is-on' : ''}`}
                  aria-current={active === i ? 'step' : undefined}
                  onClick={() => jump(i)}
                >
                  <span className="steps__n">{i + 1}</span>
                  {label}
                </button>
              </li>
            ))}
          </ol>

          <div className="theater__captions" aria-live="polite">
            {STEPS.map((s, i) => (
              <div key={s.title} className={`theater__cap ${active === i ? 'is-on' : ''}`} aria-hidden={active !== i}>
                <p className="theater__title">{s.title}</p>
                <p className="theater__body">{s.body}</p>
              </div>
            ))}
          </div>

          <div className="theater__pilot" aria-hidden="true">
            <img src={activeShot.pilotImg} alt="" width={54} height={54} />
            <div>
              <b>MEOWACC Pilot</b>
              <span>{approved && active === 2 ? 'Approved! Running checks' : activeShot.pilotMood}</span>
            </div>
          </div>
        </div>

        <div className="theater__frame" ref={frameRef}>
          {SHOTS.map((shot, i) => (
            <div
              key={shot.src}
              className="theater__layer"
              style={{
                opacity: opacityFor(i),
                transform: camera(p, i, W, H),
                zIndex: i,
                width: box.LW,
                height: box.LH,
                left: box.left,
                top: box.top,
              }}
            >
              <img src={shot.src} alt={shot.alt} width={1586} height={992} loading={i === 0 ? 'eager' : 'lazy'} />
              {i === 2 && (
                <button
                  type="button"
                  className={`allow-hit ${canApprove ? 'is-live' : ''} ${approved ? 'is-done' : ''}`}
                  tabIndex={canApprove ? 0 : -1}
                  aria-label={approved ? 'Allowed once' : 'Allow Once: try it'}
                  onClick={() => setApproved(true)}
                  disabled={approved}
                >
                  {approved ? <><Icon name="check" size={12} /> Allowed</> : null}
                </button>
              )}
            </div>
          ))}
          {canApprove && !approved && (
            <div className="theater__hint" aria-hidden="true">
              Go ahead, click <b>Allow Once</b>.
            </div>
          )}
        </div>
        <div className={`theater__toast ${approved ? 'is-on' : ''}`} role="status">
          <Icon name="check" size={16} /> Allowed once. Only this verification command runs; MEOWACC keeps accelerating.
        </div>
      </div>
    </section>
  );
}

function StaticTheater({ approved, onApprove }: { approved: boolean; onApprove: () => void }) {
  return (
    <section className="theater-static" aria-labelledby="theater-title">
      <h2 id="theater-title" className="visually-hidden">How MEOWACC works: tell, watch, approve</h2>
      {STEPS.map((s, i) => (
        <figure key={s.title} className="theater-static__item">
          <figcaption>
            <p className="theater__title">{s.title}</p>
            <p className="theater__body">{s.body}</p>
          </figcaption>
          <img src={SHOTS[i].src} alt={SHOTS[i].alt} width={1586} height={992} loading="lazy" />
          {i === 2 && (
            <button type="button" className="btn btn--meow" onClick={onApprove} disabled={approved}>
              {approved ? 'Allowed once' : 'Allow Once'}
            </button>
          )}
        </figure>
      ))}
    </section>
  );
}
