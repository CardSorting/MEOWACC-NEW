// [LAYER: UI]
'use client';

import { useEffect, useRef, useState } from 'react';
import { Icon } from '@/components/Icon';
import { MeowMark } from '@/components/studio/MeowMark';
import { ARCH_LABEL } from '@/releases/heav3ns-code/release';
import { useReleaseContext } from './ReleaseContext';
import { clamp, easeOut, useReducedMotion } from './motion';

/** Anime cold open -> MEOWACC spectacle hero, mirroring the launch film's opening beat. */
export function CodeHero() {
  const { arch, release } = useReleaseContext();
  const reduced = useReducedMotion();
  const [skip, setSkip] = useState(false);
  const [tilt, setTilt] = useState(0);
  const winRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    try {
      if (new URLSearchParams(window.location.search).get('intro') === '0' || window.location.hash) setSkip(true);
      else if (sessionStorage.getItem('ma001-meowacc-intro')) setSkip(true);
      else sessionStorage.setItem('ma001-meowacc-intro', '1');
    } catch { /* storage unavailable */ }
  }, []);

  useEffect(() => {
    let raf = 0;
    const update = () => { raf = 0; setTilt(clamp(window.scrollY / (window.innerHeight * 0.75))); };
    const onScroll = () => { if (!raf) raf = requestAnimationFrame(update); };
    update();
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => { window.removeEventListener('scroll', onScroll); cancelAnimationFrame(raf); };
  }, []);

  const t = reduced ? 1 : easeOut(tilt);
  const windowStyle = {
    transform: `perspective(1800px) rotateX(${(1 - t) * 24}deg) translateY(${(1 - t) * 38}px) scale(${0.91 + t * 0.09})`,
  };

  return (
    <section className={`hero ${skip || reduced ? 'hero--resolved' : ''}`} aria-labelledby="hero-title">
      <div className="hero__glow" aria-hidden="true" />
      <div className="hero__rays" aria-hidden="true" />
      <div className="cold" aria-hidden="true">
        <p className="cold__line"><span className="cold__prompt">❯</span> Agents can write code now.</p>
        <p className="cold__word cold__word--1">Fast.</p>
        <p className="cold__word cold__word--2">Fearless.</p>
        <p className="cold__word cold__word--3">Unsupervised.</p>
        <p className="cold__problem">Time to <span>accelerate.</span></p>
        <span className="cold__flash" />
      </div>

      <div className="hero__stage">
        <p className="hero__stamp"><MeowMark size={22} inverse /> MA-001 · Published by MEOW/ACC</p>
        <div className="hero__mark">
          <span className="hero__ring hero__ring--1" aria-hidden="true" />
          <span className="hero__ring hero__ring--2" aria-hidden="true" />
          <img src="/releases/meowacc/meowacc-logo.png" alt="MEOWACC nekomimi chibi mascot" width={136} height={136} />
        </div>
        <h1 id="hero-title" className="hero__title">
          MEOW<span className="hero__title-acc">ACC</span>
          <span className="visually-hidden"> — your accelerated nekomimi coding cockpit</span>
        </h1>
        <p className="hero__tag" aria-hidden="true">The native <b>macOS</b> surgical cockpit for autonomous engineering.</p>
        <p className="hero__lede">
          Stop babysitting agents in a browser tab. Command parallel swarms on your own Apple Silicon across 65+ providers and your existing ChatGPT, Claude &amp; Gemini subscriptions at 0% token markup. Free forever in VS Code (MEOWACC-VS Classic), or $8/mo annual for the signed Swift/AppKit Mac cockpit.
        </p>
        <div className="hero__actions">
          <a className="btn btn--meow btn--xl" href={release.dmg.url}>
            <Icon name="apple" size={20} /> Download Native Mac
          </a>
          <a className="btn btn--cyan-ghost btn--xl" href="/pricing">
            Native ($8/mo) vs. Free Classic ($0)
          </a>
        </div>
        <p className="hero__meta">
          v{release.version} · {ARCH_LABEL[arch]}{release.dmg.size ? ` · ${release.dmg.size}` : ''} · macOS {release.minSystemVersion}+ · Signed &amp; notarized ·{' '}
          <a href="#install">Intel, ZIP, terminal &amp; SHA-256</a>
        </p>
      </div>

      <div className="hero__window" ref={winRef} style={windowStyle}>
        <img
          src="/releases/meowacc/01-workspace.webp"
          width={1586}
          height={992}
          alt="The MEOWACC workspace: nekomimi chibi pilot asking what you would like to accelerate, conversations sidebar, live prompt composer, and Walkthrough task context panel"
        />
      </div>
    </section>
  );
}
