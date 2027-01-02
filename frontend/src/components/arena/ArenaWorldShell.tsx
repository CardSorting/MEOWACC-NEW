// [LAYER: UI]
'use client';

import type { ReactNode } from 'react';
import Link from 'next/link';
import { Icon } from '../Icon';

type ArenaRouteTab = 'overview' | 'shuttles' | 'leaderboard' | 'cli' | 'methodology';

const ARENA_TABS: ReadonlyArray<{ id: ArenaRouteTab; href: string; label: string }> = [
  { id: 'overview', href: '/arena', label: 'Overview' },
  { id: 'shuttles', href: '/arena/shuttles', label: 'Book a Shuttle' },
  { id: 'leaderboard', href: '/arena/leaderboard', label: 'Leaderboard' },
  { id: 'cli', href: '/arena/cli', label: 'CLI & Status' },
  { id: 'methodology', href: '/arena/methodology', label: 'How It Works' },
];

function ArenaSpireMark() {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <path d="M12 2L17.5 13.5L12 11L6.5 13.5L12 2Z" fill="#f59e0b" />
      <path d="M12 13.5L16 21H8L12 13.5Z" fill="#f7faff" fillOpacity="0.88" />
    </svg>
  );
}

export function ArenaWorldShell({
  active,
  children,
}: {
  active: ArenaRouteTab;
  children: ReactNode;
}) {
  return (
    <>
      <nav className="arena-subnav" aria-label="Agent Arena section navigation">
        <div className="arena-subnav__inner">
          <Link href="/arena" className="arena-subnav__brand">
            <ArenaSpireMark />
            <span className="arena-subnav__tag">MA-003</span>
            <span>AGENT ARENA</span>
          </Link>

          <div className="arena-subnav__tabs">
            {ARENA_TABS.map((tab) => {
              const isActive = tab.id === active;
              return (
                <Link
                  key={tab.id}
                  href={tab.href}
                  aria-current={isActive ? 'page' : undefined}
                  className={`arena-subnav__tab${isActive ? ' arena-subnav__tab--active' : ''}`}
                >
                  {tab.label}
                </Link>
              );
            })}
          </div>

          <Link href="/arena/shuttles" className="arena-subnav__cta">
            <span>Reserve Slot</span>
            <Icon name="arrow-right" size={14} />
          </Link>
        </div>
      </nav>
      {children}
    </>
  );
}
