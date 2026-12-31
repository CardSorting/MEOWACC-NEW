// [LAYER: UI]
'use client';

import { useEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import Link from 'next/link';
import type { MarketSnapshotResponse } from '../../rankings/marketTypes';
import { formatCompactTokens, formatLatencyMs, formatUsdPrice } from '../../rankings/tokenomics';
import { useCreditWatchData } from '../../creditwatch/useCreditWatchData';
import { gradeCharacterForRating } from '../../creditwatch/pedagogy';

type FloorSpeed = 'calm' | 'floor' | 'frenzy';
type FloorChannel = 'all' | 'models' | 'credit' | 'wire';

const SPEED_MULT: Record<FloorSpeed, number> = {
  calm: 1.55,
  floor: 1,
  frenzy: 0.56,
};

const SPEED_CYCLE: FloorSpeed[] = ['calm', 'floor', 'frenzy'];
const SPEED_SHORT_LABEL: Record<FloorSpeed, string> = {
  calm: '0.6×',
  floor: '1×',
  frenzy: '1.8×',
};

const PAUSE_STORAGE_KEY = 'meowacc.floor_tickers.paused.v1';
const CHANNEL_STORAGE_KEY = 'meowacc.floor_tickers.channel.v1';

interface ModelTickerItem {
  kind: 'model';
  id: string;
  href: string;
  dotColor: string;
  symbol: string;
  primary: string;
  secondary: string;
  deltaText: string;
  tone: 'up' | 'down' | 'accent' | 'neutral';
}

interface CreditTickerItem {
  kind: 'credit';
  id: string;
  href: string;
  chibiSrc: string;
  name: string;
  rating: string;
  ratingTone: 'good' | 'caution' | 'risk' | 'nr';
  trend: string;
  meta: string;
}

interface WireTickerItem {
  kind: 'wire';
  id: string;
  href: string;
  tag: string;
  tagTone: 'alert' | 'up' | 'accent' | 'warn';
  headline: string;
  metric: string;
}

type UnifiedTickerItem = ModelTickerItem | CreditTickerItem | WireTickerItem;

function DeltaArrow({ tone }: { tone: 'up' | 'down' | 'accent' | 'neutral' }) {
  if (tone === 'up') {
    return (
      <svg width="8" height="8" viewBox="0 0 8 8" aria-hidden="true">
        <path d="M4 1 7.5 6.8H.5L4 1Z" fill="currentColor" />
      </svg>
    );
  }
  if (tone === 'down') {
    return (
      <svg width="8" height="8" viewBox="0 0 8 8" aria-hidden="true">
        <path d="M4 7 .5 1.2h7L4 7Z" fill="currentColor" />
      </svg>
    );
  }
  return (
    <svg width="7" height="7" viewBox="0 0 8 8" aria-hidden="true">
      <circle cx="4" cy="4" r="2.6" fill="currentColor" />
    </svg>
  );
}

function PausePlayIcon({ paused }: { paused: boolean }) {
  if (paused) {
    return (
      <svg width="11" height="11" viewBox="0 0 12 12" fill="none" aria-hidden="true">
        <path d="M3 2.2 10 6 3 9.8V2.2Z" fill="currentColor" />
      </svg>
    );
  }
  return (
    <svg width="11" height="11" viewBox="0 0 12 12" fill="none" aria-hidden="true">
      <rect x="2.5" y="2.2" width="2.4" height="7.6" rx="0.7" fill="currentColor" />
      <rect x="7.1" y="2.2" width="2.4" height="7.6" rx="0.7" fill="currentColor" />
    </svg>
  );
}

function fillMinItems<T>(items: T[], minCount: number): T[] {
  if (items.length === 0) return [];
  const out: T[] = [];
  while (out.length < minCount) {
    out.push(...items);
  }
  return out;
}

function interleaveFeeds(
  models: ModelTickerItem[],
  credit: CreditTickerItem[],
  wire: WireTickerItem[],
): UnifiedTickerItem[] {
  const out: UnifiedTickerItem[] = [];
  const maxCycles = Math.max(
    Math.ceil(Math.min(models.length, 14) / 2),
    Math.min(credit.length, 8),
    Math.min(wire.length, 8),
  );
  let mi = 0;
  let ci = 0;
  let wi = 0;

  for (let cycle = 0; cycle < maxCycles; cycle++) {
    if (mi < models.length) out.push(models[mi++]);
    if (mi < models.length) out.push(models[mi++]);
    if (wi < wire.length) out.push(wire[wi++]);
    if (ci < credit.length) out.push(credit[ci++]);
  }
  return out;
}

function TickerCell({
  item,
  tabIndex,
}: {
  item: UnifiedTickerItem;
  tabIndex?: number;
}) {
  if (item.kind === 'model') {
    return (
      <Link href={item.href} tabIndex={tabIndex} className="nf-cell nf-cell--model">
        <i className="nf-dot" style={{ background: item.dotColor }} aria-hidden="true" />
        <span className="nf-sym">{item.symbol}</span>
        <span className="nf-val">{item.primary}</span>
        <span className={`nf-delta nf-delta--${item.tone}`}>
          <DeltaArrow tone={item.tone} />
          {item.deltaText}
        </span>
        <span className="nf-sub nf-sub--model">{item.secondary}</span>
      </Link>
    );
  }

  if (item.kind === 'credit') {
    return (
      <Link href={item.href} tabIndex={tabIndex} className="nf-cell nf-cell--credit">
        <img
          src={item.chibiSrc}
          alt=""
          width={20}
          height={20}
          loading="lazy"
          className="nf-chibi"
        />
        <span className="nf-sym">{item.name}</span>
        <span className={`nf-grade nf-grade--${item.ratingTone}`}>{item.rating}</span>
        <span className="nf-sub">{item.trend}</span>
        <span className="nf-meta">{item.meta}</span>
      </Link>
    );
  }

  return (
    <Link href={item.href} tabIndex={tabIndex} className="nf-cell nf-cell--wire">
      <span className={`nf-wire-tag nf-wire-tag--${item.tagTone}`}>{item.tag}</span>
      <span className="nf-wire-text">{item.headline}</span>
      <span className="nf-wire-metric">{item.metric}</span>
    </Link>
  );
}

export function NasdaqFloorTickers({
  data,
  hasLiveData,
  sseFlashing,
}: {
  data: MarketSnapshotResponse;
  hasLiveData: boolean;
  sseFlashing: boolean;
}) {
  const { overview: creditOverview } = useCreditWatchData();
  const [paused, setPaused] = useState(false);
  const [touchHolding, setTouchHolding] = useState(false);
  const [channel, setChannel] = useState<FloorChannel>('all');
  const [speed, setSpeed] = useState<FloorSpeed>('floor');
  const [utcClock, setUtcClock] = useState<string>('');
  const touchOriginRef = useRef<{ x: number; y: number } | null>(null);

  useEffect(() => {
    try {
      if (window.sessionStorage.getItem(PAUSE_STORAGE_KEY) === '1') setPaused(true);
      const savedChannel = window.sessionStorage.getItem(CHANNEL_STORAGE_KEY);
      if (
        savedChannel === 'all' ||
        savedChannel === 'models' ||
        savedChannel === 'credit' ||
        savedChannel === 'wire'
      ) {
        setChannel(savedChannel);
      }
    } catch {
      // Ignore storage access restrictions
    }
    const tick = () => {
      const now = new Date();
      setUtcClock(now.toISOString().slice(11, 19) + ' UTC');
    };
    tick();
    const id = window.setInterval(tick, 1000);
    return () => window.clearInterval(id);
  }, []);

  const togglePaused = () => {
    setPaused((prev) => {
      const next = !prev;
      try {
        window.sessionStorage.setItem(PAUSE_STORAGE_KEY, next ? '1' : '0');
      } catch {
        // Ignore
      }
      return next;
    });
  };

  const selectChannel = (next: FloorChannel) => {
    setChannel(next);
    try {
      window.sessionStorage.setItem(CHANNEL_STORAGE_KEY, next);
    } catch {
      // Ignore
    }
  };

  const cycleSpeed = () => {
    setSpeed((prev) => {
      const idx = SPEED_CYCLE.indexOf(prev);
      return SPEED_CYCLE[(idx + 1) % SPEED_CYCLE.length];
    });
  };

  const pulse = data.global;
  const meow10 = pulse.meow_composite_index ?? pulse.sentiment.score;
  const alertCount = creditOverview.surveillance_triggers.length;

  // Channel 1: Live Model Assets, Multi-Venue Quotes & Core Exchange Indices
  const modelItems = useMemo<ModelTickerItem[]>(() => {
    const items: ModelTickerItem[] = [
      {
        kind: 'model',
        id: 'idx:meow10',
        href: '/meow10',
        dotColor: '#ff2d8d',
        symbol: 'MEOW-10',
        primary: meow10.toFixed(1),
        secondary: `${pulse.observed_models} assets`,
        deltaText: `${pulse.global_sparkline_delta >= 0 ? '+' : ''}${pulse.global_sparkline_delta.toFixed(1)} pts`,
        tone:
          pulse.global_sparkline_delta > 0.3
            ? 'up'
            : pulse.global_sparkline_delta < -0.3
              ? 'down'
              : 'accent',
      },
      {
        kind: 'model',
        id: 'idx:vtok',
        href: '/charts',
        dotColor: '#30d158',
        symbol: 'vTOK CAP',
        primary: formatCompactTokens(pulse.total_verified_token_cap),
        secondary: `${pulse.total_turns.toLocaleString()} runs`,
        deltaText: `${pulse.blended_ship_rate_pct.toFixed(1)}% ship`,
        tone: pulse.blended_ship_rate_pct >= 80 ? 'up' : 'down',
      },
      {
        kind: 'model',
        id: 'idx:kv',
        href: '/analytics',
        dotColor: '#5e81ff',
        symbol: 'KV-SUPPLY',
        primary: `${pulse.blended_cache_hit_pct.toFixed(1)}%`,
        secondary: `p50 ${formatLatencyMs(pulse.median_turn_ms)}`,
        deltaText: `p95 ${formatLatencyMs(pulse.p95_turn_ms)}`,
        tone: pulse.blended_cache_hit_pct >= 55 ? 'up' : 'accent',
      },
    ];

    for (const asset of data.assets) {
      const shipPct = asset.verified_ship_rate * 100;
      const deltaTone: ModelTickerItem['tone'] =
        asset.momentum_delta > 0.4
          ? 'up'
          : asset.momentum_delta < -0.4
            ? 'down'
            : shipPct >= 85
              ? 'up'
              : 'neutral';
      const costStr = asset.is_local
        ? '$0.00'
        : asset.best_unit_ship_cost_usd != null
          ? `${formatUsdPrice(asset.best_unit_ship_cost_usd, asset.billing_mode)}/ship`
          : asset.billing_badge;
      items.push({
        kind: 'model',
        id: `asset:${asset.slug}`,
        href: `/models/${asset.slug}`,
        dotColor: asset.primary_provider_color,
        symbol: asset.ticker,
        primary: `${formatCompactTokens(asset.verified_token_cap)} vTOK`,
        secondary: `${Math.round(shipPct)}% ship · ${formatLatencyMs(asset.p50_ms)} · ${costStr}`,
        deltaText:
          asset.cap_inversion_delta !== 0
            ? `FLIP ${asset.cap_inversion_delta > 0 ? '+' : ''}${asset.cap_inversion_delta}`
            : `${asset.momentum_delta >= 0 ? '+' : ''}${asset.momentum_delta.toFixed(1)} vel`,
        tone: deltaTone,
      });
    }

    for (const venue of data.venues.slice(0, 8)) {
      items.push({
        kind: 'model',
        id: `venue:${venue.key}`,
        href: `/providers/${venue.provider}`,
        dotColor: venue.provider_color,
        symbol: `${venue.provider_monogram}:${venue.ticker}`,
        primary: `${venue.zenith_velocity_score.toFixed(1)} vel`,
        secondary: `${Math.round(venue.kv_cache_hit_rate * 100)}% KV · ${formatLatencyMs(venue.p50_ms)}`,
        deltaText: `${venue.turns} runs`,
        tone:
          venue.verified_ship_rate >= 0.85
            ? 'up'
            : venue.verified_ship_rate < 0.7
              ? 'down'
              : 'accent',
      });
    }

    for (const cat of (data.categories ?? []).slice(0, 5)) {
      if (cat.turns === 0) continue;
      items.push({
        kind: 'model',
        id: `cat:${cat.slug}`,
        href: `/categories#${cat.slug}`,
        dotColor: '#a9b9ff',
        symbol: cat.name.toUpperCase(),
        primary: `${cat.verified_cap_share_pct.toFixed(1)}% share`,
        secondary: `${Math.round(cat.verified_ship_rate * 100)}% ship`,
        deltaText: `${cat.turns} runs`,
        tone: cat.verified_ship_rate >= 0.8 ? 'up' : 'neutral',
      });
    }

    return items;
  }, [data.assets, data.venues, data.categories, pulse, meow10]);

  // Channel 2: CreditWatch Chibi Ratings & Provider Exchange Tape
  const creditItems = useMemo<CreditTickerItem[]>(() => {
    const sorted = [...creditOverview.registry].sort(
      (a, b) =>
        (b.current_rating !== 'NR' ? 1 : 0) - (a.current_rating !== 'NR' ? 1 : 0) ||
        b.observed_turns - a.observed_turns,
    );
    return sorted.slice(0, 24).map((row) => {
      const chibi = gradeCharacterForRating(row.current_rating);
      const ratingTone: CreditTickerItem['ratingTone'] =
        row.current_rating === 'NR'
          ? 'nr'
          : ['AAA', 'AA', 'A', 'BBB'].includes(row.current_rating)
            ? 'good'
            : ['BB', 'B'].includes(row.current_rating)
              ? 'caution'
              : 'risk';
      const trend =
        row.creditwatch !== 'none'
          ? `Watch: ${row.creditwatch}`
          : row.outlook === 'negative'
            ? 'Trending Down'
            : row.outlook === 'positive'
              ? 'Trending Up'
              : row.current_rating === 'NR'
                ? 'Awaiting Runs'
                : 'Steady';
      return {
        kind: 'credit',
        id: `cw:${row.provider_id}`,
        href: `/creditwatch?tab=opinions&provider=${encodeURIComponent(row.provider_id)}`,
        chibiSrc: chibi.src,
        name: row.display_name,
        rating: row.current_rating,
        ratingTone,
        trend,
        meta:
          row.observed_turns > 0
            ? `${row.observed_turns.toLocaleString()} runs`
            : `${row.catalog_models_count} models`,
      };
    });
  }, [creditOverview.registry]);

  // Channel 3: Live Wire — Surveillance Alerts, Rating Actions, Arbitrage Flips & Telemetry Flow
  const wireItems = useMemo<WireTickerItem[]>(() => {
    const items: WireTickerItem[] = [];

    for (const trig of creditOverview.surveillance_triggers.slice(0, 8)) {
      items.push({
        kind: 'wire',
        id: `trig:${trig.trigger_id}`,
        href: `/creditwatch?tab=opinions&provider=${encodeURIComponent(trig.provider_id)}`,
        tag: trig.severity === 'critical' || trig.severity === 'high' ? 'ALERT' : 'WATCH',
        tagTone: trig.severity === 'critical' || trig.severity === 'high' ? 'alert' : 'warn',
        headline: `${trig.provider_display_name} · ${trig.category}`,
        metric: trig.metric_badge,
      });
    }

    for (const act of creditOverview.recent_actions.slice(0, 6)) {
      items.push({
        kind: 'wire',
        id: `act:${act.action_id}`,
        href: `/creditwatch?tab=opinions&provider=${encodeURIComponent(act.provider_id)}`,
        tag: 'RATING',
        tagTone: ['AAA', 'AA', 'A', 'BBB'].includes(act.new_rating) ? 'up' : 'alert',
        headline: `${act.provider_display_name} ${act.action_type.replace(/_/g, ' ')} → ${act.new_rating}`,
        metric: `${act.observed_turns} runs`,
      });
    }

    for (const asset of data.assets) {
      if (asset.cap_inversion_delta !== 0) {
        items.push({
          kind: 'wire',
          id: `flip:${asset.slug}`,
          href: `/models/${asset.slug}`,
          tag: 'FLIP',
          tagTone: asset.cap_inversion_delta > 0 ? 'up' : 'warn',
          headline: `${asset.display_name} (${asset.ticker}) #${asset.rank_verified_cap} Verified vs #${asset.rank_raw_cap} Raw`,
          metric: `${asset.cap_inversion_delta > 0 ? '+' : ''}${asset.cap_inversion_delta} pos`,
        });
      }
    }

    for (const dom of pulse.top_dominance.slice(0, 4)) {
      items.push({
        kind: 'wire',
        id: `dom:${dom.provider}`,
        href: `/providers/${dom.provider}`,
        tag: 'FLOW',
        tagTone: 'accent',
        headline: `${dom.display_name} commands ${dom.verified_share_pct.toFixed(1)}% of verified cap`,
        metric: `${dom.turns} runs`,
      });
    }

    items.push({
      kind: 'wire',
      id: 'wire:pot',
      href: '/methodology',
      tag: 'PROOF',
      tagTone: 'up',
      headline: `HEAV3NS-MICRO Zero-PII · ${pulse.total_verified_lines.toLocaleString()} verified diff lines`,
      metric: `REV #${data.schedule.revision}`,
    });

    items.push({
      kind: 'wire',
      id: 'wire:cw-agency',
      href: '/creditwatch',
      tag: 'AGENCY',
      tagTone: 'accent',
      headline: `CreditWatch · ${creditOverview.stats.rated_providers} rated · ${creditOverview.stats.not_rated_count} NR`,
      metric: `${creditOverview.stats.total_providers} VENUES`,
    });

    return items;
  }, [
    creditOverview.surveillance_triggers,
    creditOverview.recent_actions,
    creditOverview.stats,
    data.assets,
    data.schedule.revision,
    pulse.top_dominance,
    pulse.total_verified_lines,
  ]);

  // Unified single-row active stream
  const activeStream = useMemo<UnifiedTickerItem[]>(() => {
    if (channel === 'models') return fillMinItems(modelItems, 8);
    if (channel === 'credit') return fillMinItems(creditItems, 8);
    if (channel === 'wire') return fillMinItems(wireItems, 8);
    const blended = interleaveFeeds(modelItems, creditItems, wireItems);
    return fillMinItems(blended, 10);
  }, [channel, modelItems, creditItems, wireItems]);

  // Calibrate duration proportionally to item count so visual speed is consistent across channels
  const durationSeconds = Math.max(
    26,
    Math.round(activeStream.length * 4.4 * SPEED_MULT[speed]),
  );

  const speedStyle = {
    '--nf-dur': `${durationSeconds}s`,
  } as CSSProperties;

  const activeBadge =
    channel === 'models'
      ? { text: 'MODELS', tone: 'models' }
      : channel === 'credit'
        ? { text: 'CREDIT', tone: 'credit' }
        : channel === 'wire'
          ? { text: 'WIRE', tone: 'wire' }
          : { text: 'LIVE', tone: 'all' };

  return (
    <section
      className={`nf-wall ${paused ? 'is-paused' : ''} ${touchHolding ? 'is-holding' : ''} ${sseFlashing ? 'is-flashing' : ''}`}
      style={speedStyle}
      aria-label="MEOW/ACC Live Trading Floor Ticker"
    >
      {/* Unified Single-Line Floor Command Bar */}
      <div className="nf-bar">
        <div className="nf-bar__left">
          <span
            className={`nf-status ${hasLiveData ? 'is-live' : ''}`}
            title={hasLiveData ? 'Live 24/7 SSE trading tape' : 'Verified GLXB shard tape'}
          >
            <span className="nf-status__dot" aria-hidden="true" />
            <span className="nf-status__long">
              {hasLiveData ? 'LIVE TAPE' : 'GLXB TAPE'}
            </span>
            <span className="nf-status__short" aria-hidden="true">
              {hasLiveData ? 'LIVE' : 'GLXB'}
            </span>
          </span>

          <div
            className="nf-channel-seg"
            role="tablist"
            aria-label="Floor ticker feed channel"
          >
            {(
              [
                { id: 'all', label: 'All' },
                { id: 'models', label: 'Models' },
                { id: 'credit', label: 'Credit' },
                { id: 'wire', label: 'Wire', badge: alertCount > 0 ? alertCount : undefined },
              ] as Array<{ id: FloorChannel; label: string; badge?: number }>
            ).map((tab) => (
              <button
                key={tab.id}
                type="button"
                role="tab"
                aria-selected={channel === tab.id}
                className={`nf-channel-btn nf-channel-btn--${tab.id} ${channel === tab.id ? 'is-active' : ''}`}
                onClick={() => selectChannel(tab.id)}
              >
                <span>{tab.label}</span>
                {tab.badge != null && (
                  <span className="nf-channel-badge" aria-label={`${tab.badge} active alerts`}>
                    {tab.badge}
                  </span>
                )}
              </button>
            ))}
          </div>

          <span className="nf-bar__stat nf-bar__stat--desktop">
            <span>MEOW-10</span>
            <strong>{meow10.toFixed(1)}</strong>
          </span>
          <span className="nf-bar__stat nf-bar__stat--desktop">
            <span>vTOK</span>
            <strong>{formatCompactTokens(pulse.total_verified_token_cap)}</strong>
          </span>
          <span className="nf-clock nf-bar__stat--desktop">{utcClock || 'SYNCING UTC'}</span>
          {paused && (
            <span className="nf-scrub-hint" aria-live="polite">
              Swipe tape ↔
            </span>
          )}
        </div>

        <div className="nf-bar__controls">
          <div className="nf-speed-seg" role="group" aria-label="Ticker tape speed">
            {(
              [
                ['calm', 'Calm'],
                ['floor', 'Floor'],
                ['frenzy', 'Frenzy'],
              ] as Array<[FloorSpeed, string]>
            ).map(([id, label]) => (
              <button
                key={id}
                type="button"
                className={speed === id ? 'is-active' : ''}
                aria-pressed={speed === id}
                onClick={() => setSpeed(id)}
              >
                {label}
              </button>
            ))}
          </div>

          <button
            type="button"
            className="nf-ctrl-btn nf-speed-cycle"
            onClick={cycleSpeed}
            aria-label={`Tape speed ${speed} (${SPEED_SHORT_LABEL[speed]}). Tap to change speed.`}
            title={`Speed: ${speed} (${SPEED_SHORT_LABEL[speed]})`}
          >
            {SPEED_SHORT_LABEL[speed]}
          </button>

          <button
            type="button"
            className={`nf-ctrl-btn nf-pause-btn ${paused ? 'is-paused' : ''}`}
            onClick={togglePaused}
            aria-pressed={paused}
            aria-label={paused ? 'Resume live ticker tape' : 'Pause ticker tape to scrub manually'}
            title={paused ? 'Resume live ticker tape' : 'Pause & scrub tape manually'}
          >
            <PausePlayIcon paused={paused} />
            <span className="nf-ctrl-btn__label">{paused ? 'Play' : 'Pause'}</span>
          </button>
        </div>
      </div>

      {/* CONSOLIDATED SINGLE-ROW LIVE STREAMING TAPE */}
      <div
        className={`nf-deck nf-deck--single nf-deck--${channel}`}
        aria-label={`Live ${channel} floor ticker`}
      >
        <div className={`nf-deck__badge nf-deck__badge--${activeBadge.tone}`}>
          {activeBadge.text}
        </div>
        <div
          className={`nf-viewport ${paused ? 'is-scrubbable' : ''}`}
          onTouchStart={(e) => {
            const t = e.touches[0];
            if (t) {
              touchOriginRef.current = { x: t.clientX, y: t.clientY };
            }
            if (!paused) setTouchHolding(true);
          }}
          onTouchMove={(e) => {
            if (paused || !touchOriginRef.current) return;
            const t = e.touches[0];
            if (!t) return;
            const dx = Math.abs(t.clientX - touchOriginRef.current.x);
            const dy = Math.abs(t.clientY - touchOriginRef.current.y);
            // Horizontal swipe unlocks manual tape scrubbing seamlessly; vertical page scroll passes through.
            if (dx > 12 && dx > dy * 1.25) {
              setPaused(true);
              setTouchHolding(false);
              try {
                window.sessionStorage.setItem(PAUSE_STORAGE_KEY, '1');
              } catch {
                // Ignore
              }
            }
          }}
          onTouchEnd={() => {
            touchOriginRef.current = null;
            setTouchHolding(false);
          }}
          onTouchCancel={() => {
            touchOriginRef.current = null;
            setTouchHolding(false);
          }}
        >
          <div className="nf-track nf-track--single" key={`${channel}-${paused ? 'p' : 'r'}`}>
            <div className="nf-group">
              {activeStream.map((item, idx) => (
                <TickerCell key={`0-${item.id}-${idx}`} item={item} />
              ))}
            </div>
            {!paused && (
              <div className="nf-group" aria-hidden="true">
                {activeStream.map((item, idx) => (
                  <TickerCell key={`1-${item.id}-${idx}`} item={item} tabIndex={-1} />
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}
