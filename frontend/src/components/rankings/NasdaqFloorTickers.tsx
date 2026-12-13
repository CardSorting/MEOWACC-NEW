// [LAYER: UI]
'use client';

import { useEffect, useMemo, useState, type CSSProperties } from 'react';
import Link from 'next/link';
import type { MarketSnapshotResponse } from '@/rankings/marketTypes';
import { formatCompactTokens, formatLatencyMs, formatUsdPrice } from '@/rankings/tokenomics';
import { useCreditWatchData } from '@/creditwatch/useCreditWatchData';
import { gradeCharacterForRating } from '@/creditwatch/pedagogy';

type FloorSpeed = 'calm' | 'floor' | 'frenzy';

const SPEED_MULT: Record<FloorSpeed, number> = {
  calm: 1.55,
  floor: 1,
  frenzy: 0.56,
};

const PAUSE_STORAGE_KEY = 'meowacc.floor_tickers.paused.v1';
const COMPACT_STORAGE_KEY = 'meowacc.floor_tickers.compact.v1';

interface ModelTickerItem {
  id: string;
  href: string;
  dotColor: string;
  symbol: string;
  label: string;
  primary: string;
  secondary: string;
  deltaText: string;
  tone: 'up' | 'down' | 'accent' | 'neutral';
}

interface CreditTickerItem {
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
  id: string;
  href: string;
  tag: string;
  tagTone: 'alert' | 'up' | 'accent' | 'warn';
  headline: string;
  metric: string;
}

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
  const [compact, setCompact] = useState(false);
  const [speed, setSpeed] = useState<FloorSpeed>('floor');
  const [utcClock, setUtcClock] = useState<string>('');

  useEffect(() => {
    try {
      if (window.sessionStorage.getItem(PAUSE_STORAGE_KEY) === '1') setPaused(true);
      if (window.sessionStorage.getItem(COMPACT_STORAGE_KEY) === '1') setCompact(true);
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

  const toggleCompact = () => {
    setCompact((prev) => {
      const next = !prev;
      try {
        window.sessionStorage.setItem(COMPACT_STORAGE_KEY, next ? '1' : '0');
      } catch {
        // Ignore
      }
      return next;
    });
  };

  const pulse = data.global;
  const meow10 = pulse.meow_composite_index ?? pulse.sentiment.score;

  // DECK 1: Live Model Assets, Multi-Venue Quotes & Core Exchange Indices
  const modelTape = useMemo<ModelTickerItem[]>(() => {
    const items: ModelTickerItem[] = [
      {
        id: 'idx:meow10',
        href: '/meow10',
        dotColor: '#ff2d8d',
        symbol: 'MEOW-10',
        label: 'Index',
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
        id: 'idx:vtok',
        href: '/charts',
        dotColor: '#30d158',
        symbol: 'vTOK CAP',
        label: 'Verified',
        primary: formatCompactTokens(pulse.total_verified_token_cap),
        secondary: `${pulse.total_turns.toLocaleString()} runs`,
        deltaText: `${pulse.blended_ship_rate_pct.toFixed(1)}% ship`,
        tone: pulse.blended_ship_rate_pct >= 80 ? 'up' : 'down',
      },
      {
        id: 'idx:kv',
        href: '/analytics',
        dotColor: '#5e81ff',
        symbol: 'KV-SUPPLY',
        label: 'Cache Reuse',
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
        id: `asset:${asset.slug}`,
        href: `/models/${asset.slug}`,
        dotColor: asset.primary_provider_color,
        symbol: asset.ticker,
        label: asset.display_name,
        primary: `${formatCompactTokens(asset.verified_token_cap)} vTOK`,
        secondary: `${Math.round(shipPct)}% ship · ${formatLatencyMs(asset.p50_ms)} · ${costStr}`,
        deltaText:
          asset.cap_inversion_delta !== 0
            ? `FLIP ${asset.cap_inversion_delta > 0 ? '+' : ''}${asset.cap_inversion_delta}`
            : `${asset.momentum_delta >= 0 ? '+' : ''}${asset.momentum_delta.toFixed(1)} vel`,
        tone: deltaTone,
      });
    }

    for (const venue of data.venues.slice(0, 10)) {
      items.push({
        id: `venue:${venue.key}`,
        href: `/providers/${venue.provider}`,
        dotColor: venue.provider_color,
        symbol: `${venue.provider_monogram}:${venue.ticker}`,
        label: venue.provider_display_name,
        primary: `${venue.zenith_velocity_score.toFixed(1)} vel`,
        secondary: `${Math.round(venue.kv_cache_hit_rate * 100)}% KV · ${formatLatencyMs(venue.p50_ms)}`,
        deltaText: `${venue.turns} runs`,
        tone: venue.verified_ship_rate >= 0.85 ? 'up' : venue.verified_ship_rate < 0.7 ? 'down' : 'accent',
      });
    }

    for (const cat of (data.categories ?? []).slice(0, 6)) {
      if (cat.turns === 0) continue;
      items.push({
        id: `cat:${cat.slug}`,
        href: `/categories#${cat.slug}`,
        dotColor: '#a9b9ff',
        symbol: cat.name.toUpperCase(),
        label: 'Sector',
        primary: `${cat.verified_cap_share_pct.toFixed(1)}% share`,
        secondary: `${Math.round(cat.verified_ship_rate * 100)}% ship`,
        deltaText: `${cat.turns} runs`,
        tone: cat.verified_ship_rate >= 0.8 ? 'up' : 'neutral',
      });
    }

    return fillMinItems(items, 10);
  }, [data.assets, data.venues, data.categories, pulse, meow10]);

  // DECK 2: CreditWatch Chibi Ratings & Provider Exchange Tape (Counter-Scrolling)
  const creditTape = useMemo<CreditTickerItem[]>(() => {
    const featured = creditOverview.registry.slice(0, 26);
    const items: CreditTickerItem[] = featured.map((row) => {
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
    return fillMinItems(items, 12);
  }, [creditOverview.registry]);

  // DECK 3: Live Wire — Surveillance Alerts, Rating Actions, Arbitrage Flips & Telemetry Flow
  const wireTape = useMemo<WireTickerItem[]>(() => {
    const items: WireTickerItem[] = [];

    for (const trig of creditOverview.surveillance_triggers.slice(0, 8)) {
      items.push({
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
          id: `flip:${asset.slug}`,
          href: `/models/${asset.slug}`,
          tag: 'FLIP',
          tagTone: asset.cap_inversion_delta > 0 ? 'up' : 'warn',
          headline: `${asset.display_name} (${asset.ticker}) rank #${asset.rank_verified_cap} Verified vs #${asset.rank_raw_cap} Raw`,
          metric: `${asset.cap_inversion_delta > 0 ? '+' : ''}${asset.cap_inversion_delta} pos`,
        });
      }
    }

    for (const dom of pulse.top_dominance.slice(0, 4)) {
      items.push({
        id: `dom:${dom.provider}`,
        href: `/providers/${dom.provider}`,
        tag: 'FLOW',
        tagTone: 'accent',
        headline: `${dom.display_name} commands ${dom.verified_share_pct.toFixed(1)}% of verified cap`,
        metric: `${dom.turns} runs`,
      });
    }

    items.push({
      id: 'wire:pot',
      href: '/methodology',
      tag: 'PROOF',
      tagTone: 'up',
      headline: `HEAV3NS-MICRO Zero-PII Telemetry · ${pulse.total_verified_lines.toLocaleString()} verified diff lines shipped`,
      metric: `REV #${data.schedule.revision}`,
    });

    items.push({
      id: 'wire:cw-agency',
      href: '/creditwatch',
      tag: 'AGENCY',
      tagTone: 'accent',
      headline: `MEOW/ACC CreditWatch · ${creditOverview.stats.rated_providers} formally rated · ${creditOverview.stats.not_rated_count} strictly NR until 5+ runs`,
      metric: `${creditOverview.stats.total_providers} VENUES`,
    });

    return fillMinItems(items, 10);
  }, [
    creditOverview.surveillance_triggers,
    creditOverview.recent_actions,
    creditOverview.stats,
    data.assets,
    data.schedule.revision,
    pulse.top_dominance,
    pulse.total_verified_lines,
  ]);

  const speedStyle = {
    '--nf-dur-1': `${Math.round(48 * SPEED_MULT[speed])}s`,
    '--nf-dur-2': `${Math.round(64 * SPEED_MULT[speed])}s`,
    '--nf-dur-3': `${Math.round(42 * SPEED_MULT[speed])}s`,
  } as CSSProperties;

  return (
    <section
      className={`nf-wall ${paused ? 'is-paused' : ''} ${sseFlashing ? 'is-flashing' : ''}`}
      style={speedStyle}
      aria-label="MEOW/ACC Live Trading Floor Tickers"
    >
      {/* NASDAQ Floor Command Header */}
      <div className="nf-bar">
        <div className="nf-bar__left">
          <span className={`nf-status ${hasLiveData ? 'is-live' : ''}`}>
            <span className="nf-status__dot" aria-hidden="true" />
            {hasLiveData ? 'FLOOR OPEN · 24/7 LIVE TAPE' : 'GLXB TAPE · VERIFIED SHARDS'}
          </span>
          <span className="nf-clock">{utcClock || 'SYNCING UTC'}</span>
          <span className="nf-bar__stat">
            <span>MEOW-10</span>
            <strong>{meow10.toFixed(1)}</strong>
          </span>
          <span className="nf-bar__stat">
            <span>vTOK</span>
            <strong>{formatCompactTokens(pulse.total_verified_token_cap)}</strong>
          </span>
          <span className="nf-bar__stat nf-bar__stat--hide-sm">
            <span>ALERTS</span>
            <strong className={creditOverview.surveillance_triggers.length > 0 ? 'is-alert' : ''}>
              {creditOverview.surveillance_triggers.length}
            </strong>
          </span>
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
            className="nf-ctrl-btn"
            onClick={togglePaused}
            aria-pressed={paused}
            title={paused ? 'Resume ticker tapes' : 'Pause ticker tapes'}
          >
            <PausePlayIcon paused={paused} />
            <span>{paused ? 'Resume' : 'Pause'}</span>
          </button>

          <button
            type="button"
            className="nf-ctrl-btn"
            onClick={toggleCompact}
            aria-pressed={compact}
            title={compact ? 'Show all 3 NASDAQ ticker decks' : 'Collapse to 1 compact ticker deck'}
          >
            {compact ? '3 Decks' : '1 Deck'}
          </button>
        </div>
      </div>

      {/* DECK 1: PRIMARY LIVE MODEL & INDEX TAPE (Scrolls Left) */}
      <div className="nf-deck nf-deck--models" aria-label="Live AI model tokenomics ticker">
        <div className="nf-deck__badge">MODELS</div>
        <div className="nf-viewport">
          <div className="nf-track nf-track--left">
            {[0, 1].map((dup) => (
              <div
                key={dup}
                className="nf-group"
                aria-hidden={dup === 1 ? true : undefined}
              >
                {modelTape.map((item, idx) => (
                  <Link
                    key={`${dup}-${item.id}-${idx}`}
                    href={item.href}
                    tabIndex={dup === 1 ? -1 : undefined}
                    className="nf-cell"
                  >
                    <i className="nf-dot" style={{ background: item.dotColor }} aria-hidden="true" />
                    <span className="nf-sym">{item.symbol}</span>
                    <span className="nf-val">{item.primary}</span>
                    <span className={`nf-delta nf-delta--${item.tone}`}>
                      <DeltaArrow tone={item.tone} />
                      {item.deltaText}
                    </span>
                    <span className="nf-sub">{item.secondary}</span>
                  </Link>
                ))}
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* DECK 2: COUNTER-SCROLLING CREDITWATCH CHIBI & PROVIDER EXCHANGE TAPE (Scrolls Right) */}
      {!compact && (
        <div
          className="nf-deck nf-deck--credit"
          aria-label="MEOW/ACC CreditWatch provider ratings ticker"
        >
          <div className="nf-deck__badge nf-deck__badge--pink">CREDIT</div>
          <div className="nf-viewport">
            <div className="nf-track nf-track--right">
              {[0, 1].map((dup) => (
                <div
                  key={dup}
                  className="nf-group"
                  aria-hidden={dup === 1 ? true : undefined}
                >
                  {creditTape.map((item, idx) => (
                    <Link
                      key={`${dup}-${item.id}-${idx}`}
                      href={item.href}
                      tabIndex={dup === 1 ? -1 : undefined}
                      className="nf-cell nf-cell--credit"
                    >
                      <img
                        src={item.chibiSrc}
                        alt=""
                        width={20}
                        height={20}
                        loading="lazy"
                        className="nf-chibi"
                      />
                      <span className="nf-sym">{item.name}</span>
                      <span className={`nf-grade nf-grade--${item.ratingTone}`}>
                        {item.rating}
                      </span>
                      <span className="nf-sub">{item.trend}</span>
                      <span className="nf-meta">{item.meta}</span>
                    </Link>
                  ))}
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {/* DECK 3: BRISK SURVEILLANCE ALERTS, RATING ACTIONS & ARBITRAGE WIRE (Scrolls Left) */}
      {!compact && (
        <div
          className="nf-deck nf-deck--wire"
          aria-label="Live market wire and CreditWatch surveillance tape"
        >
          <div className="nf-deck__badge nf-deck__badge--ultra">WIRE</div>
          <div className="nf-viewport">
            <div className="nf-track nf-track--wire">
              {[0, 1].map((dup) => (
                <div
                  key={dup}
                  className="nf-group"
                  aria-hidden={dup === 1 ? true : undefined}
                >
                  {wireTape.map((item, idx) => (
                    <Link
                      key={`${dup}-${item.id}-${idx}`}
                      href={item.href}
                      tabIndex={dup === 1 ? -1 : undefined}
                      className="nf-cell nf-cell--wire"
                    >
                      <span className={`nf-wire-tag nf-wire-tag--${item.tagTone}`}>
                        {item.tag}
                      </span>
                      <span className="nf-wire-text">{item.headline}</span>
                      <span className="nf-wire-metric">{item.metric}</span>
                    </Link>
                  ))}
                </div>
              ))}
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
