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
    alt: 'Obsidian isometric technical schematic showing Classic ($0) and Native Mac ($8/mo) portals converging into the central HEAV3NS-MICRO Rust core feeding 65+ providers at 0% markup',
    caption: 'Shared .heav3ns WAL & SHA-256 CAS across MEOWACC-VS Classic ($0) and Native Mac ($8/mo).',
  },
  cockpit: {
    label: 'Posture · Rewind · Swarm',
    src: '/studio/surgical-cockpit-story.jpg',
    alt: 'Obsidian architectural triptych illustrating the 5-stop Posture rotary dial, smoked-glass SHA-256 Rewind checkpoint cassette, and 4 parallel Swarm Pods inside a Seatbelt containment frame',
    caption: 'Operate, don’t autocomplete: 5-stop Shift+Tab autonomy, O(1) SHA-256 Rewind, and 4 Seatbelt-isolated Mac Pods.',
  },
};

const CLASSIC_ITEMS = [
  'MEOWACC-VS extension inside VS Code + full heav3ns-micro CLI',
  'Same HEAV3NS-MICRO Rust engine: REWIND checkpoints, SPIDER & BROCCOLI',
  'Built-in free models + 0% markup on 65+ BYOK keys & your subscriptions',
  'Cancel Native anytime and drop straight back into Classic with all history',
];

const NATIVE_ITEMS = [
  'Signed, notarized Swift/AppKit macOS cockpit — zero Electron overhead',
  '4 concurrent native Mac Pods, Agent Swarm (Legion) & Auto-Review posture',
  'Double-Wrapped Computer Use (Wrapper A + B) & Sparkle auto-updates',
  'Founding rate ($8/mo annual · $10/mo monthly) — 96.8% funds direct craft',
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
            Start free forever inside VS Code with MEOWACC-VS Classic, or step into the native
            macOS cockpit for $8/mo annual to unlock multi-Pod swarms and directly fund zero-bloat
            engineering — with 0% token markup on both.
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
              <span className="door-card__price">$0 <span>forever</span></span>
            </div>
            <h3 className="door-card__name">MEOWACC-VS Classic</h3>
            <p className="door-card__sub">
              Stay in the editor you already use. Zero credit card, zero cloud-VM tax, zero lock-in.
            </p>
            <ul className="door-card__list">
              {CLASSIC_ITEMS.map((item) => (
                <li key={item}>
                  <Icon name="check" size={15} className="door-card__check" />
                  <span>{item}</span>
                </li>
              ))}
            </ul>
            <Link href="/auth?mode=signup&plan=solo&interval=annual" className="btn btn--cyan-ghost door-card__cta">
              Start Free Classic ($0) <Icon name="arrow-right" size={16} />
            </Link>
          </article>

          <article className="door-card door-card--native">
            <div className="door-card__top">
              <span className="door-card__cat door-card__cat--native">MA-001 · NATIVE MACOS</span>
              <span className="door-card__price">$8<span>/mo annual</span></span>
            </div>
            <h3 className="door-card__name">MEOWACC Native Cockpit</h3>
            <p className="door-card__sub">
              $96/yr ($10/mo billed monthly). Half the cost of Electron AI IDEs, craft-funded for
              long-term Apple notarization &amp; 65-provider maintenance.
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
              <Link href="/auth?mode=signup&plan=native&interval=annual" className="btn btn--meow door-card__cta">
                Get Native Mac ($8/mo) <Icon name="arrow-right" size={16} />
              </Link>
              <Link href="/pricing" className="doors__team-link">
                Scaling a team? Flat Small Studio ($39/mo for 15 seats) <Icon name="arrow-up-right" size={14} />
              </Link>
            </div>
          </article>
        </div>
      </div>
    </section>
  );
}
