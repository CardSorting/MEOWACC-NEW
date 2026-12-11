'use client';

import { useEffect, useRef, useState } from 'react';
import { Icon } from '@/components/Icon';
import { clamp, easeInOut, seg, usePinProgress, useReducedMotion } from './motion';

interface Shot { src: string; alt: string; focus: { x: number; y: number; s: number } }

const SHOTS: Shot[] = [
  { src: '/releases/heav3ns-code/01-workspace.webp', alt: 'LUMI asks what you would like to work on; the composer holds the request “Help me make the sidebar clearer.”', focus: { x: 0.45, y: 0.87, s: 1.9 } },
  { src: '/releases/heav3ns-code/04-working.webp', alt: 'LUMI working: the Walkthrough marks “Read the request” and “Inspect workspace files” done, with “Adjust navigation spacing” in progress', focus: { x: 0.87, y: 0.31, s: 2.0 } },
  { src: '/releases/heav3ns-code/03-approval.webp', alt: 'LUMI pauses with “Allow this operation?” for the command git diff --stat, offering Deny and Allow Once', focus: { x: 0.47, y: 0.53, s: 1.85 } },
];

const STEPS = [
  { title: 'Tell LUMI what you want.', body: 'Describe the outcome in your own words. Conversation leads the workspace; the code stays one click away.' },
  { title: 'Watch every step, live.', body: 'The Walkthrough follows the work as it happens: what LUMI read, what it’s changing, and what it checks next.' },
  { title: 'Nothing ships without your yes.', body: 'Commands that touch your project wait for you. Allow once, allow for the session, or deny.' },
];

// Phase windows on the pin's 0→1 progress: [zoom-in start, zoom-in end, crossfade-out start]
const PHASES: [number, number, number][] = [[0.04, 0.2, 0.31], [0.36, 0.5, 0.62], [0.67, 0.81, 1.01]];

const AR = 1586 / 992;

/** Layer box keeps the screenshot's aspect and covers the frame; the camera pans and zooms inside it. */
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
  const narrow = FW / FH < 1.2; // portrait frame: the crop already magnifies
  const target = narrow ? Math.max(1.15, f.s * 0.8) : f.s;
  const s = 1 + (target - 1) * z;
  const maxX = Math.max(0, (LW * s - FW) / 2);
  const maxY = Math.max(0, (LH * s - FH) / 2);
  // On a portrait frame, pan toward the focus even before zooming.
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

  const canApprove = p > 0.8;

  return (
    <section ref={pinRef} className="theater" aria-labelledby="theater-title">
      <h2 id="theater-title" className="visually-hidden">How HEAV3NS-CODE works: tell, watch, approve</h2>
      <div className="theater__pin">
        <div className="theater__head">
          <ol className="steps" aria-label="Theater steps">
            {['Tell', 'Watch', 'Approve'].map((label, i) => (
              <li key={label}>
                <button type="button" className={`steps__btn ${active === i ? 'is-on' : ''}`} aria-current={active === i ? 'step' : undefined} onClick={() => jump(i)}>
                  <span className="steps__n">{i + 1}</span>{label}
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
        </div>

        <div className="theater__frame" ref={frameRef}>
          {SHOTS.map((shot, i) => (
            <div key={shot.src} className="theater__layer" style={{ opacity: opacityFor(i), transform: camera(p, i, W, H), zIndex: i, width: box.LW, height: box.LH, left: box.left, top: box.top }}>
              <img src={shot.src} alt={shot.alt} width={1586} height={992} loading={i === 0 ? 'eager' : 'lazy'} />
              {i === 2 && (
                <button type="button" className={`allow-hit ${canApprove ? 'is-live' : ''} ${approved ? 'is-done' : ''}`}
                  tabIndex={canApprove ? 0 : -1} aria-label={approved ? 'Allowed once' : 'Allow Once: try it'}
                  onClick={() => setApproved(true)} disabled={approved}>
                  {approved ? <><Icon name="check" size={12} /> Allowed</> : null}
                </button>
              )}
            </div>
          ))}
          {canApprove && !approved && <div className="theater__hint" aria-hidden="true">Go ahead, press <b>Allow Once</b>.</div>}
        </div>
        <div className={`theater__toast ${approved ? 'is-on' : ''}`} role="status">
          <Icon name="check" size={16} /> Allowed once. Only this operation runs; LUMI keeps going.
        </div>
      </div>
    </section>
  );
}

function StaticTheater({ approved, onApprove }: { approved: boolean; onApprove: () => void }) {
  return (
    <section className="theater-static" aria-labelledby="theater-title">
      <h2 id="theater-title" className="visually-hidden">How HEAV3NS-CODE works: tell, watch, approve</h2>
      {STEPS.map((s, i) => (
        <figure key={s.title} className="theater-static__item">
          <figcaption><p className="theater__title">{s.title}</p><p className="theater__body">{s.body}</p></figcaption>
          <img src={SHOTS[i].src} alt={SHOTS[i].alt} width={1586} height={992} loading="lazy" />
          {i === 2 && (
            <button type="button" className="btn btn--ultra" onClick={onApprove} disabled={approved}>
              {approved ? 'Allowed once' : 'Allow Once'}
            </button>
          )}
        </figure>
      ))}
    </section>
  );
}
