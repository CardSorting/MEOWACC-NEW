// [LAYER: UI]
'use client';

import type { ReactNode } from 'react';
import Link from 'next/link';
import { AstralStarIcon } from './ChessEmblems';

export type ChessRealmSection = 'sanctuary' | 'leaderboard' | 'characters' | 'matches' | 'codex';

const REALM_TABS: ReadonlyArray<{ id: ChessRealmSection; href: string; label: string }> = [
  { id: 'sanctuary', href: '/chess', label: 'Sanctuary' },
  { id: 'leaderboard', href: '/chess/leaderboard', label: 'Hall of Ranks' },
  { id: 'characters', href: '/chess/characters', label: 'Order of Six' },
  { id: 'matches', href: '/chess/matches', label: 'Match Archive' },
  { id: 'codex', href: '/chess/codex', label: 'Astral Codex' },
];

export function ChessWorldShell({
  active,
  children,
}: {
  active: ChessRealmSection;
  children: ReactNode;
}) {
  return (
    <div className="cw-realm">
      <nav className="cw-subnav" aria-label="Nocturne Chess World navigation">
        <div className="cw-subnav__inner">
          <Link href="/chess" className="cw-subnav__brand">
            <AstralStarIcon size={13} color="#e8c987" />
            <span>FIDE × IDE · Nocturne Parlor</span>
          </Link>

          <div className="cw-subnav__tabs">
            {REALM_TABS.map((tab) => {
              const isActive = tab.id === active;
              return (
                <Link
                  key={tab.id}
                  href={tab.href}
                  aria-current={isActive ? 'page' : undefined}
                  className={`cw-subnav__tab${isActive ? ' cw-subnav__tab--active' : ''}`}
                >
                  {isActive && <AstralStarIcon size={9} color="#e8c987" />}
                  <span>{tab.label}</span>
                </Link>
              );
            })}
          </div>

          <Link href="/code" className="cw-subnav__cta">
            <span>Play in Native App</span>
            <kbd className="cw-kbd">⇧⌘J</kbd>
          </Link>
        </div>
      </nav>
      {children}
    </div>
  );
}
