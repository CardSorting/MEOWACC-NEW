// [LAYER: UI]
'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import Link from 'next/link';
import { usePathname } from 'next/navigation';
import {
  AUTH_SESSION_EVENT,
  fetchAuthSessionSnapshot,
  notifyAuthSessionChanged,
} from '../../auth/useAuthSession';
import type { AuthSessionState } from '../../auth/types';
import { sanitizeAuthReturnTo } from '../auth/GoogleSignInButton';
import { CommandPalette } from '../ops/CommandPalette';
import { MeowMark } from './MeowMark';

export type StudioHeaderCurrent =
  | 'releases'
  | 'code'
  | 'rankings'
  | 'providers'
  | 'creditwatch'
  | 'chess'
  | 'arena'
  | 'harnesses'
  | 'analytics'
  | 'connect'
  | 'pricing'
  | 'ops'
  | 'auth'
  | 'account'
  | 'settings';

interface HeaderSubLink {
  key: StudioHeaderCurrent;
  href: string;
  label: string;
  description: string;
}

type HeaderNavNode =
  | {
      kind: 'group';
      key: 'market' | 'studio';
      label: string;
      matches: StudioHeaderCurrent[];
      items: readonly HeaderSubLink[];
    }
  | {
      kind: 'link';
      key: 'arena' | 'chess' | 'download' | 'pricing';
      href: string;
      label: string;
      description: string;
      matches: StudioHeaderCurrent[];
    };

/**
 * Single consolidated top-level navigation (5 pillars: Market, Studio, Arena, Chess, Download).
 * Elevates MA-003 Agent Arena & MEOW/ACC Download (/code) to one-click top-level discovery.
 */
const PRIMARY_NAV: readonly HeaderNavNode[] = [
  {
    kind: 'group',
    key: 'market',
    label: 'Market',
    matches: ['rankings', 'providers', 'creditwatch', 'harnesses'],
    items: [
      {
        key: 'rankings',
        href: '/',
        label: 'Rankings',
        description: 'Live AI model tokenomics & verified market cap',
      },
      {
        key: 'providers',
        href: '/providers',
        label: 'Providers',
        description: '65 AI labs, routers & local runtimes',
      },
      {
        key: 'creditwatch',
        href: '/creditwatch',
        label: 'CreditWatch',
        description: 'Institutional AI provider credit ratings & surveillance',
      },
      {
        key: 'harnesses',
        href: '/harnesses',
        label: 'Harnesses',
        description: 'AI coding harness rankings, Pareto trends & MCP sync',
      },
      {
        key: 'arena',
        href: '/arena',
        label: 'Agent Arena',
        description: 'MA-003 Blackwell testing lab, X-Ray forensics & Season 0 boss',
      },
    ],
  },
  {
    kind: 'group',
    key: 'studio',
    label: 'Studio',
    matches: ['analytics', 'ops', 'connect'],
    items: [
      {
        key: 'connect',
        href: '/connect',
        label: 'Connect MCP',
        description: '1-click setup for Claude Code, Cursor, Codex, VS Code & Windsurf',
      },
      {
        key: 'analytics',
        href: '/analytics',
        label: 'Analytics',
        description: 'Turn waterfalls, run economics & drift alerts',
      },
      {
        key: 'ops',
        href: '/ops',
        label: 'Ops & FinOps',
        description: 'Team budgets, guardrails & quarterly statements',
      },
    ],
  },
  {
    kind: 'link',
    key: 'arena',
    href: '/arena',
    label: 'Agent Arena',
    description: 'MA-003 · Independent Blackwell agent testing lab, X-Ray ($99) & Season 0 Boss',
    matches: ['arena'],
  },
  {
    kind: 'link',
    key: 'chess',
    href: '/chess',
    label: 'Chess',
    description: 'FIDE × IDE · Nocturne Parlor, Glicko-2 pools & Order of Six',
    matches: ['chess'],
  },
  {
    kind: 'link',
    key: 'download',
    href: '/code',
    label: 'Download',
    description: 'Download MEOW/ACC for macOS (Apple Silicon) · IDE + Chess',
    matches: ['code', 'releases'],
  },
];

interface HeaderUserSummary {
  displayName: string;
  shortName: string;
  initial: string;
  email: string;
  workspaceName: string | null;
  tier: 'solo' | 'native' | 'studio' | 'enterprise' | null;
  tierLabel: string | null;
  finopsEnabled: boolean;
  needsTierActivation: boolean;
}

function formatTierLabel(raw?: string | null): string | null {
  if (!raw) return null;
  return 'Open Access';
}

function extractHeaderUser(data: Partial<AuthSessionState> | null): HeaderUserSummary | null {
  if (!data?.authenticated || !data.account) return null;
  const displayName =
    data.account.display_name?.trim() ||
    data.account.email?.split('@')[0] ||
    'Member';
  const shortName = displayName.split(/\s+/)[0] || displayName;
  const initial = (shortName[0] || 'M').toUpperCase();
  const activeWs =
    data.workspaces?.find((w) => w.org_id === (data.active_org_id ?? data.account?.active_org_id)) ??
    data.workspaces?.[0] ??
    null;
  const tier = activeWs?.tier ?? null;
  const finopsEnabled =
    typeof activeWs?.finops_enabled === 'boolean'
      ? activeWs.finops_enabled
      : tier !== 'solo' && tier !== 'native';
  return {
    displayName,
    shortName,
    initial,
    email: data.account.email,
    workspaceName: activeWs?.name ?? null,
    tier,
    tierLabel: formatTierLabel(tier),
    finopsEnabled,
    needsTierActivation: false,
  };
}

function buildContextualAuthHref(mode: 'login' | 'signup', pathname: string | null): string {
  const qs = new URLSearchParams({ mode });
  if (pathname && pathname !== '/' && !pathname.startsWith('/auth')) {
    const safeReturn = sanitizeAuthReturnTo(pathname, '');
    if (safeReturn) {
      qs.set('return_to', safeReturn);
    }
  }
  return `/auth?${qs.toString()}`;
}

export function StudioHeader({
  tone = 'blush',
  current,
}: {
  tone?: 'blush' | 'pink';
  current?: StudioHeaderCurrent;
}) {
  const pathname = usePathname();
  const [user, setUser] = useState<HeaderUserSummary | null>(null);
  const [openGroup, setOpenGroup] = useState<'market' | 'studio' | null>(null);
  const [accountMenuOpen, setAccountMenuOpen] = useState(false);
  const [mobileOpen, setMobileOpen] = useState(false);
  const [signingOut, setSigningOut] = useState(false);
  const accountMenuRef = useRef<HTMLDivElement | null>(null);
  const navRef = useRef<HTMLElement | null>(null);
  const headerRef = useRef<HTMLElement | null>(null);

  const syncSession = useCallback(async () => {
    const data = await fetchAuthSessionSnapshot();
    setUser(extractHeaderUser(data));
  }, []);

  useEffect(() => {
    void syncSession();
    const onAuthChanged = () => {
      void syncSession();
    };
    const onVisibility = () => {
      if (document.visibilityState === 'visible') {
        void syncSession();
      }
    };
    window.addEventListener(AUTH_SESSION_EVENT, onAuthChanged);
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      window.removeEventListener(AUTH_SESSION_EVENT, onAuthChanged);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  }, [syncSession]);

  // Close menus on route navigation
  useEffect(() => {
    setOpenGroup(null);
    setAccountMenuOpen(false);
    setMobileOpen(false);
  }, [pathname]);

  // Lock background page scroll while mobile drawer is open
  useEffect(() => {
    if (!mobileOpen) return;
    const prevOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => {
      document.body.style.overflow = prevOverflow;
    };
  }, [mobileOpen]);

  // Dismiss menus on outside pointer or Escape
  useEffect(() => {
    if (!openGroup && !accountMenuOpen && !mobileOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (openGroup && navRef.current && !navRef.current.contains(target)) {
        setOpenGroup(null);
      }
      if (accountMenuOpen && accountMenuRef.current && !accountMenuRef.current.contains(target)) {
        setAccountMenuOpen(false);
      }
      if (mobileOpen && headerRef.current && !headerRef.current.contains(target)) {
        setMobileOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setOpenGroup(null);
        setAccountMenuOpen(false);
        setMobileOpen(false);
      }
    };
    document.addEventListener('mousedown', onPointerDown);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('mousedown', onPointerDown);
      document.removeEventListener('keydown', onKeyDown);
    };
  }, [openGroup, accountMenuOpen, mobileOpen]);

  const handleSignOut = async () => {
    if (signingOut) return;
    setSigningOut(true);
    try {
      await fetch('/api/auth/logout', { method: 'POST', credentials: 'include' }).catch(
        () => undefined,
      );
      setUser(null);
      setAccountMenuOpen(false);
      setMobileOpen(false);
      notifyAuthSessionChanged();
    } finally {
      setSigningOut(false);
    }
  };

  const signInHref = buildContextualAuthHref('login', pathname);
  const signUpHref = buildContextualAuthHref('signup', pathname);
  const isAccountArea = current === 'account' || current === 'settings';

  return (
    <header ref={headerRef} className={`studio-header studio-header--${tone}`}>
      <a className="skip-link" href="#main">
        Skip to content
      </a>
      <div className="studio-header__inner">
        <Link href="/" className="studio-brand" aria-label="MEOW/ACC home">
          <MeowMark size={34} inverse={tone === 'pink'} />
          <span className="studio-brand__word">
            MEOW<span className="studio-brand__slash">/</span>ACC
          </span>
        </Link>

        <nav ref={navRef} aria-label="Primary" className="studio-nav">
          {PRIMARY_NAV.map((node) => {
            const isActive = current ? node.matches.includes(current) : false;
            if (node.kind === 'link') {
              return (
                <Link
                  key={node.key}
                  href={node.href}
                  className={`studio-nav__link${node.key === 'chess' ? ' studio-nav__link--chess' : ''}${node.key === 'arena' ? ' studio-nav__link--arena' : ''}`}
                  aria-current={isActive ? 'page' : undefined}
                >
                  {node.key === 'arena' && (
                    <svg
                      width="13"
                      height="13"
                      viewBox="0 0 24 24"
                      fill="none"
                      aria-hidden="true"
                      style={{ flexShrink: 0 }}
                    >
                      <path d="M12 2 17.5 13.5 12 11 6.5 13.5 12 2Z" fill="#d97706" />
                      <path d="M12 13.5 16 21H8l4-7.5Z" fill="currentColor" opacity="0.82" />
                    </svg>
                  )}
                  {node.key === 'chess' && (
                    <svg
                      width="11"
                      height="11"
                      viewBox="0 0 16 16"
                      fill="currentColor"
                      aria-hidden="true"
                      style={{ flexShrink: 0 }}
                    >
                      <path d="M8 0.75L9.75 6.25L15.25 8L9.75 9.75L8 15.25L6.25 9.75L0.75 8L6.25 6.25L8 0.75Z" />
                    </svg>
                  )}
                  {node.key === 'download' && (
                    <svg
                      width="13"
                      height="13"
                      viewBox="0 0 16 16"
                      fill="none"
                      stroke="currentColor"
                      strokeWidth="1.9"
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      aria-hidden="true"
                      style={{ flexShrink: 0 }}
                    >
                      <path d="M8 2.5v7.5m0 0-3-3m3 3 3-3M2.75 13h10.5" />
                    </svg>
                  )}
                  <span>{node.label}</span>
                </Link>
              );
            }

            const isOpen = openGroup === node.key;
            const menuId = `studio-nav-menu-${node.key}`;
            return (
              <div key={node.key} className="studio-nav__group">
                <button
                  type="button"
                  className={`studio-nav__link studio-nav__trigger${isActive ? ' is-active' : ''}`}
                  aria-expanded={isOpen}
                  aria-haspopup="menu"
                  aria-controls={menuId}
                  onClick={() => {
                    setAccountMenuOpen(false);
                    setOpenGroup((prev) => (prev === node.key ? null : node.key));
                  }}
                >
                  <span>{node.label}</span>
                  <svg
                    className={`studio-nav__caret${isOpen ? ' is-open' : ''}`}
                    viewBox="0 0 16 16"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="2"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    aria-hidden="true"
                  >
                    <path d="m4 6 4 4 4-4" />
                  </svg>
                </button>

                {isOpen && (
                  <div
                    id={menuId}
                    className="studio-nav__popover"
                    role="menu"
                    aria-label={`${node.label} navigation`}
                  >
                    {node.items.map((sub) => (
                      <Link
                        key={sub.key}
                        href={sub.href}
                        role="menuitem"
                        aria-current={current === sub.key ? 'page' : undefined}
                        className={`studio-nav__popover-item${current === sub.key ? ' is-active' : ''}`}
                        onClick={() => setOpenGroup(null)}
                      >
                        <strong>{sub.label}</strong>
                        <span>{sub.description}</span>
                      </Link>
                    ))}
                  </div>
                )}
              </div>
            );
          })}
        </nav>

        <div className="studio-header__actions">
          <CommandPalette variant="header" isSolo={user?.tier === 'solo'} />
          {user ? (
            <>
              <div className="studio-account" ref={accountMenuRef}>
                <button
                  type="button"
                  className={`studio-account__trigger ${isAccountArea ? 'is-active' : ''}`}
                  aria-expanded={accountMenuOpen}
                  aria-haspopup="menu"
                  aria-controls="studio-account-menu"
                  onClick={() => {
                    setOpenGroup(null);
                    setAccountMenuOpen((open) => !open);
                  }}
                >
                  <span className="studio-account__avatar" aria-hidden="true">
                    {user.initial}
                  </span>
                  <span className="studio-account__name">{user.shortName}</span>
                  <svg
                    className={`studio-account__caret ${accountMenuOpen ? 'is-open' : ''}`}
                    viewBox="0 0 16 16"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="2"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    aria-hidden="true"
                  >
                    <path d="m4 6 4 4 4-4" />
                  </svg>
                </button>

                {accountMenuOpen && (
                  <div
                    id="studio-account-menu"
                    className="studio-account__menu"
                    role="menu"
                    aria-label="Account menu"
                  >
                    <div className="studio-account__head">
                      <div className="studio-account__head-row">
                        <strong className="studio-account__full">{user.displayName}</strong>
                        {user.tierLabel && (
                          <span className="studio-account__tier">{user.tierLabel}</span>
                        )}
                      </div>
                      <span className="studio-account__email">{user.email}</span>
                      {user.workspaceName && (
                        <span className="studio-account__ws">{user.workspaceName}</span>
                      )}
                    </div>

                    <div className="studio-account__links">
                      <span className="studio-account__section-label">Workspace</span>
                      <Link href="/account/insights" role="menuitem" className="studio-account__item">
                        My usage &amp; insights
                      </Link>
                      <Link href="/account" role="menuitem" className="studio-account__item">
                        Workspaces &amp; identity
                      </Link>
                      <Link href="/arena" role="menuitem" className="studio-account__item">
                        Agent Arena (MA-003)
                      </Link>
                      <Link href="/chess" role="menuitem" className="studio-account__item">
                        Nocturne Chess (FIDE × IDE)
                      </Link>

                      <span className="studio-account__section-label">Operations</span>
                      <Link href="/ops" role="menuitem" className="studio-account__item">
                        <span>Ops &amp; FinOps</span>
                        {user.tier === 'solo' && !user.finopsEnabled && (
                          <span className="studio-account__tag">Optional</span>
                        )}
                      </Link>

                      <span className="studio-account__section-label">Security</span>
                      <Link href="/account/tokens" role="menuitem" className="studio-account__item">
                        API tokens &amp; sessions
                      </Link>
                      <Link href="/settings" role="menuitem" className="studio-account__item">
                        Dashboard settings
                      </Link>
                    </div>

                    <div className="studio-account__foot">
                      <button
                        type="button"
                        role="menuitem"
                        className="studio-account__signout"
                        disabled={signingOut}
                        onClick={() => void handleSignOut()}
                      >
                        {signingOut ? 'Signing out…' : 'Sign out'}
                      </button>
                    </div>
                  </div>
                )}
              </div>

              <Link
                href={
                  user.tier === 'solo' && !user.finopsEnabled ? '/account/insights' : '/ops'
                }
                className="studio-nav__cta"
              >
                <span className="studio-nav__long">
                  {user.tier === 'solo' && !user.finopsEnabled
                    ? 'My Insights'
                    : 'Intelligence Ops'}
                </span>
                <span className="studio-nav__short" aria-hidden="true">
                  {user.tier === 'solo' && !user.finopsEnabled ? 'Insights' : 'Ops'}
                </span>
              </Link>
            </>
          ) : (
            <>
              <Link
                href={signInHref}
                className="studio-nav__signin"
                aria-current={current === 'auth' ? 'page' : undefined}
              >
                Sign in
              </Link>
              <Link href={signUpHref} className="studio-nav__cta">
                <span className="studio-nav__long">Start free</span>
                <span className="studio-nav__short" aria-hidden="true">
                  Start free
                </span>
              </Link>
            </>
          )}

          <button
            type="button"
            className="studio-menu-toggle"
            aria-expanded={mobileOpen}
            aria-controls="studio-mobile-nav"
            aria-label={mobileOpen ? 'Close navigation menu' : 'Open navigation menu'}
            onClick={() => setMobileOpen((open) => !open)}
          >
            {mobileOpen ? (
              <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="2.2"
                strokeLinecap="round"
                aria-hidden="true"
              >
                <path d="M18 6 6 18M6 6l12 12" />
              </svg>
            ) : (
              <svg
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="2.2"
                strokeLinecap="round"
                aria-hidden="true"
              >
                <path d="M4 7h16M4 12h16M4 17h16" />
              </svg>
            )}
          </button>
        </div>
      </div>

      {mobileOpen && (
        <>
          <div
            className="studio-drawer-backdrop"
            aria-hidden="true"
            onClick={() => setMobileOpen(false)}
          />
          <div id="studio-mobile-nav" className="studio-drawer">
            <nav aria-label="Mobile navigation" className="studio-drawer__sections">
              {PRIMARY_NAV.filter((node) => node.kind === 'group').map((node) => {
                if (node.kind !== 'group') return null;
                return (
                  <div key={node.key} className="studio-drawer__section">
                    <span className="studio-drawer__section-label">{node.label}</span>
                    <div className="studio-drawer__nav">
                      {node.items.map((sub) => (
                        <Link
                          key={sub.key}
                          href={sub.href}
                          className="studio-drawer__link"
                          aria-current={current === sub.key ? 'page' : undefined}
                          onClick={() => setMobileOpen(false)}
                        >
                          <span className="studio-drawer__title">{sub.label}</span>
                          <span className="studio-drawer__desc">{sub.description}</span>
                        </Link>
                      ))}
                    </div>
                  </div>
                );
              })}

              <div className="studio-drawer__section">
                <span className="studio-drawer__section-label">Apps &amp; Platforms</span>
                <div className="studio-drawer__nav">
                  {PRIMARY_NAV.filter((node) => node.kind === 'link').map((node) => {
                    if (node.kind !== 'link') return null;
                    return (
                      <Link
                        key={node.key}
                        href={node.href}
                        className="studio-drawer__link"
                        aria-current={current === node.key ? 'page' : undefined}
                        onClick={() => setMobileOpen(false)}
                      >
                        <span className="studio-drawer__title">{node.label}</span>
                        <span className="studio-drawer__desc">{node.description}</span>
                      </Link>
                    );
                  })}
                </div>
              </div>
            </nav>

            <div className="studio-drawer__sub">
              <Link href="/arena/shuttles" onClick={() => setMobileOpen(false)}>
                Book Arena Shuttle
              </Link>
              <Link href="/arena/leaderboard" onClick={() => setMobileOpen(false)}>
                Season 0 Leaderboard
              </Link>
              <Link href="/methodology" onClick={() => setMobileOpen(false)}>
                Methodology
              </Link>
              <Link href="/chess/codex" onClick={() => setMobileOpen(false)}>
                Chess Astral Codex
              </Link>
              <Link href="/snapshots" onClick={() => setMobileOpen(false)}>
                GLXB Snapshots
              </Link>
            </div>

            <div className="studio-drawer__auth">
              {user ? (
                <>
                  <div className="studio-drawer__user">
                    <strong>{user.displayName}</strong>
                    <span>{user.email}</span>
                  </div>
                  <div className="studio-drawer__auth-row">
                    <Link
                      href="/account/insights"
                      className="studio-drawer__btn studio-drawer__btn--primary"
                      onClick={() => setMobileOpen(false)}
                    >
                      My Usage &amp; Insights
                    </Link>
                    <Link
                      href="/account"
                      className="studio-drawer__btn studio-drawer__btn--secondary"
                      onClick={() => setMobileOpen(false)}
                    >
                      Account
                    </Link>
                    <button
                      type="button"
                      className="studio-drawer__btn studio-drawer__btn--ghost"
                      disabled={signingOut}
                      onClick={() => void handleSignOut()}
                    >
                      {signingOut ? 'Signing out…' : 'Sign out'}
                    </button>
                  </div>
                </>
              ) : (
                <div className="studio-drawer__auth-row">
                  <Link
                    href={signInHref}
                    className="studio-drawer__btn studio-drawer__btn--secondary"
                    onClick={() => setMobileOpen(false)}
                  >
                    Sign in
                  </Link>
                  <Link
                    href={signUpHref}
                    className="studio-drawer__btn studio-drawer__btn--primary"
                    onClick={() => setMobileOpen(false)}
                  >
                    Start free
                  </Link>
                </div>
              )}
            </div>
          </div>
        </>
      )}
    </header>
  );
}
