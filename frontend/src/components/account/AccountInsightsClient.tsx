// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useMemo, useState } from 'react';
import {
  type AccountInsightsResponse,
  type ErrorResolutionStatus,
  buildIllustrativeInsightsPreview,
  formatDurationPlain,
  formatTimestampShort,
  formatTokensPlain,
  formatUsdPlain,
} from '../../account/insightsTypes';
import { useAccountInsights } from '../../account/useAccountInsights';
import { useAuthSession } from '../../auth/useAuthSession';
import { McpQuickConnect } from '../mcp/McpQuickConnect';
import { AccountShell } from './AccountShell';
import { ContributionHeatmap } from './ContributionHeatmap';
import {
  InsightsVisualGuideStrip,
  InsightsVisualOverview,
  InsightsVisualShowcase,
  type StageGroupFilter,
} from './InsightsVisualOverview';

const WINDOW_OPTIONS = [
  { days: 30, label: '30d' },
  { days: 90, label: '90d' },
  { days: 180, label: '180d' },
  { days: 365, label: '1y' },
] as const;

type ErrorFilterTab = 'needs_attention' | 'acknowledged' | 'resolved' | 'all';
type SessionFilterTab = 'all' | 'crashed' | 'errors' | 'clean';

function csvEscape(value: unknown): string {
  const s = value == null ? '' : String(value);
  if (/[",\n\r]/.test(s)) {
    return `"${s.replace(/"/g, '""')}"`;
  }
  return s;
}

function triggerFileDownload(filename: string, content: string, mimeType: string) {
  if (typeof window === 'undefined') return;
  try {
    const blob = new Blob([content], { type: mimeType });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
  } catch {
    // Ignore download errors in restricted environments
  }
}

function healthGradeMeta(grade: AccountInsightsResponse['health_grade']) {
  switch (grade) {
    case 'thriving':
      return { label: 'Thriving', cls: 'ins-grade ins-grade--ok' };
    case 'steady':
      return { label: 'Steady', cls: 'ins-grade ins-grade--info' };
    case 'needs_attention':
      return { label: 'Needs Attention', cls: 'ins-grade ins-grade--warn' };
    default:
      return { label: 'Getting Started', cls: 'ins-grade ins-grade--neutral' };
  }
}

export function AccountInsightsClient() {
  const auth = useAuthSession();
  const [windowDays, setWindowDays] = useState<number>(365);
  const [scope, setScope] = useState<'personal' | 'workspace'>('personal');
  const [previewSample, setPreviewSample] = useState<boolean>(() => {
    if (typeof window === 'undefined') return false;
    return new URLSearchParams(window.location.search).get('preview') === 'sample';
  });
  const [sampleErrorOverrides, setSampleErrorOverrides] = useState<
    Record<string, { status: ErrorResolutionStatus; note: string | null }>
  >({});

  const [errorTab, setErrorTab] = useState<ErrorFilterTab>('needs_attention');
  const [errorSearch, setErrorSearch] = useState('');
  const [editingNoteCode, setEditingNoteCode] = useState<string | null>(null);
  const [noteDraft, setNoteDraft] = useState('');

  const [sessionTab, setSessionTab] = useState<SessionFilterTab>('all');
  const [sessionSearch, setSessionSearch] = useState('');
  const [pinnedDayUtc, setPinnedDayUtc] = useState<string | null>(null);
  const [selectedStageFilter, setSelectedStageFilter] = useState<StageGroupFilter | null>(null);
  const [selectedModelFilter, setSelectedModelFilter] = useState<string | null>(null);
  const [expandedSessionId, setExpandedSessionId] = useState<string | null>(null);
  const [showVisualGuide, setShowVisualGuide] = useState<boolean>(true);
  const [showMcpConnect, setShowMcpConnect] = useState<boolean>(false);

  const isAuthed = Boolean(auth.session.authenticated && auth.session.account);
  const canReadWorkspace = auth.session.permissions.includes('ops:read');
  const effectiveScope: 'personal' | 'workspace' =
    scope === 'workspace' && canReadWorkspace ? 'workspace' : 'personal';
  const insights = useAccountInsights({
    enabled: isAuthed,
    days: windowDays,
    scope: effectiveScope,
    activeOrgId: auth.session.active_org_id,
  });

  const sampleData = useMemo(() => {
    if (!previewSample) return null;
    const base = buildIllustrativeInsightsPreview(windowDays);
    if (Object.keys(sampleErrorOverrides).length === 0) return base;
    const nextErrors = base.error_codes.map((e) => {
      const ov = sampleErrorOverrides[e.code];
      if (!ov) return e;
      return {
        ...e,
        resolution_status: ov.status,
        resolution_note: ov.note,
      };
    });
    const openCount = nextErrors.filter((e) => e.resolution_status === 'needs_attention').length;
    return {
      ...base,
      error_codes: nextErrors,
      kpis: { ...base.kpis, open_error_codes_count: openCount },
    };
  }, [previewSample, windowDays, sampleErrorOverrides]);

  // Never mix sample preview with real user data: only show sample when explicitly opted in.
  const activeData: AccountInsightsResponse | null = previewSample ? sampleData : insights.data;
  const openErrorsCount = activeData?.kpis.open_error_codes_count ?? 0;

  const filteredErrors = useMemo(() => {
    if (!activeData) return [];
    const q = errorSearch.trim().toLowerCase();
    return activeData.error_codes.filter((item) => {
      if (errorTab !== 'all' && item.resolution_status !== errorTab) return false;
      if (selectedStageFilter && !selectedStageFilter.stages.includes(item.stage)) return false;
      if (selectedModelFilter && item.last_model !== selectedModelFilter) return false;
      if (!q) return true;
      return (
        item.code.toLowerCase().includes(q) ||
        item.plain_title.toLowerCase().includes(q) ||
        item.stage_label.toLowerCase().includes(q) ||
        item.last_model.toLowerCase().includes(q)
      );
    });
  }, [activeData, errorTab, errorSearch, selectedStageFilter, selectedModelFilter]);

  const filteredSessions = useMemo(() => {
    if (!activeData) return [];
    const q = sessionSearch.trim().toLowerCase();
    return activeData.recent_sessions.filter((s) => {
      if (pinnedDayUtc) {
        if (!Number.isFinite(s.last_event_at_ms) || s.last_event_at_ms <= 0) return false;
        const day = new Date(s.last_event_at_ms).toISOString().slice(0, 10);
        if (day !== pinnedDayUtc) return false;
      }
      if (
        selectedStageFilter &&
        (!s.crash_stage || !selectedStageFilter.stages.includes(s.crash_stage))
      ) {
        return false;
      }
      if (selectedModelFilter && s.primary_model !== selectedModelFilter) return false;
      if (sessionTab === 'crashed' && !s.crashed) return false;
      if (sessionTab === 'errors' && s.error_codes.length === 0) return false;
      if (sessionTab === 'clean' && (s.crashed || s.error_codes.length > 0)) return false;
      if (!q) return true;
      return (
        s.session_id.toLowerCase().includes(q) ||
        s.primary_model.toLowerCase().includes(q) ||
        s.harness.toLowerCase().includes(q) ||
        (s.crash_stage_label ?? '').toLowerCase().includes(q) ||
        s.error_codes.some((c) => c.toLowerCase().includes(q))
      );
    });
  }, [activeData, sessionTab, sessionSearch, pinnedDayUtc, selectedStageFilter, selectedModelFilter]);

  const handleStatusChange = async (
    code: string,
    status: ErrorResolutionStatus,
    note?: string,
  ) => {
    if (previewSample) {
      setSampleErrorOverrides((prev) => ({
        ...prev,
        [code]: { status, note: note?.trim() || null },
      }));
      setEditingNoteCode(null);
      setNoteDraft('');
      return;
    }
    await insights.updateErrorStatus(code, status, note);
    setEditingNoteCode(null);
    setNoteDraft('');
  };

  const scrollToSection = (sectionId?: string) => {
    if (!sectionId) return;
    const el = document.getElementById(`ins-sec-${sectionId}`);
    if (el) {
      el.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }
  };

  const exportInsightsJson = () => {
    if (!activeData) return;
    const stamp = new Date().toISOString().slice(0, 10);
    triggerFileDownload(
      `meowacc-usage-${activeData.scope}-${windowDays}d-${stamp}.json`,
      `${JSON.stringify(activeData, null, 2)}\n`,
      'application/json;charset=utf-8',
    );
  };

  const exportSessionsCsv = () => {
    if (!activeData) return;
    const headers = [
      'session_id',
      'harness',
      'primary_model',
      'primary_provider',
      'turn_count',
      'verified_shipped_turns',
      'active_duration_ms',
      'total_tokens',
      'cached_prompt_tokens',
      'cache_reuse_pct',
      'estimated_usd',
      'crashed',
      'crash_stage',
      'error_codes',
      'last_event_at_iso',
    ];
    const rows = activeData.recent_sessions.map((s) =>
      [
        s.session_id,
        s.harness,
        s.primary_model,
        s.primary_provider,
        s.turn_count,
        s.verified_shipped_turns,
        s.active_duration_ms,
        s.total_tokens,
        s.cached_prompt_tokens,
        s.cache_reuse_pct,
        s.estimated_usd,
        s.crashed,
        s.crash_stage ?? '',
        s.error_codes.join(';'),
        s.last_event_at_ms > 0 ? new Date(s.last_event_at_ms).toISOString() : '',
      ]
        .map(csvEscape)
        .join(','),
    );
    const stamp = new Date().toISOString().slice(0, 10);
    triggerFileDownload(
      `meowacc-sessions-${activeData.scope}-${windowDays}d-${stamp}.csv`,
      `${headers.join(',')}\n${rows.join('\n')}\n`,
      'text/csv;charset=utf-8',
    );
  };

  const exportErrorsCsv = () => {
    if (!activeData) return;
    const headers = [
      'code',
      'plain_title',
      'stage',
      'occurrences',
      'affected_sessions',
      'last_model',
      'resolution_status',
      'resolution_note',
      'last_seen_iso',
    ];
    const rows = activeData.error_codes.map((e) =>
      [
        e.code,
        e.plain_title,
        e.stage_label,
        e.occurrences,
        e.affected_sessions,
        e.last_model,
        e.resolution_status,
        e.resolution_note ?? '',
        e.last_seen_ms > 0 ? new Date(e.last_seen_ms).toISOString() : '',
      ]
        .map(csvEscape)
        .join(','),
    );
    const stamp = new Date().toISOString().slice(0, 10);
    triggerFileDownload(
      `meowacc-errors-${activeData.scope}-${windowDays}d-${stamp}.csv`,
      `${headers.join(',')}\n${rows.join('\n')}\n`,
      'text/csv;charset=utf-8',
    );
  };

  return (
    <>
      <AccountShell
        current="insights"
        mode={auth.mode}
        session={auth.session}
        openErrorsBadge={insights.data?.kpis.open_error_codes_count ?? 0}
      />

      <div className="acct-main ins-main">
        <header className="ins-header">
          <div>
            <h1>Your coding activity &amp; health.</h1>
            <p className="ins-header__sub">
              Every session you run, how long it took, where anything crashed, and which error codes
              need fixing — explained in plain English without uploading your source code.
            </p>
          </div>

          {(isAuthed || previewSample) && (
            <div className="ins-controls">
              <div className="ws-seg" role="group" aria-label="Time window">
                {WINDOW_OPTIONS.map((opt) => (
                  <button
                    key={opt.days}
                    type="button"
                    className={windowDays === opt.days ? 'is-active' : ''}
                    onClick={() => setWindowDays(opt.days)}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>

              {isAuthed && (
                <>
                  {canReadWorkspace && (
                    <div className="ws-seg" role="group" aria-label="Activity scope">
                      <button
                        type="button"
                        className={effectiveScope === 'personal' ? 'is-active' : ''}
                        onClick={() => {
                          setPreviewSample(false);
                          setScope('personal');
                        }}
                      >
                        My Activity
                      </button>
                      <button
                        type="button"
                        className={effectiveScope === 'workspace' ? 'is-active' : ''}
                        onClick={() => {
                          setPreviewSample(false);
                          setScope('workspace');
                        }}
                      >
                        Workspace
                      </button>
                    </div>
                  )}

                  <button
                    type="button"
                    className={`acct-action-btn ${showMcpConnect ? 'acct-action-btn--primary' : ''}`}
                    style={{ padding: '7px 12px', fontSize: 13 }}
                    aria-pressed={showMcpConnect}
                    onClick={() => setShowMcpConnect((prev) => !prev)}
                  >
                    {showMcpConnect ? 'Hide MCP Connect' : 'Connect Harness'}
                  </button>

                  {activeData && (
                    <details className="ins-export-menu">
                      <summary className="acct-action-btn" style={{ padding: '7px 12px', fontSize: 13 }}>
                        Export Data ▾
                      </summary>
                      <div className="ins-export-menu__panel" role="menu">
                        <button
                          type="button"
                          role="menuitem"
                          onClick={(e) => {
                            exportInsightsJson();
                            e.currentTarget.closest('details')?.removeAttribute('open');
                          }}
                        >
                          Full Insights (.json)
                        </button>
                        <button
                          type="button"
                          role="menuitem"
                          onClick={(e) => {
                            exportSessionsCsv();
                            e.currentTarget.closest('details')?.removeAttribute('open');
                          }}
                        >
                          Sessions Table (.csv)
                        </button>
                        <button
                          type="button"
                          role="menuitem"
                          onClick={(e) => {
                            exportErrorsCsv();
                            e.currentTarget.closest('details')?.removeAttribute('open');
                          }}
                        >
                          Error Codes &amp; Fixes (.csv)
                        </button>
                      </div>
                    </details>
                  )}

                  <button
                    type="button"
                    className="acct-action-btn"
                    style={{ padding: '7px 12px', fontSize: 13 }}
                    disabled={insights.loading}
                    onClick={() => void insights.reload()}
                  >
                    {insights.loading ? 'Refreshing…' : 'Refresh'}
                  </button>
                </>
              )}

              <button
                type="button"
                className="acct-action-btn"
                style={{ padding: '7px 12px', fontSize: 13 }}
                aria-pressed={showVisualGuide}
                onClick={() => setShowVisualGuide((prev) => !prev)}
              >
                {showVisualGuide ? 'Hide Guide' : 'Visual Guide'}
              </button>
            </div>
          )}
        </header>

        {insights.error && (
          <div className="acct-notice acct-notice--error" role="alert">
            {insights.error}
          </div>
        )}
        {insights.notice && (
          <div className="acct-notice" role="status">
            {insights.notice}
          </div>
        )}

        {previewSample && (
          <div className="ins-sample-banner" role="status">
            <div>
              <strong>Sample preview mode</strong> — Showing an illustrative walkthrough so you can
              explore how activity squares, crash stages, and error-code triage work. None of these
              numbers are from your live account.
            </div>
            <div className="ins-sample-banner__actions">
              <button
                type="button"
                className="acct-action-btn"
                style={{ padding: '6px 12px', fontSize: 13 }}
                onClick={() => setPreviewSample(false)}
              >
                Return to My Live Data
              </button>
            </div>
          </div>
        )}

        {!isAuthed && !previewSample ? (
          <InsightsVisualShowcase onPreviewSample={() => setPreviewSample(true)} />
        ) : insights.loading && !activeData ? (
          <div className="ins-skeleton-stack" aria-busy="true" aria-label="Loading usage insights">
            <div className="ins-skeleton ins-skeleton--hero" />
            <div className="ins-skeleton ins-skeleton--grid" />
            <div className="ins-skeleton ins-skeleton--rows" />
          </div>
        ) : activeData ? (
          <>
            {/* Plain-English Verdict & Health Summary */}
            <section className="ins-verdict-bar" aria-label="Plain-English summary">
              <div className="ins-verdict-bar__top">
                <span className={healthGradeMeta(activeData.health_grade).cls}>
                  {healthGradeMeta(activeData.health_grade).label}
                </span>
                <span className="ins-schema-meta">
                  {activeData.schema} · {activeData.scope === 'workspace' ? 'Workspace view' : 'Personal view'}
                </span>
              </div>
              <p className="ins-verdict-bar__story">{activeData.headline_story}</p>

              {/* Ruled At-a-Glance Metric Strip (no nested cards) */}
              <div className="ins-kpi-rail">
                <div className="ins-kpi-cell">
                  <span className="ins-kpi-cell__label">Time Spent</span>
                  <strong className="ins-kpi-cell__value">
                    {formatDurationPlain(activeData.kpis.active_time_ms)}
                  </strong>
                  <span className="ins-kpi-cell__sub">
                    {activeData.kpis.total_sessions > 0
                      ? `Avg ${formatDurationPlain(activeData.kpis.avg_session_ms)} per session`
                      : 'Active coding time only'}
                  </span>
                </div>

                <div className="ins-kpi-cell">
                  <span className="ins-kpi-cell__label">Tokens Spent</span>
                  <strong className="ins-kpi-cell__value">
                    {formatTokensPlain(activeData.kpis.total_tokens)}
                  </strong>
                  <span className="ins-kpi-cell__sub">
                    {activeData.kpis.prompt_tokens > 0
                      ? activeData.kpis.estimated_cache_saved_usd != null &&
                        activeData.kpis.estimated_cache_saved_usd > 0
                        ? `${activeData.kpis.cache_reuse_pct}% from cache (~${formatUsdPlain(activeData.kpis.estimated_cache_saved_usd)} saved)`
                        : `${activeData.kpis.cache_reuse_pct}% from cache (${formatTokensPlain(activeData.kpis.cached_prompt_tokens)} reused)`
                      : 'Prompt + completion tokens'}
                  </span>
                </div>

                <div className="ins-kpi-cell">
                  <span className="ins-kpi-cell__label">Sessions &amp; Stability</span>
                  <strong className="ins-kpi-cell__value">
                    {activeData.kpis.total_sessions}{' '}
                    <span className="ins-kpi-cell__unit">
                      ({activeData.kpis.crash_free_session_rate_pct}% clean)
                    </span>
                  </strong>
                  <span className="ins-kpi-cell__sub">
                    {activeData.kpis.crashed_sessions === 0
                      ? `${activeData.kpis.verified_ships} verified turns shipped`
                      : `${activeData.kpis.crashed_sessions} crashed · ${activeData.kpis.verified_ships} turns shipped`}
                  </span>
                </div>

                <div className="ins-kpi-cell">
                  <span className="ins-kpi-cell__label">Error Codes to Address</span>
                  <strong
                    className={`ins-kpi-cell__value ${
                      openErrorsCount > 0 ? 'ins-kpi-cell__value--warn' : 'ins-kpi-cell__value--ok'
                    }`}
                  >
                    {openErrorsCount}
                  </strong>
                  <span className="ins-kpi-cell__sub">
                    {openErrorsCount > 0 ? (
                      <button
                        type="button"
                        className="ins-inline-link"
                        onClick={() => scrollToSection('errors')}
                      >
                        Review fixes below →
                      </button>
                    ) : (
                      'All clear — nothing blocking'
                    )}
                  </span>
                </div>
              </div>
            </section>

            {/* On-demand MCP Quick-Connect Drawer when user already has data */}
            {showMcpConnect && activeData.has_personal_data && !previewSample && (
              <section
                id="ins-sec-mcp-connect"
                style={{ marginBottom: 20 }}
                aria-label="Connect another coding harness via MCP"
              >
                <McpQuickConnect
                  variant="insights"
                  returnToPath="/account/insights"
                  onVerified={() => void insights.reload()}
                />
              </section>
            )}

            {/* Onboarding Quickstart when a real account has zero sessions yet */}
            {!activeData.has_personal_data && !previewSample && (
              <section id="ins-sec-quickstart" className="ins-quickstart" aria-label="Connect your coding activity">
                <div className="ins-quickstart__head">
                  <div>
                    <h2>Start filling your squares in 30 seconds</h2>
                    <p>
                      Connect Claude Code, Cursor, Codex CLI, VS Code, Windsurf, or Antigravity
                      below — or log a live test session to verify your pipeline immediately.
                    </p>
                  </div>
                  <div className="ins-quickstart__btns">
                    <button
                      type="button"
                      className="acct-action-btn acct-action-btn--primary"
                      disabled={insights.mutating}
                      onClick={() => void insights.logVerificationSession()}
                    >
                      {insights.mutating ? 'Logging…' : 'Log Live Test Session'}
                    </button>
                    <button
                      type="button"
                      className="acct-action-btn"
                      onClick={() => setPreviewSample(true)}
                    >
                      Preview Sample Dashboard
                    </button>
                  </div>
                </div>

                <div style={{ marginTop: 14 }}>
                  <McpQuickConnect
                    variant="insights"
                    returnToPath="/account/insights"
                    onVerified={() => void insights.reload()}
                  />
                </div>
              </section>
            )}

            {/* GitHub-Inspired Modern Pedagogical Contribution Squares */}
            <ContributionHeatmap
              calendar={activeData.calendar}
              kpis={activeData.kpis}
              durationBuckets={activeData.duration_buckets}
              onSelectDayFilter={(day) => setPinnedDayUtc(day)}
            />

            {/* Familiar Health Rings, Weekly Coding Rhythm & 5-Stage Visual Pipeline */}
            <InsightsVisualOverview
              kpis={activeData.kpis}
              calendar={activeData.calendar}
              crashLocations={activeData.crash_locations}
              activeStageFilter={selectedStageFilter}
              onSelectStageFilter={setSelectedStageFilter}
            />

            {/* Illustrated Show-Don't-Tell Visual Guide */}
            <InsightsVisualGuideStrip
              open={showVisualGuide}
              onToggle={() => setShowVisualGuide((prev) => !prev)}
            />

            {/* Plain-English Takeaways ("What stands out") */}
            {activeData.has_personal_data && activeData.takeaways.length > 0 && (
              <section className="ins-takeaways" aria-label="Plain-English highlights">
                <div className="ins-section-head">
                  <div>
                    <h2>What stands out</h2>
                    <p>Plain-English coaching derived directly from your recent sessions.</p>
                  </div>
                </div>
                <div className="ins-takeaway-list">
                  {activeData.takeaways.map((t) => (
                    <div key={t.id} className={`ins-takeaway-row ins-takeaway-row--${t.tone}`}>
                      <div className="ins-takeaway-row__main">
                        <div className="ins-takeaway-row__top">
                          <h3>{t.headline}</h3>
                          <span className={`ins-badge ins-badge--${t.tone}`}>{t.metric_badge}</span>
                        </div>
                        <p className="ins-takeaway-row__body">{t.plain_summary}</p>
                        <p className="ins-takeaway-row__next">
                          <strong>Next step:</strong> {t.next_step}
                        </p>
                      </div>
                      {t.target_section && (
                        <button
                          type="button"
                          className="ins-jump-btn"
                          onClick={() => scrollToSection(t.target_section)}
                        >
                          Inspect →
                        </button>
                      )}
                    </div>
                  ))}
                </div>
              </section>
            )}

            {/* Two-Column Forensics: Where Sessions Crashed + Models & Harnesses */}
            <div className="ins-split-grid">
              <section id="ins-sec-crashes" className="ins-panel" aria-label="Where sessions crashed">
                <div className="ins-panel__head">
                  <div>
                    <h2>Where sessions crashed</h2>
                    <p>Exact pipeline stages where work halted — and how to prevent repeats.</p>
                  </div>
                  <span className="ins-pill-mono">
                    {activeData.kpis.crashed_sessions} crashed
                  </span>
                </div>

                {activeData.crash_locations.length === 0 ? (
                  <div className="ins-empty-inline">
                    <strong>No crashes recorded in this window.</strong>
                    <p>
                      MEOW/ACC automatically watches 12 stages — from AI Provider Connection and
                      Streaming Decode to Local Tool Execution, Sandbox Runner, Checkpoints, and CI
                      Gates.
                    </p>
                  </div>
                ) : (
                  <div className="ins-crash-list">
                    {activeData.crash_locations.map((loc) => {
                      const isActive =
                        selectedStageFilter?.id === `stage:${loc.stage}` ||
                        Boolean(selectedStageFilter?.stages.includes(loc.stage));
                      return (
                        <div
                          key={loc.stage}
                          className={`ins-crash-row ins-row-filterable ${isActive ? 'is-selected' : ''}`}
                        >
                          <div className="ins-crash-row__top">
                            <div>
                              <strong className="ins-crash-row__title">{loc.plain_label}</strong>
                              <span className="ins-crash-row__meta">
                                {loc.crash_count} crash{loc.crash_count === 1 ? '' : 'es'} ({loc.share_pct}%)
                                {loc.fatal_count > 0 ? ` · ${loc.fatal_count} fatal` : ''}
                                {loc.recovered_count > 0 ? ` · ${loc.recovered_count} auto-recovered` : ''}
                              </span>
                            </div>
                            <div className="ins-crash-row__tags">
                              {loc.top_error_code && (
                                <code className="ins-code-chip">{loc.top_error_code}</code>
                              )}
                              {loc.top_component && (
                                <code className="ins-comp-chip">{loc.top_component}</code>
                              )}
                              <button
                                type="button"
                                className="ins-filter-pill-btn"
                                aria-pressed={isActive}
                                onClick={() =>
                                  setSelectedStageFilter((prev) =>
                                    prev?.id === `stage:${loc.stage}`
                                      ? null
                                      : {
                                          id: `stage:${loc.stage}`,
                                          label: loc.plain_label,
                                          stages: [loc.stage],
                                        },
                                  )
                                }
                              >
                                {isActive ? 'Filtered ✓' : 'Filter'}
                              </button>
                            </div>
                          </div>

                          <div className="ins-bar-track" aria-hidden="true">
                            <span
                              className="ins-bar-fill ins-bar-fill--crash"
                              style={{ width: `${Math.max(8, loc.share_pct)}%` }}
                            />
                          </div>

                          <p className="ins-crash-row__explain">{loc.plain_explanation}</p>
                          <p className="ins-crash-row__fix">
                            <strong>How to prevent it:</strong> {loc.recommended_action}
                          </p>
                        </div>
                      );
                    })}
                  </div>
                )}
              </section>

              <section id="ins-sec-models" className="ins-panel" aria-label="Models and harnesses used">
                <div className="ins-panel__head">
                  <div>
                    <h2>Where your tokens &amp; time go</h2>
                    <p>Models and coding harnesses powering your recent work.</p>
                  </div>
                  <Link href="/analytics/models" className="ins-inline-link">
                    Compare fleet rankings →
                  </Link>
                </div>

                {activeData.models.length === 0 ? (
                  <div className="ins-empty-inline">
                    <strong>No model usage yet.</strong>
                    <p>
                      Once turns flow in, you will see each model&apos;s share of your tokens,
                      cache hit rate, active hours, and crash count here.
                    </p>
                  </div>
                ) : (
                  <div className="ins-model-list">
                    {activeData.models.map((m) => {
                      const isActive = selectedModelFilter === m.model;
                      return (
                        <div
                          key={`${m.provider}:${m.model}`}
                          className={`ins-model-row ins-row-filterable ${isActive ? 'is-selected' : ''}`}
                        >
                          <div className="ins-model-row__top">
                            <div>
                              <strong className="ins-model-row__name">{m.model}</strong>
                              <span className="ins-model-row__prov">{m.provider}</span>
                            </div>
                            <div className="ins-model-row__nums">
                              <span>{formatTokensPlain(m.total_tokens)} tok</span>
                              <span>{formatDurationPlain(m.active_time_ms)}</span>
                              <span>{m.cache_reuse_pct}% cached</span>
                              <button
                                type="button"
                                className="ins-filter-pill-btn"
                                aria-pressed={isActive}
                                onClick={() =>
                                  setSelectedModelFilter((prev) =>
                                    prev === m.model ? null : m.model,
                                  )
                                }
                              >
                                {isActive ? 'Filtered ✓' : 'Filter'}
                              </button>
                            </div>
                          </div>
                          <div className="ins-bar-track" aria-hidden="true">
                            <span
                              className="ins-bar-fill ins-bar-fill--model"
                              style={{ width: `${Math.max(5, m.token_share_pct)}%` }}
                            />
                          </div>
                          <div className="ins-model-row__foot">
                            <span>
                              {m.sessions} session{m.sessions === 1 ? '' : 's'} · {m.turns} turns
                              {m.estimated_usd > 0 ? ` · ${formatUsdPlain(m.estimated_usd)}` : ''}
                            </span>
                            {m.crashed_sessions > 0 ? (
                              <span className="ins-text-warn">
                                {m.crashed_sessions} crashed
                              </span>
                            ) : (
                              <span className="ins-text-ok">0 crashes</span>
                            )}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}

                {activeData.harnesses.length > 0 && (
                  <div className="ins-harness-strip">
                    <span className="ins-harness-strip__label">Connected harnesses</span>
                    <div className="ins-harness-pills">
                      {activeData.harnesses.map((h) => (
                        <span key={h.harness} className="ins-harness-pill">
                          <strong>{h.harness}</strong> · {h.sessions}s · {formatDurationPlain(h.active_time_ms)}
                        </span>
                      ))}
                    </div>
                  </div>
                )}
              </section>
            </div>

            {/* Active Cross-Filter Pill Strip when filtering by date, crash stage, or model */}
            {(pinnedDayUtc || selectedStageFilter || selectedModelFilter) && (
              <div className="ins-active-filters" role="status" aria-live="polite">
                <span className="ins-active-filters__label">Active cross-filters:</span>
                {pinnedDayUtc && (
                  <button
                    type="button"
                    className="ins-active-chip"
                    onClick={() => setPinnedDayUtc(null)}
                  >
                    Day (UTC): {pinnedDayUtc} ×
                  </button>
                )}
                {selectedStageFilter && (
                  <button
                    type="button"
                    className="ins-active-chip"
                    onClick={() => setSelectedStageFilter(null)}
                  >
                    Stage: {selectedStageFilter.label} ×
                  </button>
                )}
                {selectedModelFilter && (
                  <button
                    type="button"
                    className="ins-active-chip"
                    onClick={() => setSelectedModelFilter(null)}
                  >
                    Model: {selectedModelFilter} ×
                  </button>
                )}
                <button
                  type="button"
                  className="ins-inline-link"
                  onClick={() => {
                    setPinnedDayUtc(null);
                    setSelectedStageFilter(null);
                    setSelectedModelFilter(null);
                  }}
                >
                  Clear all
                </button>
              </div>
            )}

            {/* Actionable Error Codes Triage Queue */}
            <section id="ins-sec-errors" className="ins-section" aria-label="Error codes to address">
              <div className="ins-section-head">
                <div>
                  <h2>Error codes to address</h2>
                  <p>
                    Every HTTP, provider, sandbox, tool, and CI error code caught in your sessions —
                    translated into plain English with a clear fix and triage status.
                  </p>
                </div>

                <div className="ins-filter-controls">
                  <div className="ws-seg" role="tablist" aria-label="Filter error codes by status">
                    {(
                      [
                        ['needs_attention', `Open (${activeData.error_codes.filter((e) => e.resolution_status === 'needs_attention').length})`],
                        ['acknowledged', 'Watching'],
                        ['resolved', 'Addressed'],
                        ['all', 'All'],
                      ] as const
                    ).map(([key, label]) => (
                      <button
                        key={key}
                        type="button"
                        role="tab"
                        aria-selected={errorTab === key}
                        className={errorTab === key ? 'is-active' : ''}
                        onClick={() => setErrorTab(key)}
                      >
                        {label}
                      </button>
                    ))}
                  </div>

                  <input
                    type="search"
                    className="ops-search-input ins-search"
                    placeholder="Filter code, stage, or model…"
                    value={errorSearch}
                    onChange={(e) => setErrorSearch(e.target.value)}
                    aria-label="Filter error codes"
                  />
                </div>
              </div>

              {filteredErrors.length === 0 ? (
                <div className="ins-panel">
                  <div className="ins-empty-inline">
                    <strong>
                      {errorTab === 'needs_attention'
                        ? 'No open error codes need your attention.'
                        : 'No error codes match this filter.'}
                    </strong>
                    <p>
                      If a previously resolved error code ever happens again in a new session,
                      MEOW/ACC automatically reopens it here so regressions never slip past.
                    </p>
                  </div>
                </div>
              ) : (
                <div className="ins-error-ledger">
                  {filteredErrors.map((err) => {
                    const isEditing = editingNoteCode === err.code;
                    return (
                      <article key={err.code} className="ins-error-row">
                        <div className="ins-error-row__head">
                          <div className="ins-error-row__id">
                            <code className="ins-code-chip ins-code-chip--lg">{err.code}</code>
                            <span className={`ins-sev ins-sev--${err.severity}`}>
                              {err.severity.toUpperCase()}
                            </span>
                            <span className="ins-meta-chip">{err.source_label}</span>
                            <span className="ins-meta-chip">{err.stage_label}</span>
                            {err.retryable && <span className="ins-meta-chip">Retryable</span>}
                          </div>

                          <div className="ins-error-row__stats">
                            <strong>{err.occurrences}×</strong> across {err.affected_sessions}{' '}
                            session{err.affected_sessions === 1 ? '' : 's'} · Last seen{' '}
                            {formatTimestampShort(err.last_seen_ms)}
                          </div>
                        </div>

                        <h3 className="ins-error-row__title">{err.plain_title}</h3>
                        <p className="ins-error-row__what">
                          <strong>What happened:</strong> {err.what_happened}
                        </p>
                        <p className="ins-error-row__fix">
                          <strong>How to fix it:</strong> {err.how_to_fix}
                        </p>

                        <div className="ins-error-row__foot">
                          <span className="ins-error-row__context">
                            Last seen on <code>{err.last_harness}</code> ·{' '}
                            <code>{err.last_provider}/{err.last_model}</code> ·{' '}
                            <code>{err.last_session_id}</code>
                          </span>

                          <div className="ins-error-row__actions">
                            {err.resolution_status !== 'resolved' && (
                              <button
                                type="button"
                                className="ins-btn-resolve"
                                disabled={insights.mutating}
                                onClick={() => {
                                  setEditingNoteCode(err.code);
                                  setNoteDraft(err.resolution_note ?? '');
                                }}
                              >
                                Mark Addressed
                              </button>
                            )}
                            {err.resolution_status === 'needs_attention' && (
                              <button
                                type="button"
                                className="ins-btn-subtle"
                                disabled={insights.mutating}
                                onClick={() => void handleStatusChange(err.code, 'acknowledged')}
                              >
                                Acknowledge
                              </button>
                            )}
                            {err.resolution_status !== 'needs_attention' && (
                              <button
                                type="button"
                                className="ins-btn-subtle"
                                disabled={insights.mutating}
                                onClick={() => void handleStatusChange(err.code, 'needs_attention')}
                              >
                                Reopen
                              </button>
                            )}
                          </div>
                        </div>

                        {err.resolution_note && !isEditing && (
                          <p className="ins-error-row__note">
                            Resolution note: {err.resolution_note}
                          </p>
                        )}

                        {isEditing && (
                          <form
                            className="ins-resolve-form"
                            onSubmit={(e) => {
                              e.preventDefault();
                              void handleStatusChange(err.code, 'resolved', noteDraft);
                            }}
                          >
                            <input
                              type="text"
                              autoFocus
                              className="finops-input"
                              placeholder="Optional note (e.g. Raised sandbox RAM or added fallback model)"
                              maxLength={240}
                              value={noteDraft}
                              onChange={(e) => setNoteDraft(e.target.value)}
                              onKeyDown={(e) => {
                                if (e.key === 'Escape') {
                                  setEditingNoteCode(null);
                                }
                              }}
                            />
                            <button
                              type="submit"
                              className="acct-action-btn acct-action-btn--primary"
                              style={{ padding: '8px 14px', fontSize: 13 }}
                              disabled={insights.mutating}
                            >
                              Confirm Addressed
                            </button>
                            <button
                              type="button"
                              className="ins-btn-subtle"
                              onClick={() => setEditingNoteCode(null)}
                            >
                              Cancel
                            </button>
                          </form>
                        )}
                      </article>
                    );
                  })}
                </div>
              )}
            </section>

            {/* Session History & Time Breakdown Ledger */}
            <section id="ins-sec-sessions" className="ins-section" aria-label="Session history">
              <div className="ins-section-head">
                <div>
                  <h2>
                    Session history
                    {pinnedDayUtc ? ` · ${pinnedDayUtc}` : ''}
                  </h2>
                  <p>
                    Time spent, AI wait vs local tool balance, token efficiency, and crash outcomes
                    for each coding session.
                  </p>
                </div>

                <div className="ins-filter-controls">
                  {pinnedDayUtc && (
                    <button
                      type="button"
                      className="ins-btn-subtle"
                      onClick={() => setPinnedDayUtc(null)}
                    >
                      Show all days
                    </button>
                  )}
                  <div className="ws-seg" role="tablist" aria-label="Filter sessions">
                    {(
                      [
                        ['all', 'All'],
                        ['clean', 'Clean'],
                        ['crashed', 'Crashed'],
                        ['errors', 'Has Errors'],
                      ] as const
                    ).map(([key, label]) => (
                      <button
                        key={key}
                        type="button"
                        role="tab"
                        aria-selected={sessionTab === key}
                        className={sessionTab === key ? 'is-active' : ''}
                        onClick={() => setSessionTab(key)}
                      >
                        {label}
                      </button>
                    ))}
                  </div>
                  <input
                    type="search"
                    className="ops-search-input ins-search"
                    placeholder="Search session, model, error…"
                    value={sessionSearch}
                    onChange={(e) => setSessionSearch(e.target.value)}
                    aria-label="Search sessions"
                  />
                </div>
              </div>

              {filteredSessions.length === 0 ? (
                <div className="ins-panel">
                  <div className="ins-empty-inline">
                    <strong>No coding sessions match the current filter.</strong>
                    <p>
                      Try clearing your date pin or filter tabs above, or connect a harness to start
                      recording live sessions.
                    </p>
                  </div>
                </div>
              ) : (
                <div className="ins-session-ledger">
                  {filteredSessions.map((s) => {
                    const isExpanded = expandedSessionId === s.session_id;
                    const totalSplit = Math.max(
                      1,
                      s.llm_wait_ms + s.tool_exec_ms + s.approval_wait_ms,
                    );
                    const llmPct = Math.round((s.llm_wait_ms / totalSplit) * 100);
                    const toolPct = Math.round((s.tool_exec_ms / totalSplit) * 100);
                    const apprPct = Math.max(0, 100 - llmPct - toolPct);

                    return (
                      <div key={s.session_id} className="ins-session-row">
                        <button
                          type="button"
                          className="ins-session-row__summary"
                          aria-expanded={isExpanded}
                          onClick={() =>
                            setExpandedSessionId((prev) =>
                              prev === s.session_id ? null : s.session_id,
                            )
                          }
                        >
                          <div className="ins-session-row__left">
                            <div className="ins-session-row__title-line">
                              <span
                                className={`ins-status-dot ${
                                  s.crashed
                                    ? 'ins-status-dot--crash'
                                    : s.error_codes.length > 0
                                      ? 'ins-status-dot--warn'
                                      : 'ins-status-dot--ok'
                                }`}
                                aria-hidden="true"
                              />
                              <strong>{s.primary_model}</strong>
                              <span className="ins-meta-chip">{s.harness}</span>
                              {s.crashed && s.crash_stage_label && (
                                <span className="ins-sev ins-sev--critical">
                                  Crashed · {s.crash_stage_label}
                                </span>
                              )}
                              {s.error_codes.slice(0, 3).map((code) => (
                                <code key={code} className="ins-code-chip">
                                  {code}
                                </code>
                              ))}
                            </div>
                            <p className="ins-session-row__verdict">{s.plain_verdict}</p>
                          </div>

                          <div className="ins-session-row__right">
                            <div className="ins-session-metric">
                              <span>Time</span>
                              <strong>{formatDurationPlain(s.active_duration_ms)}</strong>
                            </div>
                            <div className="ins-session-metric">
                              <span>Tokens</span>
                              <strong>{formatTokensPlain(s.total_tokens)}</strong>
                            </div>
                            <div className="ins-session-metric">
                              <span>When</span>
                              <strong>{formatTimestampShort(s.last_event_at_ms)}</strong>
                            </div>
                            <span className="ins-chevron" aria-hidden="true">
                              {isExpanded ? '−' : '+'}
                            </span>
                          </div>
                        </button>

                        {isExpanded && (
                          <div className="ins-session-detail">
                            <div className="ins-session-detail__grid">
                              <div>
                                <span className="ins-detail-k">Session ID</span>
                                <code className="ins-detail-v">{s.session_id}</code>
                              </div>
                              <div>
                                <span className="ins-detail-k">Active vs Wall Clock</span>
                                <strong className="ins-detail-v">
                                  {formatDurationPlain(s.active_duration_ms)} active /{' '}
                                  {formatDurationPlain(s.wall_duration_ms)} total
                                </strong>
                              </div>
                              <div>
                                <span className="ins-detail-k">Turns &amp; Shipped</span>
                                <strong className="ins-detail-v">
                                  {s.verified_shipped_turns}/{s.turn_count} verified ·{' '}
                                  {s.lines_changed.toLocaleString()} lines
                                </strong>
                              </div>
                              <div>
                                <span className="ins-detail-k">Cache Reuse &amp; Cost</span>
                                <strong className="ins-detail-v">
                                  {s.cache_reuse_pct}% cached
                                  {s.estimated_usd > 0 ? ` · ${formatUsdPlain(s.estimated_usd)}` : ''}
                                </strong>
                              </div>
                            </div>

                            {(s.llm_wait_ms > 0 || s.tool_exec_ms > 0 || s.approval_wait_ms > 0) && (
                              <div className="ins-time-split">
                                <span className="ins-detail-k">Where time went in this session</span>
                                <div className="ins-time-split__bar" aria-hidden="true">
                                  {llmPct > 0 && (
                                    <span
                                      className="ins-time-split__llm"
                                      style={{ width: `${llmPct}%` }}
                                    />
                                  )}
                                  {toolPct > 0 && (
                                    <span
                                      className="ins-time-split__tool"
                                      style={{ width: `${toolPct}%` }}
                                    />
                                  )}
                                  {apprPct > 0 && (
                                    <span
                                      className="ins-time-split__appr"
                                      style={{ width: `${apprPct}%` }}
                                    />
                                  )}
                                </div>
                                <div className="ins-time-split__legend">
                                  <span>
                                    <i className="ins-time-split__llm" /> AI thinking ({formatDurationPlain(s.llm_wait_ms)})
                                  </span>
                                  <span>
                                    <i className="ins-time-split__tool" /> Local tools ({formatDurationPlain(s.tool_exec_ms)})
                                  </span>
                                  <span>
                                    <i className="ins-time-split__appr" /> Approvals ({formatDurationPlain(s.approval_wait_ms)})
                                  </span>
                                </div>
                              </div>
                            )}

                            {s.crashed && (
                              <div className="ins-crash-callout">
                                <strong>Crash Forensics:</strong>{' '}
                                Stage <code>{s.crash_stage ?? 'unknown'}</code>
                                {s.crash_component ? (
                                  <>
                                    {' '}· Component <code>{s.crash_component}</code>
                                  </>
                                ) : null}
                                {s.crash_signal ? (
                                  <>
                                    {' '}· Signal <code>{s.crash_signal}</code>
                                  </>
                                ) : null}
                                {s.recovered_via ? (
                                  <>
                                    {' '}· Recovered via <code>{s.recovered_via}</code>
                                  </>
                                ) : (
                                  ' · Fatal stop'
                                )}
                              </div>
                            )}
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </section>
          </>
        ) : null}
      </div>
    </>
  );
}
