// [LAYER: UI]
//! Types, plain-English formatters, and honest opt-in sample preview generator
//! for the personalized account insights dashboard (`meowacc.account.insights/v1`).

export type SessionLifecycleStatus = 'active' | 'completed' | 'crashed' | 'aborted' | 'timed_out';
export type ErrorResolutionStatus = 'needs_attention' | 'acknowledged' | 'resolved';
export type ErrorSeverity = 'critical' | 'high' | 'medium' | 'low';
export type InsightsHealthGrade = 'thriving' | 'steady' | 'needs_attention' | 'getting_started';
export type HeatmapMetricLens = 'activity' | 'tokens' | 'time' | 'errors';

export interface PlainEnglishInsight {
  id: string;
  tone: 'positive' | 'info' | 'warning' | 'action' | string;
  headline: string;
  plain_summary: string;
  metric_badge: string;
  next_step: string;
  target_section?: string;
}

export interface AccountInsightsKpis {
  total_sessions: number;
  completed_sessions: number;
  crashed_sessions: number;
  crash_free_session_rate_pct: number;
  active_time_ms: number;
  avg_session_ms: number;
  longest_session_ms: number;
  total_turns: number;
  verified_ships: number;
  verified_ship_rate_pct: number;
  total_tokens: number;
  prompt_tokens: number;
  cached_prompt_tokens: number;
  completion_tokens: number;
  reasoning_tokens: number;
  cache_reuse_pct: number;
  metered_tokens?: number;
  non_metered_tokens?: number;
  estimated_usd: number;
  estimated_cache_saved_usd?: number | null;
  lines_changed: number;
  total_error_hits: number;
  open_error_codes_count: number;
  critical_open_errors_count: number;
  current_streak_days: number;
  longest_streak_days: number;
  active_days_count: number;
  peak_weekday: string;
}

export interface ContributionDayCell {
  day_utc: string;
  weekday: number; // 0 = Sun .. 6 = Sat
  sessions: number;
  crashed_sessions: number;
  turns: number;
  verified_ships: number;
  active_time_ms: number;
  total_tokens: number;
  cached_prompt_tokens: number;
  estimated_usd: number;
  error_count: number;
  lines_changed: number;
  activity_level: number; // 0..4
  tokens_level: number;
  time_level: number;
  error_level: number;
  has_crash: boolean;
  top_model: string;
  top_harness: string;
}

export interface ContributionCalendar {
  from_day_utc: string;
  to_day_utc: string;
  total_days: number;
  active_days: number;
  max_day_tokens: number;
  max_day_time_ms: number;
  max_day_sessions: number;
  days: ContributionDayCell[];
}

export interface CrashLocationBreakdown {
  stage: string;
  plain_label: string;
  plain_explanation: string;
  recommended_action: string;
  crash_count: number;
  fatal_count: number;
  recovered_count: number;
  share_pct: number;
  top_component: string | null;
  top_error_code: string | null;
  last_crashed_at_ms: number;
}

export interface EnrichedErrorCodeDiagnostic {
  code: string;
  plain_title: string;
  what_happened: string;
  how_to_fix: string;
  source: string;
  source_label: string;
  severity: ErrorSeverity;
  stage: string;
  stage_label: string;
  http_status: number | null;
  exit_code: number | null;
  retryable: boolean;
  occurrences: number;
  affected_sessions: number;
  crashed_sessions: number;
  first_seen_ms: number;
  last_seen_ms: number;
  last_session_id: string;
  last_provider: string;
  last_model: string;
  last_harness: string;
  resolution_status: ErrorResolutionStatus;
  resolution_note: string | null;
  resolved_at_ms: number | null;
}

export interface SessionTimelineEntry {
  session_id: string;
  harness: string;
  primary_provider: string;
  primary_model: string;
  started_at_ms: number;
  last_event_at_ms: number;
  active_duration_ms: number;
  wall_duration_ms: number;
  llm_wait_ms: number;
  tool_exec_ms: number;
  approval_wait_ms: number;
  turn_count: number;
  verified_shipped_turns: number;
  total_tokens: number;
  cached_prompt_tokens: number;
  cache_reuse_pct: number;
  estimated_usd: number;
  lines_changed: number;
  status: SessionLifecycleStatus;
  status_label: string;
  crashed: boolean;
  crash_stage: string | null;
  crash_stage_label: string | null;
  crash_component: string | null;
  crash_signal: string | null;
  crash_error_code: string | null;
  crash_fatal: boolean;
  recovered_via: string | null;
  error_codes: string[];
  plain_verdict: string;
}

export interface PersonalModelUsage {
  provider: string;
  model: string;
  sessions: number;
  turns: number;
  total_tokens: number;
  cached_prompt_tokens: number;
  cache_reuse_pct: number;
  active_time_ms: number;
  estimated_usd: number;
  crashed_sessions: number;
  token_share_pct: number;
}

export interface PersonalHarnessUsage {
  harness: string;
  sessions: number;
  turns: number;
  active_time_ms: number;
  total_tokens: number;
  crashed_sessions: number;
  session_share_pct: number;
}

export interface DurationBucket {
  id: string;
  label: string;
  range_label: string;
  sessions: number;
  share_pct: number;
}

export interface AccountInsightsResponse {
  schema: string;
  generated_at_ms: number;
  account_id: string;
  org_id: string;
  scope: 'personal' | 'workspace' | string;
  window_days: number;
  has_personal_data: boolean;
  health_grade: InsightsHealthGrade;
  headline_story: string;
  takeaways: PlainEnglishInsight[];
  kpis: AccountInsightsKpis;
  calendar: ContributionCalendar;
  duration_buckets: DurationBucket[];
  crash_locations: CrashLocationBreakdown[];
  error_codes: EnrichedErrorCodeDiagnostic[];
  recent_sessions: SessionTimelineEntry[];
  models: PersonalModelUsage[];
  harnesses: PersonalHarnessUsage[];
}

export function formatDurationPlain(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return '0m';
  const totalSecs = Math.round(ms / 1000);
  if (totalSecs < 60) return `${totalSecs}s`;
  const mins = Math.floor(totalSecs / 60);
  const secs = totalSecs % 60;
  if (mins < 60) return secs > 0 && mins < 10 ? `${mins}m ${secs}s` : `${mins}m`;
  const hrs = Math.floor(mins / 60);
  const remMins = mins % 60;
  return remMins > 0 ? `${hrs}h ${remMins}m` : `${hrs}h`;
}

export function formatTokensPlain(tokens: number): string {
  if (!Number.isFinite(tokens) || tokens <= 0) return '0';
  if (tokens >= 1_000_000_000) return `${(tokens / 1_000_000_000).toFixed(2)}B`;
  if (tokens >= 1_000_000) return `${(tokens / 1_000_000).toFixed(2)}M`;
  if (tokens >= 1_000) return `${(tokens / 1_000).toFixed(1)}K`;
  return Math.round(tokens).toLocaleString();
}

export function formatUsdPlain(usd: number): string {
  if (!Number.isFinite(usd) || usd <= 0) return '$0.00';
  if (usd < 0.01) return '<$0.01';
  if (usd >= 1000) return `$${usd.toLocaleString(undefined, { maximumFractionDigits: 0 })}`;
  return `$${usd.toFixed(2)}`;
}

export function formatCalendarDateLong(dayUtc: string): string {
  const parsed = new Date(`${dayUtc}T12:00:00Z`);
  if (Number.isNaN(parsed.getTime())) return dayUtc;
  return parsed.toLocaleDateString('en-US', {
    weekday: 'short',
    month: 'short',
    day: 'numeric',
    year: 'numeric',
    timeZone: 'UTC',
  });
}

export function formatTimestampShort(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return '—';
  const d = new Date(ms);
  if (Number.isNaN(d.getTime())) return '—';
  return d.toLocaleString('en-US', {
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  });
}

/**
 * Deterministic, explicitly labeled sample walkthrough dataset for brand-new users
 * who opt in to "Preview with Sample Data" so they can immediately see how the
 * activity squares, crash map, and error-code triage work before connecting a harness.
 */
export function buildIllustrativeInsightsPreview(windowDays: number): AccountInsightsResponse {
  const now = Date.now();
  const today = new Date();
  today.setUTCHours(0, 0, 0, 0);
  const count = Math.min(365, Math.max(30, windowDays));

  const days: ContributionDayCell[] = [];
  let activeDays = 0;
  let totalSessions = 0;
  let crashedSessions = 0;
  let totalTokens = 0;
  let totalCached = 0;
  let totalTimeMs = 0;
  let totalTurns = 0;
  let totalShips = 0;
  let totalUsd = 0;
  let totalLines = 0;
  let maxDayTokens = 0;
  let maxDayTimeMs = 0;
  let maxDaySessions = 0;

  for (let i = count - 1; i >= 0; i--) {
    const d = new Date(today.getTime() - i * 86_400_000);
    const dayUtc = d.toISOString().slice(0, 10);
    const weekday = d.getUTCDay();
    // Deterministic realistic coding cadence (busier Tue-Thu, lighter weekends, recent 6-day streak)
    const hash = ((i * 2654435761) >>> 0) % 100;
    const weekend = weekday === 0 || weekday === 6;
    const isSampleCrashDay = i === 2 || i === 11 || i === 29;
    const isRecentStreak = i < 6;
    const active =
      isRecentStreak || isSampleCrashDay || (!weekend && hash < 74) || (weekend && hash < 26);

    if (!active) {
      days.push({
        day_utc: dayUtc,
        weekday,
        sessions: 0,
        crashed_sessions: 0,
        turns: 0,
        verified_ships: 0,
        active_time_ms: 0,
        total_tokens: 0,
        cached_prompt_tokens: 0,
        estimated_usd: 0,
        error_count: 0,
        lines_changed: 0,
        activity_level: 0,
        tokens_level: 0,
        time_level: 0,
        error_level: 0,
        has_crash: false,
        top_model: '',
        top_harness: '',
      });
      continue;
    }

    activeDays += 1;
    const intensity = isRecentStreak ? ((i % 4) + 1) : ((hash % 4) + 1);
    const sessions = intensity === 4 ? 5 : intensity === 3 ? 3 : intensity === 2 ? 2 : 1;
    const turns = sessions * (3 + (hash % 4));
    const ships = Math.max(1, turns - (hash % 2));
    const timeMs = sessions * (11 + (hash % 18)) * 60_000;
    const tokens = turns * (24_000 + (hash % 16) * 2_000);
    const cached = Math.round(tokens * 0.68);
    const hasCrash = i === 2 || i === 11 || i === 29;
    const errCount = hasCrash ? 2 : hash % 11 === 0 ? 1 : 0;
    const usd = Number(((tokens / 1_000_000) * 1.85).toFixed(2));
    const lines = ships * (28 + (hash % 35));

    totalSessions += sessions;
    if (hasCrash) crashedSessions += 1;
    totalTurns += turns;
    totalShips += ships;
    totalTimeMs += timeMs;
    totalTokens += tokens;
    totalCached += cached;
    totalUsd += usd;
    totalLines += lines;
    maxDayTokens = Math.max(maxDayTokens, tokens);
    maxDayTimeMs = Math.max(maxDayTimeMs, timeMs);
    maxDaySessions = Math.max(maxDaySessions, sessions);

    days.push({
      day_utc: dayUtc,
      weekday,
      sessions,
      crashed_sessions: hasCrash ? 1 : 0,
      turns,
      verified_ships: ships,
      active_time_ms: timeMs,
      total_tokens: tokens,
      cached_prompt_tokens: cached,
      estimated_usd: usd,
      error_count: errCount,
      lines_changed: lines,
      activity_level: intensity,
      tokens_level: intensity,
      time_level: Math.min(4, Math.max(1, Math.ceil(timeMs / (45 * 60_000)))),
      error_level: hasCrash ? 4 : errCount > 0 ? 2 : 0,
      has_crash: hasCrash,
      top_model: hash % 3 === 0 ? 'gpt-5.4' : 'claude-sonnet-4-5',
      top_harness: hash % 4 === 0 ? 'claude-code' : 'meowacc',
    });
  }

  const promptTokens = Math.round(totalTokens * 0.91);
  const completionTokens = Math.max(0, totalTokens - promptTokens);
  const crashFreePct =
    totalSessions > 0 ? Number((((totalSessions - crashedSessions) / totalSessions) * 100).toFixed(1)) : 100;
  const weekdayNames = [
    'Sunday',
    'Monday',
    'Tuesday',
    'Wednesday',
    'Thursday',
    'Friday',
    'Saturday',
  ];
  const weekdayTime = [0, 0, 0, 0, 0, 0, 0];
  for (const cell of days) {
    if (cell.weekday >= 0 && cell.weekday <= 6) {
      weekdayTime[cell.weekday] += cell.active_time_ms;
    }
  }
  let peakWeekdayIdx = 3;
  for (let w = 0; w < 7; w++) {
    if (weekdayTime[w] > weekdayTime[peakWeekdayIdx]) {
      peakWeekdayIdx = w;
    }
  }
  const peakWeekdayName = weekdayNames[peakWeekdayIdx];

  return {
    schema: 'meowacc.account.insights/v1',
    generated_at_ms: now,
    account_id: 'sample_preview',
    org_id: 'sample_workspace',
    scope: 'personal',
    window_days: count,
    has_personal_data: true,
    health_grade: 'steady',
    headline_story: `Sample preview: ${formatDurationPlain(totalTimeMs)} across ${totalSessions} coding sessions (${formatTokensPlain(totalTokens)} tokens). ${crashFreePct}% ran crash-free, with 2 open error codes to review.`,
    takeaways: [
      {
        id: 'sample-crash',
        tone: 'action',
        headline: 'Most crashes happened during Sandbox & Command Runner',
        plain_summary:
          '2 of 3 crashes occurred when a full test suite hit the memory ceiling (TOOL_EXIT_137). Running targeted crate tests avoids OOM kills.',
        metric_badge: '2 crashes',
        next_step: 'Split workspace test runs or raise sandbox memory limits.',
        target_section: 'crashes',
      },
      {
        id: 'sample-cache',
        tone: 'positive',
        headline: 'Prompt caching reused 68% of your context',
        plain_summary: `${formatTokensPlain(totalCached)} prompt tokens were served from cache, saving roughly $${((totalCached / 1_000_000) * 2.25).toFixed(2)} and keeping turn times crisp.`,
        metric_badge: '68.0% cached',
        next_step: 'Keep long builds in steady sessions so prefix caches stay warm.',
        target_section: 'models',
      },
      {
        id: 'sample-error',
        tone: 'warning',
        headline: 'HTTP_429: Provider rate limit reached',
        plain_summary:
          'Seen 5 times across 4 sessions during afternoon bursts. Enabling automatic failover removes this pause.',
        metric_badge: '5× open',
        next_step: 'Configure a backup route or mark addressed once your quota updates.',
        target_section: 'errors',
      },
    ],
    kpis: {
      total_sessions: totalSessions,
      completed_sessions: totalSessions - crashedSessions,
      crashed_sessions: crashedSessions,
      crash_free_session_rate_pct: crashFreePct,
      active_time_ms: totalTimeMs,
      avg_session_ms: Math.round(totalTimeMs / Math.max(1, totalSessions)),
      longest_session_ms: 78 * 60_000,
      total_turns: totalTurns,
      verified_ships: totalShips,
      verified_ship_rate_pct: Number(((totalShips / Math.max(1, totalTurns)) * 100).toFixed(1)),
      total_tokens: totalTokens,
      prompt_tokens: promptTokens,
      cached_prompt_tokens: totalCached,
      completion_tokens: completionTokens,
      reasoning_tokens: Math.round(completionTokens * 0.35),
      cache_reuse_pct: 68.0,
      metered_tokens: totalTokens,
      non_metered_tokens: 0,
      estimated_usd: Number(totalUsd.toFixed(2)),
      estimated_cache_saved_usd: Number(((totalCached / 1_000_000) * 2.25).toFixed(2)),
      lines_changed: totalLines,
      total_error_hits: 9,
      open_error_codes_count: 2,
      critical_open_errors_count: 1,
      current_streak_days: 6,
      longest_streak_days: 14,
      active_days_count: activeDays,
      peak_weekday: peakWeekdayName,
    },
    calendar: {
      from_day_utc: days[0]?.day_utc ?? '',
      to_day_utc: days[days.length - 1]?.day_utc ?? '',
      total_days: days.length,
      active_days: activeDays,
      max_day_tokens: maxDayTokens,
      max_day_time_ms: maxDayTimeMs,
      max_day_sessions: maxDaySessions,
      days,
    },
    duration_buckets: [
      { id: 'quick', label: 'Quick Fixes', range_label: 'Under 5 min', sessions: Math.round(totalSessions * 0.24), share_pct: 24.0 },
      { id: 'feature', label: 'Focused Bursts', range_label: '5–20 min', sessions: Math.round(totalSessions * 0.44), share_pct: 44.0 },
      { id: 'deep', label: 'Deep Builds', range_label: '20–60 min', sessions: Math.round(totalSessions * 0.25), share_pct: 25.0 },
      { id: 'marathon', label: 'Marathon Sessions', range_label: '60+ min', sessions: Math.max(1, Math.round(totalSessions * 0.07)), share_pct: 7.0 },
    ],
    crash_locations: [
      {
        stage: 'sandbox_runtime',
        plain_label: 'Sandbox & Command Runner',
        plain_explanation: 'An isolated shell command ran out of memory, hit a timeout, or was blocked by sandbox boundaries.',
        recommended_action: 'Increase command memory/timeout limits or split large test suites into smaller targeted runs.',
        crash_count: 2,
        fatal_count: 2,
        recovered_count: 0,
        share_pct: 66.7,
        top_component: 'cargo_test_runner',
        top_error_code: 'TOOL_EXIT_137',
        last_crashed_at_ms: now - 2 * 86_400_000,
      },
      {
        stage: 'provider_transport',
        plain_label: 'AI Provider Connection',
        plain_explanation: 'The AI provider API timed out, dropped the connection, returned a 5xx error, or rate-limited requests.',
        recommended_action: 'Enable provider failover or switch to a steadier backup route during peak rate-limit windows.',
        crash_count: 1,
        fatal_count: 0,
        recovered_count: 1,
        share_pct: 33.3,
        top_component: 'anthropic_sse',
        top_error_code: 'HTTP_529',
        last_crashed_at_ms: now - 11 * 86_400_000,
      },
    ],
    error_codes: [
      {
        code: 'TOOL_EXIT_137',
        plain_title: 'Local command killed (out of memory)',
        what_happened: 'The operating system or sandbox terminated a running build or test command with exit code 137 (OOM).',
        how_to_fix: 'Run narrower test targets instead of the whole workspace, or raise the memory limit for your build runner.',
        source: 'sandbox',
        source_label: 'Sandbox',
        severity: 'critical',
        stage: 'sandbox_runtime',
        stage_label: 'Sandbox & Command Runner',
        http_status: null,
        exit_code: 137,
        retryable: false,
        occurrences: 2,
        affected_sessions: 2,
        crashed_sessions: 2,
        first_seen_ms: now - 14 * 86_400_000,
        last_seen_ms: now - 2 * 86_400_000,
        last_session_id: 'sess-sample-oom-42',
        last_provider: 'anthropic',
        last_model: 'claude-sonnet-4-5',
        last_harness: 'meowacc',
        resolution_status: 'needs_attention',
        resolution_note: null,
        resolved_at_ms: null,
      },
      {
        code: 'HTTP_429',
        plain_title: 'Provider rate limit reached',
        what_happened: 'Your AI provider temporarily paused requests because too many tokens or calls arrived in one minute.',
        how_to_fix: 'Wait 30-60 seconds, enable automatic model fallback, or increase your provider tier quota.',
        source: 'provider',
        source_label: 'AI Provider',
        severity: 'medium',
        stage: 'provider_transport',
        stage_label: 'AI Provider Connection',
        http_status: 429,
        exit_code: null,
        retryable: true,
        occurrences: 5,
        affected_sessions: 4,
        crashed_sessions: 0,
        first_seen_ms: now - 21 * 86_400_000,
        last_seen_ms: now - 18 * 3_600_000,
        last_session_id: 'sess-sample-api-19',
        last_provider: 'openai',
        last_model: 'gpt-5.4',
        last_harness: 'claude-code',
        resolution_status: 'needs_attention',
        resolution_note: null,
        resolved_at_ms: null,
      },
      {
        code: 'HTTP_529',
        plain_title: 'AI provider temporarily overloaded',
        what_happened: "The provider's inference cluster was saturated and dropped incoming requests.",
        how_to_fix: 'Configure a secondary provider route or retry after a short backoff.',
        source: 'provider',
        source_label: 'AI Provider',
        severity: 'medium',
        stage: 'provider_transport',
        stage_label: 'AI Provider Connection',
        http_status: 529,
        exit_code: null,
        retryable: true,
        occurrences: 2,
        affected_sessions: 1,
        crashed_sessions: 1,
        first_seen_ms: now - 12 * 86_400_000,
        last_seen_ms: now - 11 * 86_400_000,
        last_session_id: 'sess-sample-failover-07',
        last_provider: 'anthropic',
        last_model: 'claude-sonnet-4-5',
        last_harness: 'meowacc',
        resolution_status: 'resolved',
        resolution_note: 'Added fallback model route for peak hours',
        resolved_at_ms: now - 10 * 86_400_000,
      },
    ],
    recent_sessions: [
      {
        session_id: 'sess-sample-feature-88',
        harness: 'meowacc',
        primary_provider: 'anthropic',
        primary_model: 'claude-sonnet-4-5',
        started_at_ms: now - 3 * 3_600_000,
        last_event_at_ms: now - 2 * 3_600_000,
        active_duration_ms: 28 * 60_000,
        wall_duration_ms: 34 * 60_000,
        llm_wait_ms: 14 * 60_000,
        tool_exec_ms: 11 * 60_000,
        approval_wait_ms: 3 * 60_000,
        turn_count: 9,
        verified_shipped_turns: 9,
        total_tokens: 412_000,
        cached_prompt_tokens: 298_000,
        cache_reuse_pct: 77.4,
        estimated_usd: 0.64,
        lines_changed: 318,
        status: 'completed',
        status_label: 'Finished cleanly',
        crashed: false,
        crash_stage: null,
        crash_stage_label: null,
        crash_component: null,
        crash_signal: null,
        crash_error_code: null,
        crash_fatal: false,
        recovered_via: null,
        error_codes: [],
        plain_verdict: 'Smooth 28m session — shipped 9 verified turns (318 lines).',
      },
      {
        session_id: 'sess-sample-oom-42',
        harness: 'meowacc',
        primary_provider: 'anthropic',
        primary_model: 'claude-sonnet-4-5',
        started_at_ms: now - 2 * 86_400_000 - 20 * 60_000,
        last_event_at_ms: now - 2 * 86_400_000,
        active_duration_ms: 19 * 60_000,
        wall_duration_ms: 21 * 60_000,
        llm_wait_ms: 6 * 60_000,
        tool_exec_ms: 12 * 60_000,
        approval_wait_ms: 1 * 60_000,
        turn_count: 5,
        verified_shipped_turns: 3,
        total_tokens: 248_000,
        cached_prompt_tokens: 126_000,
        cache_reuse_pct: 55.0,
        estimated_usd: 0.42,
        lines_changed: 104,
        status: 'crashed',
        status_label: 'Crashed',
        crashed: true,
        crash_stage: 'sandbox_runtime',
        crash_stage_label: 'Sandbox & Command Runner',
        crash_component: 'cargo_test_runner',
        crash_signal: 'sigkill_oom',
        crash_error_code: 'TOOL_EXIT_137',
        crash_fatal: true,
        recovered_via: null,
        error_codes: ['TOOL_EXIT_137'],
        plain_verdict: 'Stopped unexpectedly during Sandbox & Command Runner.',
      },
      {
        session_id: 'sess-sample-api-19',
        harness: 'claude-code',
        primary_provider: 'openai',
        primary_model: 'gpt-5.4',
        started_at_ms: now - 19 * 3_600_000,
        last_event_at_ms: now - 18 * 3_600_000,
        active_duration_ms: 14 * 60_000,
        wall_duration_ms: 16 * 60_000,
        llm_wait_ms: 9 * 60_000,
        tool_exec_ms: 4 * 60_000,
        approval_wait_ms: 1 * 60_000,
        turn_count: 6,
        verified_shipped_turns: 5,
        total_tokens: 294_000,
        cached_prompt_tokens: 175_000,
        cache_reuse_pct: 64.1,
        estimated_usd: 0.51,
        lines_changed: 162,
        status: 'completed',
        status_label: 'Finished cleanly',
        crashed: false,
        crash_stage: null,
        crash_stage_label: null,
        crash_component: null,
        crash_signal: null,
        crash_error_code: null,
        crash_fatal: false,
        recovered_via: null,
        error_codes: ['HTTP_429'],
        plain_verdict: 'Finished in 14m, with 1 error code logged along the way.',
      },
    ],
    models: [
      {
        provider: 'anthropic',
        model: 'claude-sonnet-4-5',
        sessions: Math.round(totalSessions * 0.68),
        turns: Math.round(totalTurns * 0.69),
        total_tokens: Math.round(totalTokens * 0.71),
        cached_prompt_tokens: Math.round(totalCached * 0.74),
        cache_reuse_pct: 71.2,
        active_time_ms: Math.round(totalTimeMs * 0.67),
        estimated_usd: Number((totalUsd * 0.68).toFixed(2)),
        crashed_sessions: 2,
        token_share_pct: 71.0,
      },
      {
        provider: 'openai',
        model: 'gpt-5.4',
        sessions: Math.max(1, totalSessions - Math.round(totalSessions * 0.68)),
        turns: Math.max(1, totalTurns - Math.round(totalTurns * 0.69)),
        total_tokens: Math.max(1, totalTokens - Math.round(totalTokens * 0.71)),
        cached_prompt_tokens: Math.max(1, totalCached - Math.round(totalCached * 0.74)),
        cache_reuse_pct: 61.5,
        active_time_ms: Math.max(1, totalTimeMs - Math.round(totalTimeMs * 0.67)),
        estimated_usd: Number((totalUsd * 0.32).toFixed(2)),
        crashed_sessions: 1,
        token_share_pct: 29.0,
      },
    ],
    harnesses: [
      {
        harness: 'meowacc',
        sessions: Math.round(totalSessions * 0.74),
        turns: Math.round(totalTurns * 0.75),
        active_time_ms: Math.round(totalTimeMs * 0.76),
        total_tokens: Math.round(totalTokens * 0.74),
        crashed_sessions: 2,
        session_share_pct: 74.0,
      },
      {
        harness: 'claude-code',
        sessions: Math.max(1, totalSessions - Math.round(totalSessions * 0.74)),
        turns: Math.max(1, totalTurns - Math.round(totalTurns * 0.75)),
        active_time_ms: Math.max(1, totalTimeMs - Math.round(totalTimeMs * 0.76)),
        total_tokens: Math.max(1, totalTokens - Math.round(totalTokens * 0.74)),
        crashed_sessions: 1,
        session_share_pct: 26.0,
      },
    ],
  };
}
