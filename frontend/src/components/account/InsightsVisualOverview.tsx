// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useMemo, useState } from 'react';
import {
  type AccountInsightsKpis,
  type ContributionCalendar,
  type CrashLocationBreakdown,
  formatDurationPlain,
  formatTokensPlain,
  formatUsdPlain,
} from '@/account/insightsTypes';

export interface StageGroupFilter {
  id: string;
  label: string;
  stages: string[];
}

export interface PipelineStopDefinition {
  id: string;
  label: string;
  shortDesc: string;
  stages: string[];
}

export const PIPELINE_STOPS: PipelineStopDefinition[] = [
  {
    id: 'setup_context',
    label: 'Setup & Context',
    shortDesc: 'Startup, auth & prompt packing',
    stages: ['session_init', 'prompt_assembly', 'compaction', 'auth_handshake'],
  },
  {
    id: 'ai_provider',
    label: 'AI Provider',
    shortDesc: 'API request & token stream',
    stages: ['provider_transport', 'stream_decode'],
  },
  {
    id: 'local_tools',
    label: 'Local Tools & MCP',
    shortDesc: 'File edits, search & bridges',
    stages: ['tool_execution', 'mcp_bridge', 'ui_ipc'],
  },
  {
    id: 'sandbox_shell',
    label: 'Sandbox & Shell',
    shortDesc: 'Isolated commands & builds',
    stages: ['sandbox_runtime'],
  },
  {
    id: 'save_ship',
    label: 'Save & Ship Gate',
    shortDesc: 'Checkpoints, tests & CI verify',
    stages: ['cas_checkpoint', 'ci_gate', 'unknown'],
  },
];

const VISUAL_GUIDE_ITEMS = [
  {
    id: 'squares',
    src: '/insights/guide-squares.webp',
    alt: 'Glowing emerald activity calendar squares with a single pink crash beacon pin',
    title: 'Green squares = momentum; pink dot = crash',
    caption:
      'Every tile is one day. Brighter green means heavier coding; a pink corner dot pins the exact day a session crashed so you can click it.',
  },
  {
    id: 'pipeline',
    src: '/insights/guide-pipeline.webp',
    alt: 'Five connected execution pipeline stages where the failing step glows pink and amber',
    title: 'Pinpoint the exact step that stopped',
    caption:
      'Sessions move left-to-right across five clear checkpoints. Any stage that threw a crash lights up pink with plain-English prevention steps.',
  },
  {
    id: 'cache',
    src: '/insights/guide-cache.webp',
    alt: 'Translucent blue token memory blocks looped by an emerald green reuse ribbon',
    title: 'Warm context caching saves tokens & waits',
    caption:
      'Reusing cached prompt blocks skips re-reading the same files every turn — keeping responses crisp and trimming metered spend.',
  },
] as const;

const WEEKDAY_LABELS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'] as const;
const WEEKDAY_FULL = [
  'Sundays',
  'Mondays',
  'Tuesdays',
  'Wednesdays',
  'Thursdays',
  'Fridays',
  'Saturdays',
] as const;

const WEEKDAY_SINGULAR = [
  'Sunday',
  'Monday',
  'Tuesday',
  'Wednesday',
  'Thursday',
  'Friday',
  'Saturday',
] as const;

/** Formats ring percentages honestly: never rounds 99.5% up to 100%. */
function formatRingPct(pct: number): string {
  if (!Number.isFinite(pct) || pct <= 0) return '0%';
  if (pct >= 100) return '100%';
  if (pct >= 99) return `${(Math.floor(pct * 10) / 10).toFixed(1)}%`;
  return `${Math.round(pct)}%`;
}

/** Compact duration label for narrow weekday bar columns (exact readout shown in header). */
function formatDurationCompact(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return '—';
  const totalMins = Math.round(ms / 60_000);
  if (totalMins < 1) return '<1m';
  if (totalMins < 60) return `${totalMins}m`;
  const hrs = Math.round(totalMins / 60);
  return `${hrs}h`;
}

function PipelineNodeIcon({ id }: { id: string }) {
  switch (id) {
    case 'setup_context':
      return (
        <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M4 6h16M4 12h10M4 18h7" />
          <circle cx="18" cy="15" r="3" />
        </svg>
      );
    case 'ai_provider':
      return (
        <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M12 3v4M12 17v4M4.93 4.93l2.83 2.83M16.24 16.24l2.83 2.83M3 12h4M17 12h4M4.93 19.07l2.83-2.83M16.24 7.76l2.83-2.83" />
          <circle cx="12" cy="12" r="3" />
        </svg>
      );
    case 'local_tools':
      return (
        <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z" />
        </svg>
      );
    case 'sandbox_shell':
      return (
        <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <rect x="3" y="4" width="18" height="16" rx="3" />
          <path d="M7 9l3 3-3 3M12 15h5" />
        </svg>
      );
    default:
      return (
        <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M12 2l7 4v6c0 5-3.5 8.5-7 10-3.5-1.5-7-5-7-10V6l7-4z" />
          <path d="M9 12l2 2 4-4" />
        </svg>
      );
  }
}

interface RadialRingProps {
  label: string;
  pct: number;
  tone: 'emerald' | 'ultra' | 'amber' | 'pink';
  valueLabel: string;
  subLabel: string;
}

function RadialHealthRing({ label, pct, tone, valueLabel, subLabel }: RadialRingProps) {
  const clamped = Math.max(0, Math.min(100, Number.isFinite(pct) ? pct : 0));
  const radius = 34;
  const circumference = 2 * Math.PI * radius;
  const dashOffset = circumference * (1 - clamped / 100);

  return (
    <div className="ins-ring-item">
      <div className="ins-ring-svg-wrap" aria-hidden="true">
        <svg viewBox="0 0 84 84" className="ins-ring-svg">
          <circle className="ins-ring-track" cx="42" cy="42" r={radius} />
          <circle
            className={`ins-ring-arc ins-ring-arc--${tone}`}
            cx="42"
            cy="42"
            r={radius}
            strokeDasharray={circumference}
            strokeDashoffset={dashOffset}
            transform="rotate(-90 42 42)"
          />
        </svg>
        <span className="ins-ring-center">{valueLabel}</span>
      </div>
      <div className="ins-ring-copy">
        <strong className="ins-ring-label">{label}</strong>
        <span className="ins-ring-sub">{subLabel}</span>
      </div>
    </div>
  );
}

/**
 * Signed-out visual welcome plate showcasing the three bespoke studio illustrations
 * so first-time visitors grasp the dashboard visually before signing in.
 */
export function InsightsVisualShowcase({ onPreviewSample }: { onPreviewSample: () => void }) {
  return (
    <section className="ins-showcase-plate" aria-label="Personal coding insights overview">
      <div className="ins-showcase-hero">
        <div className="ins-showcase-hero__copy">
          <h2>See every coding session clearly — without giving up your code.</h2>
          <p>
            Track time spent per session, daily coding squares, warm prompt-cache reuse, exact
            pipeline crash points, and plain-English fixes for every error code you encounter.
          </p>
        </div>
        <div className="ins-showcase-hero__actions">
          <Link
            href="/auth?return_to=%2Faccount%2Finsights"
            className="acct-action-btn acct-action-btn--primary"
          >
            Sign In
          </Link>
          <Link
            href="/auth?mode=signup&return_to=%2Faccount%2Finsights"
            className="ins-showcase-btn-ghost"
          >
            Create Free Account
          </Link>
          <button
            type="button"
            className="ins-showcase-btn-ghost"
            onClick={onPreviewSample}
          >
            Preview Sample Dashboard
          </button>
        </div>
      </div>

      <div className="ins-visual-trio" aria-label="How MEOW/ACC visualizes your coding telemetry">
        {VISUAL_GUIDE_ITEMS.map((item) => (
          <figure key={item.id} className="ins-visual-tile">
            <div className="ins-visual-tile__media">
              <img
                src={item.src}
                alt={item.alt}
                width={960}
                height={540}
                loading="eager"
              />
            </div>
            <figcaption className="ins-visual-tile__caption">
              <h3>{item.title}</h3>
              <p>{item.caption}</p>
            </figcaption>
          </figure>
        ))}
      </div>
    </section>
  );
}

/**
 * Collapsible illustrated "How to read your dashboard" visual pedagogy strip.
 */
export function InsightsVisualGuideStrip({
  open,
  onToggle,
}: {
  open: boolean;
  onToggle: () => void;
}) {
  return (
    <section className="ins-guide-plate" aria-label="Visual guide to reading this dashboard">
      <div className="ins-guide-plate__head">
        <div>
          <h2>Visual guide: how to read your insights in 10 seconds</h2>
          <p>A quick show-don&apos;t-tell key to your squares, crash pipeline, and token cache.</p>
        </div>
        <button
          type="button"
          className="ins-clear-pin"
          aria-expanded={open}
          onClick={onToggle}
        >
          {open ? 'Hide visual guide' : 'Show visual guide'}
        </button>
      </div>

      {open && (
        <div className="ins-visual-trio ins-visual-trio--compact">
          {VISUAL_GUIDE_ITEMS.map((item) => (
            <figure key={item.id} className="ins-visual-tile">
              <div className="ins-visual-tile__media">
                <img
                  src={item.src}
                  alt={item.alt}
                  width={960}
                  height={540}
                  loading="lazy"
                />
              </div>
              <figcaption className="ins-visual-tile__caption">
                <h3>{item.title}</h3>
                <p>{item.caption}</p>
              </figcaption>
            </figure>
          ))}
        </div>
      )}
    </section>
  );
}

interface InsightsVisualOverviewProps {
  kpis: AccountInsightsKpis;
  calendar: ContributionCalendar;
  crashLocations: CrashLocationBreakdown[];
  activeStageFilter: StageGroupFilter | null;
  onSelectStageFilter: (next: StageGroupFilter | null) => void;
}

/**
 * Familiar consumer-grade visual overview:
 * 1. Apple-Fitness / Screen-Time style Radial Health Rings (Stability, Cache Reuse, Verified Ships)
 * 2. Screen-Time / Strava style Weekly Coding Rhythm vertical bar chart (Sun-Sat)
 * 3. Interactive 5-Stage Visual Execution Pipeline that cross-filters errors & sessions on click
 */
export function InsightsVisualOverview({
  kpis,
  calendar,
  crashLocations,
  activeStageFilter,
  onSelectStageFilter,
}: InsightsVisualOverviewProps) {
  const [hoveredWeekday, setHoveredWeekday] = useState<number | null>(null);

  const weekdayStats = useMemo(() => {
    const totals = Array.from({ length: 7 }, (_, weekday) => ({
      weekday,
      label: WEEKDAY_LABELS[weekday],
      full: WEEKDAY_FULL[weekday],
      activeTimeMs: 0,
      sessions: 0,
      tokens: 0,
      crashes: 0,
    }));
    for (const day of calendar.days) {
      const idx = day.weekday >= 0 && day.weekday <= 6 ? day.weekday : 0;
      totals[idx].activeTimeMs += day.active_time_ms;
      totals[idx].sessions += day.sessions;
      totals[idx].tokens += day.total_tokens;
      totals[idx].crashes += day.crashed_sessions;
    }
    const maxTimeMs = Math.max(1, ...totals.map((d) => d.activeTimeMs));
    const maxSessions = Math.max(1, ...totals.map((d) => d.sessions));
    let peakIdx = 0;
    for (let i = 1; i < totals.length; i++) {
      if (totals[i].activeTimeMs > totals[peakIdx].activeTimeMs) {
        peakIdx = i;
      }
    }
    return {
      totals,
      maxTimeMs,
      maxSessions,
      peakIdx,
      peakName: totals[peakIdx]?.activeTimeMs > 0 ? WEEKDAY_SINGULAR[peakIdx] : kpis.peak_weekday,
    };
  }, [calendar.days, kpis.peak_weekday]);

  const activeWeekday =
    hoveredWeekday !== null
      ? weekdayStats.totals[hoveredWeekday]
      : weekdayStats.totals[weekdayStats.peakIdx];

  const pipelineNodes = useMemo(() => {
    return PIPELINE_STOPS.map((stop) => {
      const matching = crashLocations.filter((loc) => stop.stages.includes(loc.stage));
      const crashCount = matching.reduce((acc, item) => acc + item.crash_count, 0);
      const fatalCount = matching.reduce((acc, item) => acc + item.fatal_count, 0);
      const topCode = matching.find((item) => item.top_error_code)?.top_error_code ?? null;
      return {
        ...stop,
        crashCount,
        fatalCount,
        topCode,
      };
    });
  }, [crashLocations]);

  const stabilityTone: RadialRingProps['tone'] =
    kpis.crash_free_session_rate_pct >= 95
      ? 'emerald'
      : kpis.crash_free_session_rate_pct >= 85
        ? 'amber'
        : 'pink';

  const cacheSubLabel =
    kpis.prompt_tokens > 0
      ? kpis.estimated_cache_saved_usd != null && kpis.estimated_cache_saved_usd > 0
        ? `${formatTokensPlain(kpis.cached_prompt_tokens)} reused (~${formatUsdPlain(kpis.estimated_cache_saved_usd)} saved)`
        : `${formatTokensPlain(kpis.cached_prompt_tokens)} tokens served warm`
      : 'Waiting for prompt telemetry';

  const stabilitySubLabel =
    kpis.total_sessions > 0
      ? `${kpis.completed_sessions} of ${kpis.total_sessions} sessions ran clean`
      : 'No sessions logged yet';

  const shipSubLabel =
    kpis.total_turns > 0
      ? `${kpis.verified_ships} of ${kpis.total_turns} turns verified`
      : 'Tracks verified builds & tests';

  return (
    <div className="ins-visual-overview">
      {/* Familiar Health Rings + Weekly Coding Rhythm Row */}
      <div className="ins-familiar-grid">
        <section className="ins-panel ins-rings-panel" aria-label="Session health gauges">
          <div className="ins-panel__head">
            <div>
              <h2>Health at a glance</h2>
              <p>Three simple dials showing stability, cache efficiency, and verified delivery.</p>
            </div>
          </div>

          <div className="ins-rings-row">
            <RadialHealthRing
              label="Crash-Free Rate"
              pct={kpis.crash_free_session_rate_pct}
              tone={stabilityTone}
              valueLabel={formatRingPct(kpis.crash_free_session_rate_pct)}
              subLabel={stabilitySubLabel}
            />
            <RadialHealthRing
              label="Cache Reuse"
              pct={kpis.cache_reuse_pct}
              tone="ultra"
              valueLabel={formatRingPct(kpis.cache_reuse_pct)}
              subLabel={cacheSubLabel}
            />
            <RadialHealthRing
              label="Verified Ships"
              pct={kpis.verified_ship_rate_pct}
              tone="emerald"
              valueLabel={formatRingPct(kpis.verified_ship_rate_pct)}
              subLabel={shipSubLabel}
            />
          </div>
        </section>

        <section className="ins-panel ins-weekday-panel" aria-label="Weekly coding rhythm">
          <div className="ins-panel__head">
            <div>
              <h2>Weekly coding rhythm</h2>
              <p>
                {activeWeekday && activeWeekday.sessions > 0 ? (
                  <>
                    <strong>{activeWeekday.full}</strong>:{' '}
                    {formatDurationPlain(activeWeekday.activeTimeMs)} across{' '}
                    {activeWeekday.sessions} session{activeWeekday.sessions === 1 ? '' : 's'}
                    {activeWeekday.crashes > 0
                      ? ` · ${activeWeekday.crashes} crashed`
                      : ' · 0 crashes'}
                  </>
                ) : (
                  'Hover any weekday bar to compare active coding hours across the week.'
                )}
              </p>
            </div>
            <span className="ins-pill-mono">Peak: {weekdayStats.peakName}</span>
          </div>

          <div
            className="ins-weekday-bars"
            role="list"
            aria-label="Active coding time by day of week"
            onMouseLeave={() => setHoveredWeekday(null)}
          >
            {weekdayStats.totals.map((day) => {
              const heightPct =
                day.activeTimeMs > 0
                  ? Math.max(12, Math.round((day.activeTimeMs / weekdayStats.maxTimeMs) * 100))
                  : 4;
              const isPeak = day.weekday === weekdayStats.peakIdx && day.activeTimeMs > 0;
              const isHovered = hoveredWeekday === day.weekday;
              return (
                <button
                  key={day.label}
                  type="button"
                  role="listitem"
                  className={`ins-weekday-col ${isPeak ? 'is-peak' : ''} ${isHovered ? 'is-hovered' : ''}`}
                  onMouseEnter={() => setHoveredWeekday(day.weekday)}
                  onFocus={() => setHoveredWeekday(day.weekday)}
                  onBlur={() => setHoveredWeekday(null)}
                  aria-label={`${day.full}: ${formatDurationPlain(day.activeTimeMs)}, ${day.sessions} sessions, ${day.crashes} crashes`}
                >
                  <span className="ins-weekday-val">
                    {formatDurationCompact(day.activeTimeMs)}
                  </span>
                  <div className="ins-weekday-track">
                    {day.crashes > 0 && (
                      <span
                        className="ins-weekday-crash-dot"
                        title={`${day.crashes} crash${day.crashes === 1 ? '' : 'es'} on ${day.full}`}
                        aria-hidden="true"
                      />
                    )}
                    <span
                      className="ins-weekday-fill"
                      style={{ height: `${heightPct}%` }}
                    />
                  </div>
                  <span className="ins-weekday-lbl">{day.label}</span>
                </button>
              );
            })}
          </div>
        </section>
      </div>

      {/* Interactive 5-Stage Visual Execution Pipeline */}
      <section className="ins-pipeline-plate" aria-label="Visual session execution pipeline">
        <div className="ins-plate__head">
          <div>
            <h2>Session checkpoint map</h2>
            <p className="ins-plate__sub">
              Every coding turn passes through these 5 stages. Click any stage to filter matching
              error codes and sessions below.
            </p>
          </div>
          {activeStageFilter ? (
            <button
              type="button"
              className="ins-clear-pin"
              onClick={() => onSelectStageFilter(null)}
            >
              Clear stage filter ({activeStageFilter.label}) ×
            </button>
          ) : (
            <span className="ins-pipeline-legend">
              <span className="ins-pipeline-legend__item">
                <i className="ins-pipe-dot ins-pipe-dot--ok" /> Smooth
              </span>
              <span className="ins-pipeline-legend__item">
                <i className="ins-pipe-dot ins-pipe-dot--crash" /> Crash caught
              </span>
            </span>
          )}
        </div>

        <div className="ins-pipeline-track" role="group" aria-label="Filter by execution stage">
          {pipelineNodes.map((node, idx) => {
            const hasCrashes = node.crashCount > 0;
            const isSelected = activeStageFilter?.id === node.id;
            return (
              <div key={node.id} className="ins-pipeline-step-wrap">
                {idx > 0 && <span className="ins-pipeline-connector" aria-hidden="true" />}
                <button
                  type="button"
                  className={`ins-pipeline-node ${hasCrashes ? 'is-crash' : 'is-smooth'} ${isSelected ? 'is-selected' : ''}`}
                  aria-pressed={isSelected}
                  onClick={() =>
                    onSelectStageFilter(
                      isSelected
                        ? null
                        : {
                            id: node.id,
                            label: node.label,
                            stages: node.stages,
                          },
                    )
                  }
                >
                  <div className="ins-pipeline-node__top">
                    <span className="ins-pipeline-node__icon">
                      <PipelineNodeIcon id={node.id} />
                    </span>
                    <span className={`ins-pipeline-status ${hasCrashes ? 'is-crash' : 'is-smooth'}`}>
                      {hasCrashes
                        ? `${node.crashCount} crash${node.crashCount === 1 ? '' : 'es'}`
                        : 'Smooth'}
                    </span>
                  </div>
                  <strong className="ins-pipeline-node__title">{node.label}</strong>
                  <span className="ins-pipeline-node__desc">
                    {hasCrashes && node.topCode ? `Top: ${node.topCode}` : node.shortDesc}
                  </span>
                </button>
              </div>
            );
          })}
        </div>
      </section>
    </div>
  );
}
