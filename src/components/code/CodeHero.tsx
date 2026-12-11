'use client';

import { useEffect, useRef, useState } from 'react';
import { Icon } from '@/components/Icon';
import { MeowMark } from '@/components/studio/MeowMark';
import { ARCH_LABEL } from '@/releases/heav3ns-code/release';
import { useReleaseContext } from './ReleaseContext';
import { clamp, easeOut, useReducedMotion } from './motion';

/** Cold open → logo resolve, compressed from the launch film's first eleven seconds. */
export function CodeHero() {
  const { arch, release } = useReleaseContext();
  const reduced = useReducedMotion();
  const [skip, setSkip] = useState(false);
  const [tilt, setTilt] = useState(0);
  const winRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    // Play the cold open once per session; later visits land on the resolved hero.
    try {
      if (new URLSearchParams(window.location.search).get('intro') === '0' || window.location.hash) setSkip(true);
      else if (sessionStorage.getItem('ma001-intro')) setSkip(true);
      else sessionStorage.setItem('ma001-intro', '1');
    } catch { /* storage unavailable: play it */ }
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
    transform: `perspective(1800px) rotateX(${(1 - t) * 26}deg) translateY(${(1 - t) * 40}px) scale(${0.9 + t * 0.1})`,
  };

  return (
    <section className={`hero ${skip || reduced ? 'hero--resolved' : ''}`} aria-labelledby="hero-title">
      <div className="hero__glow" aria-hidden="true" />
      <div className="cold" aria-hidden="true">
        <p className="cold__line"><span className="cold__prompt">❯</span> Agents can write code now.</p>
        <p className="cold__word cold__word--1">Fast.</p>
        <p className="cold__word cold__word--2">Tireless.</p>
        <p className="cold__word cold__word--3">Unsupervised.</p>
        <p className="cold__problem">That’s the <span>problem.</span></p>
        <span className="cold__flash" />
      </div>

      <div className="hero__stage">
        <p className="hero__stamp"><MeowMark size={22} inverse /> MA-001 · Published by MEOW/ACC</p>
        <div className="hero__mark">
          <span className="hero__ring hero__ring--1" aria-hidden="true" />
          <span className="hero__ring hero__ring--2" aria-hidden="true" />
          <img src="/releases/heav3ns-code/app-icon.svg" alt="" width={120} height={120} />
        </div>
        <h1 id="hero-title" className="hero__title">
          HEAV3NS<span className="hero__dash">-</span>CODE
          <span className="visually-hidden"> — a native workspace for LUMI</span>
        </h1>
        <p className="hero__tag" aria-hidden="true">A native workspace for <b>LUMI</b>.</p>
        <p className="hero__lede">Agents can write code now, fast and unsupervised. HEAV3NS-CODE is the cockpit for that: tell LUMI what you want, watch every step, and approve before anything ships.</p>
        <div className="hero__actions">
          <a className="btn btn--ultra btn--xl" href={release.dmg.url}>
            <Icon name="apple" size={20} /> Download for macOS
          </a>
          <a className="btn btn--ghost-ink btn--xl" href="#film"><Icon name="play" size={16} /> Watch the film</a>
        </div>
        <p className="hero__meta">
          v{release.version} · {ARCH_LABEL[arch]}{release.dmg.size ? ` · ${release.dmg.size}` : ''} · macOS {release.minSystemVersion}+ · Signed &amp; notarized ·{' '}
          <a href="#install">Intel, ZIP and terminal install</a>
        </p>
      </div>

      <div className="hero__window" ref={winRef} style={windowStyle}>
        <img src="/releases/heav3ns-code/01-workspace.webp" width={1586} height={992}
          alt="The HEAV3NS-CODE workspace: conversations on the left, LUMI asking what you would like to work on, and the task context panel on the right" />
      </div>
    </section>
  );
}
