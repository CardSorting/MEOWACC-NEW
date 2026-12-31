// [LAYER: UI]
'use client';

import { useEffect, useMemo, useRef, useState } from 'react';
import {
  type AccountInsightsKpis,
  type ContributionCalendar,
  type ContributionDayCell,
  type DurationBucket,
  type HeatmapMetricLens,
  formatCalendarDateLong,
  formatDurationPlain,
  formatTokensPlain,
  formatUsdPlain,
} from '../../account/insightsTypes';

const LENS_META: Record<
  HeatmapMetricLens,
  { label: string; helper: string; scaleLow: string; scaleHigh: string }
> = {
  activity: {
    label: 'All Activity',
    helper: 'Darker green squares mean more coding sessions and turns shipped that day.',
    scaleLow: 'Quiet',
    scaleHigh: 'Peak',
  },
  tokens: {
    label: 'Tokens Spent',
    helper: 'Highlights days with higher total prompt + output token volume.',
    scaleLow: '0',
    scaleHigh: 'High',
  },
  time: {
    label: 'Time Spent',
    helper: 'Shows active hands-on coding duration per day (idle breaks excluded).',
    scaleLow: '0m',
    scaleHigh: 'Deep',
  },
  errors: {
    label: 'Crashes & Errors',
    helper: 'Spot rough days quickly — lit squares mark error codes or session crashes.',
    scaleLow: 'Clean',
    scaleHigh: 'Rough',
  },
};

const MONTH_NAMES = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

interface WeekColumn {
  weekIndex: number;
  monthLabel: string | null;
  cells: Array<ContributionDayCell | null>; // 7 rows (Sun..Sat)
}

function getLevelForLens(day: ContributionDayCell, lens: HeatmapMetricLens): number {
  switch (lens) {
    case 'tokens':
      return day.tokens_level;
    case 'time':
      return day.time_level;
    case 'errors':
      return day.error_level;
    default:
      return day.activity_level;
  }
}

export function ContributionHeatmap({
  calendar,
  kpis,
  durationBuckets,
  onSelectDayFilter,
}: {
  calendar: ContributionCalendar;
  kpis: AccountInsightsKpis;
  durationBuckets: DurationBucket[];
  onSelectDayFilter?: (dayUtc: string | null) => void;
}) {
  const [lens, setLens] = useState<HeatmapMetricLens>('activity');
  const [hoveredDay, setHoveredDay] = useState<ContributionDayCell | null>(null);
  const [pinnedDay, setPinnedDay] = useState<ContributionDayCell | null>(null);
  const cellRefs = useRef<Map<string, HTMLButtonElement>>(new Map());
  const scrollRef = useRef<HTMLDivElement | null>(null);

  // Scroll the calendar grid to the most recent week (right edge) on narrow viewports
  // so today and recent streaks are immediately visible instead of 12 months ago.
  useEffect(() => {
    const el = scrollRef.current;
    if (el && el.scrollWidth > el.clientWidth) {
      el.scrollLeft = el.scrollWidth;
    }
  }, [calendar.days.length]);

  const { weeks, dayIndexMap } = useMemo(() => {
    const out: WeekColumn[] = [];
    const idxMap = new Map<string, number>();
    if (calendar.days.length === 0) {
      return { weeks: out, dayIndexMap: idxMap };
    }

    let currentCells: Array<ContributionDayCell | null> = Array(7).fill(null);
    let lastLabeledMonth = -1;

    calendar.days.forEach((day, idx) => {
      idxMap.set(day.day_utc, idx);
      if (idx > 0 && day.weekday === 0) {
        out.push({
          weekIndex: out.length,
          monthLabel: null,
          cells: currentCells,
        });
        currentCells = Array(7).fill(null);
      }
      currentCells[day.weekday] = day;
    });
    out.push({
      weekIndex: out.length,
      monthLabel: null,
      cells: currentCells,
    });

    // Place clean non-overlapping month labels at the first week each new month appears.
    for (let i = 0; i < out.length; i++) {
      const firstReal = out[i].cells.find((c): c is ContributionDayCell => c !== null);
      if (!firstReal) continue;
      const monthIdx = Number(firstReal.day_utc.slice(5, 7)) - 1;
      if (monthIdx >= 0 && monthIdx < 12 && monthIdx !== lastLabeledMonth) {
        // Avoid squishing two month labels right next to each other on week 0/1
        if (i === 0 || out[i - 1].monthLabel === null) {
          out[i].monthLabel = MONTH_NAMES[monthIdx];
        }
        lastLabeledMonth = monthIdx;
      }
    }

    return { weeks: out, dayIndexMap: idxMap };
  }, [calendar.days]);

  const activeFocusDay = hoveredDay ?? pinnedDay;
  const lensInfo = LENS_META[lens];

  const handleCellKeyDown = (e: React.KeyboardEvent<HTMLButtonElement>, day: ContributionDayCell) => {
    const idx = dayIndexMap.get(day.day_utc);
    if (idx === undefined) return;
    let nextIdx: number | null = null;
    if (e.key === 'ArrowRight') nextIdx = idx + 7;
    else if (e.key === 'ArrowLeft') nextIdx = idx - 7;
    else if (e.key === 'ArrowDown') nextIdx = idx + 1;
    else if (e.key === 'ArrowUp') nextIdx = idx - 1;
    if (nextIdx !== null && nextIdx >= 0 && nextIdx < calendar.days.length) {
      e.preventDefault();
      const target = calendar.days[nextIdx];
      setHoveredDay(target);
      cellRefs.current.get(target.day_utc)?.focus();
    }
  };

  const togglePinDay = (day: ContributionDayCell) => {
    setPinnedDay((prev) => {
      const next = prev?.day_utc === day.day_utc ? null : day;
      onSelectDayFilter?.(next ? next.day_utc : null);
      return next;
    });
  };

  return (
    <section className="ins-plate" aria-label="Coding activity calendar">
      <div className="ins-plate__head">
        <div>
          <h2>Activity squares</h2>
          <p className="ins-plate__sub">{lensInfo.helper}</p>
        </div>

        <div className="ins-lens-group" role="tablist" aria-label="Square color metric">
          {(Object.keys(LENS_META) as HeatmapMetricLens[]).map((key) => (
            <button
              key={key}
              type="button"
              role="tab"
              aria-selected={lens === key}
              className={`ins-lens-btn ${lens === key ? 'is-active' : ''}`}
              onClick={() => setLens(key)}
            >
              {LENS_META[key].label}
            </button>
          ))}
        </div>
      </div>

      {/* Live readout bar (instant plain-English preview on hover or keyboard focus) */}
      <div className="ins-readout-bar" aria-live="polite">
        {activeFocusDay ? (
          activeFocusDay.sessions === 0 && activeFocusDay.turns === 0 ? (
            <span>
              <strong>{formatCalendarDateLong(activeFocusDay.day_utc)}</strong> — No coding sessions
              recorded on this day.
            </span>
          ) : (
            <span>
              <strong>{formatCalendarDateLong(activeFocusDay.day_utc)}</strong> —{' '}
              {activeFocusDay.sessions} session{activeFocusDay.sessions === 1 ? '' : 's'} ·{' '}
              {formatDurationPlain(activeFocusDay.active_time_ms)} active ·{' '}
              {formatTokensPlain(activeFocusDay.total_tokens)} tokens
              {activeFocusDay.has_crash
                ? ` · ${activeFocusDay.crashed_sessions} crash${activeFocusDay.crashed_sessions === 1 ? '' : 'es'} logged`
                : activeFocusDay.error_count > 0
                  ? ` · ${activeFocusDay.error_count} error code hit${activeFocusDay.error_count === 1 ? '' : 's'}`
                  : ' · Clean run'}
            </span>
          )
        ) : (
          <span>
            Hover or use arrow keys over any square to read a day in plain English. Click a square
            to inspect its breakdown.
          </span>
        )}
        {pinnedDay && (
          <button
            type="button"
            className="ins-clear-pin"
            onClick={() => {
              setPinnedDay(null);
              onSelectDayFilter?.(null);
            }}
          >
            Clear pinned day
          </button>
        )}
      </div>

      {/* Scrollable GitHub-inspired week-column calendar grid */}
      <div className="ins-heatmap-scroll" ref={scrollRef}>
        <div className="ins-heatmap-frame">
          <div className="ins-heatmap-weekdays" aria-hidden="true">
            <span className="ins-heatmap-month-spacer" />
            <span />
            <span>Mon</span>
            <span />
            <span>Wed</span>
            <span />
            <span>Fri</span>
            <span />
          </div>

          <div
            className={`ins-heatmap-weeks ins-heatmap-weeks--${lens}`}
            role="grid"
            aria-label={`${calendar.total_days}-day coding activity calendar`}
          >
            {weeks.map((week) => (
              <div className="ins-heatmap-col" role="row" key={week.weekIndex}>
                <span className="ins-heatmap-month" aria-hidden="true">
                  {week.monthLabel ?? ''}
                </span>
                {week.cells.map((cell, rowIdx) => {
                  if (!cell) {
                    return <span key={`pad-${week.weekIndex}-${rowIdx}`} className="ins-sq ins-sq--pad" aria-hidden="true" />;
                  }
                  const level = getLevelForLens(cell, lens);
                  const isPinned = pinnedDay?.day_utc === cell.day_utc;
                  const label = `${formatCalendarDateLong(cell.day_utc)}: ${cell.sessions} sessions, ${formatDurationPlain(cell.active_time_ms)}, ${formatTokensPlain(cell.total_tokens)} tokens${cell.has_crash ? `, ${cell.crashed_sessions} crashed` : ''}`;

                  return (
                    <button
                      key={cell.day_utc}
                      ref={(el) => {
                        if (el) cellRefs.current.set(cell.day_utc, el);
                        else cellRefs.current.delete(cell.day_utc);
                      }}
                      type="button"
                      role="gridcell"
                      aria-label={label}
                      aria-pressed={isPinned}
                      data-level={level}
                      className={`ins-sq ${cell.has_crash ? 'ins-sq--crash' : ''} ${isPinned ? 'is-pinned' : ''}`}
                      onMouseEnter={() => setHoveredDay(cell)}
                      onMouseLeave={() => setHoveredDay(null)}
                      onFocus={() => setHoveredDay(cell)}
                      onBlur={() => setHoveredDay(null)}
                      onKeyDown={(e) => handleCellKeyDown(e, cell)}
                      onClick={() => togglePinDay(cell)}
                    />
                  );
                })}
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* Legend + Rhythm Strip */}
      <div className="ins-heatmap-footer">
        <div className="ins-legend" aria-label="Color scale legend">
          <span>{lensInfo.scaleLow}</span>
          {[0, 1, 2, 3, 4].map((lvl) => (
            <span
              key={lvl}
              className={`ins-sq ins-sq--legend ins-sq--legend-${lens}`}
              data-level={lvl}
              aria-hidden="true"
            />
          ))}
          <span>{lensInfo.scaleHigh}</span>
          <span className="ins-legend__sep" aria-hidden="true">
            ·
          </span>
          <span className="ins-legend__crash-key">
            <span className="ins-legend__crash-dot" aria-hidden="true" />
            Session crash day
          </span>
        </div>

        <div className="ins-streak-strip">
          <span>
            <strong>{kpis.active_days_count}</strong> active day
            {kpis.active_days_count === 1 ? '' : 's'}
          </span>
          <span>
            <strong>{kpis.current_streak_days}d</strong> current streak
          </span>
          <span>
            <strong>{kpis.longest_streak_days}d</strong> best streak
          </span>
          <span>
            Peak day: <strong>{kpis.peak_weekday}</strong>
          </span>
        </div>
      </div>

      {/* Inline Pinned Day Inspector (progressive disclosure — zero modal) */}
      {pinnedDay && (
        <div className="ins-day-drawer" role="region" aria-label={`Details for ${pinnedDay.day_utc}`}>
          <div className="ins-day-drawer__top">
            <div>
              <h3>{formatCalendarDateLong(pinnedDay.day_utc)}</h3>
              <p className="ins-day-drawer__sub">
                {pinnedDay.sessions > 0
                  ? `${pinnedDay.sessions} session${pinnedDay.sessions === 1 ? '' : 's'} across ${pinnedDay.turns} turns (${pinnedDay.verified_ships} verified shipped).`
                  : 'No activity logged on this date.'}
              </p>
            </div>
            {pinnedDay.top_model && (
              <span className="acct-pill">
                {pinnedDay.top_harness || 'meowacc'} · {pinnedDay.top_model}
              </span>
            )}
          </div>

          {pinnedDay.sessions > 0 && (
            <div className="ins-day-drawer__metrics">
              <div>
                <span className="ins-day-drawer__k">Active Time</span>
                <strong className="ins-day-drawer__v">
                  {formatDurationPlain(pinnedDay.active_time_ms)}
                </strong>
              </div>
              <div>
                <span className="ins-day-drawer__k">Tokens Spent</span>
                <strong className="ins-day-drawer__v">
                  {formatTokensPlain(pinnedDay.total_tokens)}
                </strong>
              </div>
              <div>
                <span className="ins-day-drawer__k">Cached Prompt</span>
                <strong className="ins-day-drawer__v">
                  {formatTokensPlain(pinnedDay.cached_prompt_tokens)}
                </strong>
              </div>
              <div>
                <span className="ins-day-drawer__k">Metered Spend</span>
                <strong className="ins-day-drawer__v">
                  {formatUsdPlain(pinnedDay.estimated_usd)}
                </strong>
              </div>
              <div>
                <span className="ins-day-drawer__k">Lines Changed</span>
                <strong className="ins-day-drawer__v">
                  {pinnedDay.lines_changed.toLocaleString()}
                </strong>
              </div>
              <div>
                <span className="ins-day-drawer__k">Crashes / Errors</span>
                <strong
                  className={`ins-day-drawer__v ${
                    pinnedDay.has_crash ? 'ins-day-drawer__v--alert' : ''
                  }`}
                >
                  {pinnedDay.crashed_sessions} / {pinnedDay.error_count}
                </strong>
              </div>
            </div>
          )}
        </div>
      )}

      {/* Session Length Rhythm Bar (shows how your sessions actually distribute) */}
      {kpis.total_sessions > 0 && (
        <div className="ins-rhythm">
          <div className="ins-rhythm__head">
            <span className="ins-rhythm__title">How long your sessions usually run</span>
            <span className="ins-rhythm__meta">
              Avg {formatDurationPlain(kpis.avg_session_ms)} · Longest{' '}
              {formatDurationPlain(kpis.longest_session_ms)}
            </span>
          </div>
          <div className="ins-rhythm__bar" aria-hidden="true">
            {durationBuckets.map((b) =>
              b.sessions > 0 ? (
                <span
                  key={b.id}
                  className={`ins-rhythm__seg ins-rhythm__seg--${b.id}`}
                  style={{ width: `${Math.max(4, b.share_pct)}%` }}
                  title={`${b.label} (${b.range_label}): ${b.sessions} sessions (${b.share_pct}%)`}
                />
              ) : null,
            )}
          </div>
          <div className="ins-rhythm__labels">
            {durationBuckets.map((b) => (
              <div key={b.id} className="ins-rhythm__item">
                <span className={`ins-rhythm__dot ins-rhythm__seg--${b.id}`} aria-hidden="true" />
                <span>
                  <strong>{b.label}</strong> ({b.range_label}) — {b.sessions} ({b.share_pct}%)
                </span>
              </div>
            ))}
          </div>
        </div>
      )}
    </section>
  );
}
