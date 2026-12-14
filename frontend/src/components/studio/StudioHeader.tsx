// [LAYER: UI]
'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import Link from 'next/link';
import { usePathname } from 'next/navigation';
import {
  AUTH_SESSION_EVENT,
  fetchAuthSessionSnapshot,
  notifyAuthSessionChanged,
} from '@/auth/useAuthSession';
import type { AuthSessionState } from '@/auth/types';
import { sanitizeAuthReturnTo } from '@/components/auth/GoogleSignInButton';
import { CommandPalette } from '@/components/ops/CommandPalette';
import { MeowMark } from './MeowMark';

export type StudioHeaderCurrent =
  | 'releases'
  | 'code'
  | 'rankings'
  | 'providers'
  | 'creditwatch'
  | 'chess'
  | 'harnesses'
  | 'analytics'
  | 'pricing'
  | 'ops'
  | 'auth'
  | 'account'
  | 'settings';

interface HeaderNavItem {
  key: 'rankings' | 'providers' | 'creditwatch' | 'analytics' | 'ops' | 'harnesses' | 'pricing';
  href: string;
  label: string;
  description: string;
  matches: StudioHeaderCurrent[];
}

const PRIMARY_NAV: HeaderNavItem[] = [
  {
    key: 'rankings',
    href: '/',
    label: 'Rankings',
    description: 'Live AI model tokenomics & verified market cap',
    matches: ['rankings'],
  },
  {
    key: 'providers',
    href: '/providers',
    label: 'Providers',
    description: '65 AI labs, routers & local runtimes',
    matches: ['providers'],
  },
  {
    key: 'creditwatch',
    href: '/creditwatch',
    label: 'CreditWatch',
    description: 'Institutional AI provider credit ratings & surveillance',
    matches: ['creditwatch'],
  },
  {
    key: 'harnesses',
    href: '/harnesses',
    label: 'Harnesses',
    description: 'AI coding harness rankings & MCP telemetry sync',
    matches: ['harnesses'],
  },
  {
    key: 'analytics',
    href: '/analytics',
    label: 'Analytics',
    description: 'Turn waterfalls, run economics & drift alerts',
    matches: ['analytics'],
  },
  {
    key: 'ops',
    href: '/ops',
    label: 'Ops',
    description: 'Team FinOps budgets & OPEX (optional on Solo)',
    matches: ['ops'],
  },
  {
    key: 'pricing',
    href: '/pricing',
    label: 'Pricing',
    description: 'Free Solo ($0/mo), Studio & Enterprise',
    matches: ['pricing'],
  },
];

interface HeaderUserSummary {
  displayName: string;
  shortName: string;
  initial: string;
  email: string;
  workspaceName: string | null;
  tier: 'solo' | 'studio' | 'enterprise' | null;
  tierLabel: string | null;
  finopsEnabled: boolean;
  needsTierActivation: boolean;
}

function formatTierLabel(raw?: string | null): string | null {
  if (!raw) return null;
  const lower = raw.trim().toLowerCase();
  if (lower === 'solo') return 'Solo';
  if (lower === 'studio') return 'Studio';
  if (lower === 'enterprise') return 'Enterprise';
  return null;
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
      : tier !== 'solo';
  return {
    displayName,
    shortName,
    initial,
    email: data.account.email,
    workspaceName: activeWs?.name ?? null,
    tier,
    tierLabel: formatTierLabel(tier),
    finopsEnabled,
    needsTierActivation: data.tier_subscribed === false,
  };
}

function buildContextualAuthHref(mode: 'login' | 'signup', pathname: string | null): string {
  const qs = new URLSearchParams({ mode });
  if (mode === 'signup') {
    qs.set('plan', 'solo');
    qs.set('interval', 'annual');
  }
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
  const [accountMenuOpen, setAccountMenuOpen] = useState(false);
  const [mobileOpen, setMobileOpen] = useState(false);
  const [signingOut, setSigningOut] = useState(false);
  const accountMenuRef = useRef<HTMLDivElement | null>(null);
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
    setAccountMenuOpen(false);
    setMobileOpen(false);
  }, [pathname]);

  // Dismiss menus on outside pointer or Escape
  useEffect(() => {
    if (!accountMenuOpen && !mobileOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (accountMenuOpen && accountMenuRef.current && !accountMenuRef.current.contains(target)) {
        setAccountMenuOpen(false);
      }
      if (mobileOpen && headerRef.current && !headerRef.current.contains(target)) {
        setMobileOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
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
  }, [accountMenuOpen, mobileOpen]);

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

        <nav aria-label="Primary" className="studio-nav">
          {PRIMARY_NAV.map((item) => {
            const isCurrent = current ? item.matches.includes(current) : false;
            return (
              <Link
                key={item.key}
                href={item.href}
                className="studio-nav__link"
                aria-current={isCurrent ? 'page' : undefined}
              >
                {item.label}
              </Link>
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
                  onClick={() => setAccountMenuOpen((open) => !open)}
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
                      {user.needsTierActivation && (
                        <Link
                          href="/onboarding/plan"
                          role="menuitem"
                          className="studio-account__item studio-account__item--highlight"
                        >
                          <span>Choose workspace tier</span>
                          <span className="studio-account__tag">Setup</span>
                        </Link>
                      )}
                      <span className="studio-account__section-label">Workspace</span>
                      <Link href="/account/insights" role="menuitem" className="studio-account__item">
                        My usage &amp; insights
                      </Link>
                      <Link href="/account" role="menuitem" className="studio-account__item">
                        Workspaces &amp; identity
                      </Link>
                      <Link href="/analytics" role="menuitem" className="studio-account__item">
                        Fleet telemetry analytics
                      </Link>

                      <span className="studio-account__section-label">Operations &amp; Plan</span>
                      <Link href="/ops" role="menuitem" className="studio-account__item">
                        <span>Ops &amp; FinOps</span>
                        {user.tier === 'solo' && !user.finopsEnabled && (
                          <span className="studio-account__tag">Optional</span>
                        )}
                      </Link>
                      <Link href="/account/billing" role="menuitem" className="studio-account__item">
                        Billing &amp; plans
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
        <div id="studio-mobile-nav" className="studio-drawer">
          <nav aria-label="Mobile navigation" className="studio-drawer__nav">
            {PRIMARY_NAV.map((item) => {
              const isCurrent = current ? item.matches.includes(current) : false;
              return (
                <Link
                  key={item.key}
                  href={item.href}
                  className="studio-drawer__link"
                  aria-current={isCurrent ? 'page' : undefined}
                  onClick={() => setMobileOpen(false)}
                >
                  <span className="studio-drawer__title">{item.label}</span>
                  <span className="studio-drawer__desc">{item.description}</span>
                </Link>
              );
            })}
          </nav>

          <div className="studio-drawer__sub">
            <Link href="/harnesses" onClick={() => setMobileOpen(false)}>
              Coding harnesses
            </Link>
            <Link href="/methodology" onClick={() => setMobileOpen(false)}>
              Methodology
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
                  Start free ($0/mo)
                </Link>
              </div>
            )}
          </div>
        </div>
      )}
    </header>
  );
}
