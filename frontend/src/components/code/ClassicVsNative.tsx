// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useState } from 'react';
import { Icon } from '@/components/Icon';

type PlateId = 'doors' | 'cockpit';

const PLATES: Record<PlateId, { label: string; src: string; alt: string; caption: string }> = {
  doors: {
    label: 'Two Doors · One Engine',
    src: '/studio/two-doors-architecture-plate.jpg',
    alt: 'Obsidian isometric technical schematic showing MEOWACC-VS and Native Mac portals converging into the central HEAV3NS-MICRO Rust core feeding 65+ providers at 0% markup',
    caption: 'Shared .heav3ns WAL & SHA-256 CAS across MEOWACC-VS and Native Mac — Open Access on both.',
  },
  cockpit: {
    label: 'Posture · Rewind · Swarm',
    src: '/studio/surgical-cockpit-story.jpg',
    alt: 'Obsidian architectural triptych illustrating the 5-stop Posture rotary dial, smoked-glass SHA-256 Rewind checkpoint cassette, and parallel Swarm Pods inside a Seatbelt containment frame',
    caption: 'Operate, don’t autocomplete: 5-stop Shift+Tab autonomy, O(1) SHA-256 Rewind, and parallel Seatbelt-isolated Pods.',
  },
};

const CLASSIC_ITEMS = [
  'MEOWACC-VS extension inside VS Code + full heav3ns-micro CLI',
  'Same HEAV3NS-MICRO Rust engine: REWIND checkpoints, SPIDER & BROCCOLI',
  'Built-in free models + 0% markup on 65+ BYOK keys & your subscriptions',
  'Full Open Access: all 5 postures, Agent Swarm, Critical Review & cloud telemetry sync',
];

const NATIVE_ITEMS = [
  'Signed, notarized Swift/AppKit macOS cockpit — zero Electron overhead',
  'Up to 32 concurrent native Mac workspaces, Agent Swarm (Legion) & Auto-Review posture',
  'Double-Wrapped Computer Use (Wrapper A + B), Projects, Bots & Window Overlay',
  'Open Access with your free MEOW/ACC account — 0% token markup, zero subscription tiers',
];

export function ClassicVsNative() {
  const [plate, setPlate] = useState<PlateId>('doors');
  const activePlate = PLATES[plate];

  return (
    <section className="doors" aria-labelledby="doors-title">
      <div className="doors__inner">
        <div className="doors__head">
          <h2 id="doors-title" className="kin kin--center doors__title">
            Two doors. <span className="kin__accent">One Rust engine.</span>
          </h2>
          <p className="doors__lede">
            Run inside VS Code with MEOWACC-VS or step into the native macOS Swift/AppKit cockpit —
            both are Open Access with every MEOW/ACC feature unlocked and 0% token markup.
          </p>
          <div className="doors__switcher" role="tablist" aria-label="Architecture visual plates">
            {(Object.keys(PLATES) as PlateId[]).map((id) => (
              <button
                key={id}
                type="button"
                role="tab"
                aria-selected={plate === id}
                className={`doors__tab ${plate === id ? 'is-on' : ''}`}
                onClick={() => setPlate(id)}
              >
                {PLATES[id].label}
              </button>
            ))}
          </div>
        </div>

        <figure className="doors__blueprint">
          <img
            src={activePlate.src}
            alt={activePlate.alt}
            width={1344}
            height={756}
            loading="lazy"
          />
          <figcaption className="doors__blueprint-cap">{activePlate.caption}</figcaption>
        </figure>

        <div className="doors__grid">
          <article className="door-card door-card--classic">
            <div className="door-card__top">
              <span className="door-card__cat">MA-002 · VS CODE &amp; CLI</span>
              <span className="door-card__price">Open Access</span>
            </div>
            <h3 className="door-card__name">MEOWACC-VS</h3>
            <p className="door-card__sub">
              Stay in VS Code with full Open Access to every posture, Agent Swarm, and live MEOW/ACC sync.
            </p>
            <ul className="door-card__list">
              {CLASSIC_ITEMS.map((item) => (
                <li key={item}>
                  <Icon name="check" size={15} className="door-card__check" />
                  <span>{item}</span>
                </li>
              ))}
            </ul>
            <Link href="/auth?mode=signup" className="btn btn--cyan-ghost door-card__cta">
              Create Free Account <Icon name="arrow-right" size={16} />
            </Link>
          </article>

          <article className="door-card door-card--native">
            <div className="door-card__top">
              <span className="door-card__cat door-card__cat--native">MA-001 · NATIVE MACOS</span>
              <span className="door-card__price">Open Access</span>
            </div>
            <h3 className="door-card__name">MEOWACC Native Cockpit</h3>
            <p className="door-card__sub">
              Signed Swift/AppKit cockpit on Apple Silicon &amp; Intel — parallel Mac Pods, Agent
              Swarm, Projects, Bots, and Window Overlay unlocked with your free MEOW/ACC account.
            </p>
            <ul className="door-card__list">
              {NATIVE_ITEMS.map((item) => (
                <li key={item}>
                  <Icon name="check" size={15} className="door-card__check door-card__check--native" />
                  <span>{item}</span>
                </li>
              ))}
            </ul>
            <div className="door-card__actions">
              <Link href="/auth?mode=signup" className="btn btn--meow door-card__cta">
                Create Free Account <Icon name="arrow-right" size={16} />
              </Link>
            </div>
          </article>
        </div>
      </div>
    </section>
  );
}
