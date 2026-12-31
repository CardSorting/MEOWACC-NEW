// [LAYER: UI]
'use client';

import { useEffect, useMemo, useRef, useState } from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import type { DataTier } from '../../rankings/types';
import type {
  CuratedScheduleMetadata,
  RankingsRouteCounts,
  RankingsRouteKey,
} from '../../rankings/curatedTypes';

interface RankingsShellProps {
  current: RankingsRouteKey;
  schemaId: string;
  schedule: CuratedScheduleMetadata;
  usingPublishedSnapshot: boolean;
  hasLiveData: boolean;
  tier: DataTier;
  serverEnforced: boolean;
  routeCounts?: RankingsRouteCounts;
  syncing?: boolean;
  onTierPreviewChange: (tier: DataTier) => void;
  onSyncHeav3ns?: () => void;
  onRefreshNow?: () => void;
}

const NAV_ITEMS: Array<{
  key: RankingsRouteKey;
  href: string;
  label: string;
  schema: string;
  keywords: string;
}> = [
  {
    key: 'overview',
    href: '/analytics',
    label: 'Overview',
    schema: 'meowacc.rankings.overview/v1',
    keywords: 'overview pulse home waterfall race podium summary analytics',
  },
  {
    key: 'models',
    href: '/analytics/models',
    label: 'Models',
    schema: 'meowacc.rankings.models/v1',
    keywords: 'models leaderboard zenith velocity tokens ship rate latency cache filter',
  },
  {
    key: 'economics',
    href: '/analytics/economics',
    label: 'Run Economics',
    schema: 'meowacc.rankings.economics/v1',
    keywords: 'economics finops cost frontier failure waste tax billing simulator routing',
  },
  {
    key: 'telemetry',
    href: '/analytics/telemetry',
    label: 'Runtime Telemetry',
    schema: 'meowacc.rankings.telemetry/v1',
    keywords: 'telemetry heav3ns-micro dag tools waterfall ttft cas sandbox ergonomics glxb',
  },
  {
    key: 'drift',
    href: '/analytics/drift',
    label: 'Drift Watch',
    schema: 'meowacc.rankings.drift/v1',
    keywords: 'drift chronicle trends regressions cache cliff alerts movers history',
  },
  {
    key: 'compare',
    href: '/analytics/compare',
    label: 'Workday & Lab',
    schema: 'meowacc.rankings.compare/v1',
    keywords: 'compare workday translator calculator weights persona methodology privacy',
  },
  {
    key: 'desk',
    href: '/analytics/desk',
    label: 'Pro Desk',
    schema: 'meowacc.rankings.schedule/v1',
    keywords: 'desk key pro tape tier watchlist portfolios vault access',
  },
];

function formatCountdown(targetMs: number, nowMs: number): string {
  const diffSec = Math.max(0, Math.round((targetMs - nowMs) / 1000));
  if (diffSec < 60) return `${diffSec}s`;
  const mins = Math.floor(diffSec / 60);
  const secs = diffSec % 60;
  if (mins < 60) return secs > 0 ? `${mins}m ${secs}s` : `${mins}m`;
  const hrs = Math.floor(mins / 60);
  return `${hrs}h ${mins % 60}m`;
}

function formatAgo(pastMs: number | null, nowMs: number): string {
  if (!pastMs) return 'pending first publish';
  const diffSec = Math.max(0, Math.round((nowMs - pastMs) / 1000));
  if (diffSec < 60) return `${diffSec}s ago`;
  const mins = Math.floor(diffSec / 60);
  if (mins < 60) return `${mins}m ago`;
  const hrs = Math.floor(mins / 60);
  return `${hrs}h ago`;
}

export function RankingsShell({
  current,
  schemaId,
  schedule,
  usingPublishedSnapshot,
  hasLiveData,
  tier,
  serverEnforced,
  routeCounts,
  syncing = false,
  onTierPreviewChange,
  onSyncHeav3ns,
  onRefreshNow,
}: RankingsShellProps) {
  const router = useRouter();
  const [nowMs, setNowMs] = useState<number>(() => Date.now());
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [cursor, setCursor] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    const id = setInterval(() => setNowMs(Date.now()), 15_000);
    return () => clearInterval(id);
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      } else if (e.key === 'Escape' && paletteOpen) {
        e.preventDefault();
        setPaletteOpen(false);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [paletteOpen]);

  useEffect(() => {
    if (paletteOpen) {
      setQuery('');
      setCursor(0);
      setTimeout(() => inputRef.current?.focus(), 10);
    }
  }, [paletteOpen]);

  const paletteItems = useMemo(() => {
    const base = [
      {
        id: 'rankings-exchange',
        group: 'Tokenomics Exchange',
        title: 'Model Tokenomics Market Cap',
        subtitle: '/ · CoinMarketCap-style live Verified Token Cap, supply & sparklines',
        keywords: 'rankings home market cap coinmarketcap tokenomics exchange ticker watchlist',
        href: '/',
      },
      {
        id: 'harnesses-hub',
        group: 'Platform & Ops',
        title: 'AI Coding Harnesses & MCP Sync',
        subtitle: '/harnesses · Live harness rankings, MEOWACC native telemetry & MCP setup',
        keywords: 'harnesses mcp sync meowacc claude cursor codex',
        href: '/harnesses',
      },
      ...NAV_ITEMS.map((item) => ({
        id: `route-${item.key}`,
        group: 'Telemetry Analytics',
        title: item.label,
        subtitle: `${item.href} · ${item.schema}`,
        keywords: `${item.label} ${item.schema} ${item.keywords}`.toLowerCase(),
        href: item.href,
      })),
      {
        id: 'account-insights',
        group: 'Platform & Ops',
        title: 'My Personal Usage & Insights',
        subtitle: '/account/insights · Activity squares, session duration, crash stages & error-code fixes',
        keywords: 'personal insights usage activity squares heatmap sessions crashes error codes tokens time spent',
        href: '/account/insights',
      },
      {
        id: 'ops-budgets',
        group: 'Platform & Ops',
        title: 'Org FinOps Budgets & Chargebacks',
        subtitle: '/ops/budgets · Monthly GL caps, run-rate pacing, and cost per 1K lines',
        keywords: 'ops budgets finops gl cost center chargeback',
        href: '/ops/budgets',
      },
    ];
    const q = query.trim().toLowerCase();
    if (!q) return base;
    return base.filter(
      (a) =>
        a.title.toLowerCase().includes(q) ||
        a.subtitle.toLowerCase().includes(q) ||
        a.keywords.includes(q),
    );
  }, [query]);

  const cadenceMins = Math.max(1, Math.round(schedule.cadence_seconds / 60));
  const dotClass = hasLiveData ? 'rk-dot rk-dot--live' : 'rk-dot rk-dot--lab';

  const statusHeadline = hasLiveData
    ? schedule.provenance === 'live_scheduled'
      ? `Live · Rev #${schedule.revision}`
      : `Live · ${schedule.observed_turns.toLocaleString()} turns`
    : usingPublishedSnapshot
      ? `GLXB Shards · Rev #${schedule.revision}`
      : 'HEAV3NS-MICRO';

  const statusMeta = `${schedule.observed_turns.toLocaleString()} turns · Every ${cadenceMins}m · ${
    schedule.published_at_ms
      ? `${formatAgo(schedule.published_at_ms, nowMs)} · Next ${formatCountdown(schedule.next_refresh_at_ms, nowMs)}`
      : `Next ${formatCountdown(schedule.next_refresh_at_ms, nowMs)}`
  }`;

  const getBadge = (key: RankingsRouteKey): string | null => {
    if (!routeCounts) return null;
    if (key === 'models' && routeCounts.tracked_models > 0) {
      return String(routeCounts.tracked_models);
    }
    if (key === 'economics' && routeCounts.spend_traps > 0) {
      return `${routeCounts.spend_traps} trap`;
    }
    if (key === 'drift' && routeCounts.active_alerts > 0) {
      return String(routeCounts.active_alerts);
    }
    if (key === 'telemetry' && routeCounts.tracked_tools > 0) {
      return `${routeCounts.tracked_tools} tools`;
    }
    return null;
  };

  return (
    <div className="rk-shell-bar">
      <div className="rk-shell-bar__inner">
        <div className="rk-context-row">
          <div className="rk-context-left">
            <span className={dotClass} aria-hidden="true" />
            <span className="rk-context-status">{statusHeadline}</span>
            <span className="rk-context-meta">{statusMeta}</span>
            <code className="rk-schema-tag" title="Active curated payload schema">
              {schemaId}
            </code>
          </div>

          <div className="rk-context-right">
            <Link
              href="/account/insights"
              className="rk-cmd-trigger"
              style={{ textDecoration: 'none' }}
              title="Open your personal coding activity squares, session durations, crashes & error codes"
            >
              <span>My Insights →</span>
            </Link>
            <button
              type="button"
              className="rk-cmd-trigger"
              onClick={() => setPaletteOpen(true)}
              aria-label="Jump to rankings view (Command+K)"
            >
              <span>Jump to…</span>
              <kbd>⌘K</kbd>
            </button>

            {!serverEnforced && (
              <div className="rk-seg" role="group" aria-label="Tape access tier">
                <button
                  type="button"
                  className={tier === 'public_tape' ? 'is-active' : ''}
                  aria-pressed={tier === 'public_tape'}
                  onClick={() => onTierPreviewChange('public_tape')}
                >
                  Public
                </button>
                <button
                  type="button"
                  className={tier === 'pro_desk' ? 'is-active is-pro' : ''}
                  aria-pressed={tier === 'pro_desk'}
                  onClick={() => onTierPreviewChange('pro_desk')}
                >
                  Pro Desk
                </button>
              </div>
            )}

            {onSyncHeav3ns && (
              <button
                type="button"
                className="rk-refresh-btn"
                disabled={syncing}
                onClick={onSyncHeav3ns}
                title="Sync real HEAV3NS-MICRO workspace turn receipts and publish a new revision"
              >
                {syncing ? 'Syncing…' : 'Sync Receipts'}
              </button>
            )}

            {onRefreshNow && (
              <button
                type="button"
                className="rk-refresh-btn"
                onClick={onRefreshNow}
                title="Re-fetch current curated schema from telemetry server"
              >
                Refresh
              </button>
            )}
          </div>
        </div>

        <nav className="rk-subnav" aria-label="Telemetry Analytics sections">
          {NAV_ITEMS.map((item) => {
            const badge = getBadge(item.key);
            return (
              <Link
                key={item.key}
                href={item.href}
                aria-current={current === item.key ? 'page' : undefined}
              >
                <span>{item.label}</span>
                {badge && <span className="rk-subnav__badge">{badge}</span>}
              </Link>
            );
          })}
          <Link href="/" className="rk-subnav__market-link">
            <span>Tokenomics Market Cap →</span>
          </Link>
        </nav>
      </div>

      {paletteOpen && (
        <div
          className="cmd-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label="Rankings quick jump"
          onClick={() => setPaletteOpen(false)}
        >
          <div className="cmd-dialog" onClick={(e) => e.stopPropagation()}>
            <div className="cmd-input-row">
              <input
                ref={inputRef}
                type="search"
                className="cmd-input"
                placeholder="Jump to Models, Run Economics, Runtime Telemetry, Drift Watch…"
                value={query}
                onChange={(e) => {
                  setQuery(e.target.value);
                  setCursor(0);
                }}
                onKeyDown={(e) => {
                  if (e.key === 'ArrowDown') {
                    e.preventDefault();
                    setCursor((c) => Math.min(paletteItems.length - 1, c + 1));
                  } else if (e.key === 'ArrowUp') {
                    e.preventDefault();
                    setCursor((c) => Math.max(0, c - 1));
                  } else if (e.key === 'Enter' && paletteItems[cursor]) {
                    e.preventDefault();
                    setPaletteOpen(false);
                    router.push(paletteItems[cursor].href);
                  }
                }}
              />
              <button type="button" className="cmd-esc" onClick={() => setPaletteOpen(false)}>
                ESC
              </button>
            </div>
            <div className="cmd-list" role="listbox">
              {paletteItems.length === 0 ? (
                <div className="cmd-empty">No matching rankings routes.</div>
              ) : (
                paletteItems.map((item, idx) => (
                  <button
                    key={item.id}
                    type="button"
                    role="option"
                    aria-selected={idx === cursor}
                    className={`cmd-item ${idx === cursor ? 'is-selected' : ''}`}
                    onMouseEnter={() => setCursor(idx)}
                    onClick={() => {
                      setPaletteOpen(false);
                      router.push(item.href);
                    }}
                  >
                    <div>
                      <div className="cmd-item__title">{item.title}</div>
                      <div className="cmd-item__sub">{item.subtitle}</div>
                    </div>
                    <span className="cmd-item__group">{item.group}</span>
                  </button>
                ))
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
