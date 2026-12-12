// [LAYER: UI]
'use client';

import { startTransition, useMemo, useState } from 'react';
import Link from 'next/link';
import { Icon } from '@/components/Icon';
import { useMarketData } from '@/rankings/useMarketData';
import { formatCompactTokens, formatLatencyMs } from '@/rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';

type HeatmapEntity = 'models' | 'exchanges';
type SizeMetric = 'verified_cap' | 'raw_volume' | 'turns';
type ColorMetric = 'ship_rate' | 'velocity' | 'cache';

interface HeatmapTile {
  id: string;
  href: string;
  title: string;
  ticker: string;
  subtitle: string;
  sizeValue: number;
  sharePct: number;
  shipRatePct: number;
  velocity: number;
  cachePct: number;
  p50Ms: number;
  turns: number;
  verifiedCap: number;
  rawVolume: number;
}

function tileToneBg(tile: HeatmapTile, colorBy: ColorMetric): { bg: string; border: string } {
  const score =
    colorBy === 'ship_rate'
      ? tile.shipRatePct
      : colorBy === 'velocity'
        ? tile.velocity
        : tile.cachePct;

  if (score >= 82) {
    return { bg: 'linear-gradient(155deg, #10492b 0%, #0b331e 100%)', border: '#30d158' };
  }
  if (score >= 65) {
    return { bg: 'linear-gradient(155deg, #163d33 0%, #0e2824 100%)', border: '#4be390' };
  }
  if (score >= 45) {
    return { bg: 'linear-gradient(155deg, #3c2f14 0%, #241b0b 100%)', border: '#ffb340' };
  }
  return { bg: 'linear-gradient(155deg, #4b1529 0%, #2d0b18 100%)', border: '#ff5c7c' };
}

export function HeatmapClient() {
  const { data, hasLiveData } = useMarketData('all');
  const [entity, setEntity] = useState<HeatmapEntity>('models');
  const [sizeBy, setSizeBy] = useState<SizeMetric>('verified_cap');
  const [colorBy, setColorBy] = useState<ColorMetric>('ship_rate');
  const [hoveredId, setHoveredId] = useState<string | null>(null);

  const tiles = useMemo<HeatmapTile[]>(() => {
    const raw: Omit<HeatmapTile, 'sharePct'>[] =
      entity === 'models'
        ? data.assets.map((a) => ({
            id: a.slug,
            href: `/models/${a.slug}`,
            title: a.display_name,
            ticker: a.ticker,
            subtitle:
              a.venue_count > 1
                ? `${a.venue_count} venues · ${a.primary_provider_display_name}`
                : a.primary_provider_display_name,
            sizeValue:
              sizeBy === 'verified_cap'
                ? Math.max(1, a.verified_token_cap)
                : sizeBy === 'raw_volume'
                  ? Math.max(1, a.raw_token_volume)
                  : Math.max(1, a.turns),
            shipRatePct: a.verified_ship_rate * 100,
            velocity: a.zenith_velocity_score,
            cachePct: a.kv_cache_hit_rate * 100,
            p50Ms: a.p50_ms,
            turns: a.turns,
            verifiedCap: a.verified_token_cap,
            rawVolume: a.raw_token_volume,
          }))
        : data.exchanges
            .filter((e) => e.observed_live)
            .map((e) => ({
              id: e.id,
              href: `/providers/${e.id}`,
              title: e.display_name,
              ticker: e.monogram,
              subtitle: `${e.active_models_count} live / ${e.catalog_models_count} catalog · ${e.billing_hint}`,
              sizeValue:
                sizeBy === 'verified_cap'
                  ? Math.max(1, e.verified_token_cap)
                  : sizeBy === 'raw_volume'
                    ? Math.max(1, e.raw_token_volume)
                    : Math.max(1, e.turns),
              shipRatePct: e.verified_ship_rate * 100,
              velocity: e.exchange_score,
              cachePct: e.avg_kv_cache_hit_rate * 100,
              p50Ms: e.median_p50_ms,
              turns: e.turns,
              verifiedCap: e.verified_token_cap,
              rawVolume: e.raw_token_volume,
            }));

    const sorted = [...raw].sort((a, b) => b.sizeValue - a.sizeValue);
    const total = sorted.reduce((acc, t) => acc + t.sizeValue, 0) || 1;
    return sorted.map((t) => ({ ...t, sharePct: (t.sizeValue / total) * 100 }));
  }, [data.assets, data.exchanges, entity, sizeBy]);

  const activeTile = useMemo(
    () => tiles.find((t) => t.id === hoveredId) ?? tiles[0] ?? null,
    [tiles, hoveredId],
  );

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Market heatmap ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Heatmap Scope:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">
                {tiles.length} Observed {entity === 'models' ? 'Models' : 'Exchanges'}
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Total Verified Cap:</span>
              <span className="cmc-ribbon__v">
                {formatCompactTokens(data.global.total_verified_token_cap)} vTOK
              </span>
            </span>
          </div>
          <div className="cmc-ribbon__right">
            <MarketOmnibox assets={data.assets} exchanges={data.exchanges} />
            <span className="cmc-live-pill">
              <span
                className={`cmc-live-dot ${hasLiveData ? '' : 'cmc-live-dot--shard'}`}
                aria-hidden="true"
              />
              {hasLiveData
                ? `Live · Rev #${data.schedule.revision}`
                : `GLXB · Rev #${data.schedule.revision}`}
            </span>
          </div>
        </div>
      </div>

      <MarketSubNav
        active="heatmap"
        counts={{
          models: data.assets.length,
          exchanges: data.exchanges.length,
          categories: data.categories?.length ?? 0,
        }}
      />

      <div className="cmc-wrap" style={{ paddingBottom: 52 }}>
        <header className="cmc-head">
          <div className="cmc-head__row">
            <div>
              <h1 className="cmc-head__title">AI Model Tokenomics Market Heatmap</h1>
              <p className="cmc-head__lede">
                Proportional treemap of observed AI models and provider exchanges—block area scales
                with token cap or turns, and fill heat signals verified ship reliability, velocity,
                or KV-cache reuse.
              </p>
            </div>
            <div className="cmc-head__controls">
              <div className="cmc-mode-seg" role="group" aria-label="Heatmap scope">
                <button
                  type="button"
                  className={entity === 'models' ? 'is-active' : ''}
                  aria-pressed={entity === 'models'}
                  onClick={() => startTransition(() => setEntity('models'))}
                >
                  Models
                </button>
                <button
                  type="button"
                  className={entity === 'exchanges' ? 'is-active' : ''}
                  aria-pressed={entity === 'exchanges'}
                  onClick={() => startTransition(() => setEntity('exchanges'))}
                >
                  Exchanges
                </button>
              </div>
              <Link href="/converter" className="cmc-action-btn cmc-action-btn--pink">
                Cost Converter <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        <div className="cmc-toolbar" style={{ marginBottom: 14 }}>
          <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', alignItems: 'center' }}>
            <span style={{ fontSize: '0.78rem', fontWeight: 700, color: '#33091f' }}>Size by:</span>
            <div className="cmc-segmented" role="tablist" aria-label="Heatmap area metric">
              {(
                [
                  ['verified_cap', 'Verified Cap'],
                  ['raw_volume', 'Raw Volume'],
                  ['turns', 'Turns'],
                ] as const
              ).map(([id, label]) => (
                <button
                  key={id}
                  type="button"
                  role="tab"
                  aria-selected={sizeBy === id}
                  className={sizeBy === id ? 'is-active' : ''}
                  onClick={() => startTransition(() => setSizeBy(id))}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', alignItems: 'center' }}>
            <span style={{ fontSize: '0.78rem', fontWeight: 700, color: '#33091f' }}>Heat color:</span>
            <div className="cmc-segmented" role="tablist" aria-label="Heatmap color metric">
              {(
                [
                  ['ship_rate', 'Ship %'],
                  ['velocity', 'Velocity'],
                  ['cache', 'KV-Cache %'],
                ] as const
              ).map(([id, label]) => (
                <button
                  key={id}
                  type="button"
                  role="tab"
                  aria-selected={colorBy === id}
                  className={colorBy === id ? 'is-active' : ''}
                  onClick={() => startTransition(() => setColorBy(id))}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>
        </div>

        {/* Live Inspector Strip */}
        {activeTile && (
          <section className="cmc-plate" style={{ marginBottom: 14 }} aria-label="Hovered tile readout">
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                gap: 14,
                flexWrap: 'wrap',
              }}
            >
              <div>
                <strong style={{ color: '#ffffff', fontSize: '1rem' }}>{activeTile.title}</strong>{' '}
                <span className="cmc-asset__ticker">{activeTile.ticker}</span>
                <span style={{ marginLeft: 10, fontSize: '0.8rem', color: 'rgba(196, 208, 244, 0.78)' }}>
                  {activeTile.subtitle}
                </span>
              </div>
              <div
                style={{
                  display: 'flex',
                  gap: 16,
                  flexWrap: 'wrap',
                  fontFamily: "var(--font-mono, 'Red Hat Mono', monospace)",
                  fontSize: '0.8rem',
                  color: '#eef2ff',
                }}
              >
                <span>Share <strong>{activeTile.sharePct.toFixed(1)}%</strong></span>
                <span>Ship <strong>{activeTile.shipRatePct.toFixed(1)}%</strong></span>
                <span>Vel <strong>{activeTile.velocity.toFixed(1)}</strong></span>
                <span>Cache <strong>{Math.round(activeTile.cachePct)}%</strong></span>
                <span>p50 <strong>{formatLatencyMs(activeTile.p50Ms)}</strong></span>
                <Link href={activeTile.href} style={{ color: '#ff8bc3', textDecoration: 'none', fontWeight: 700 }}>
                  Inspect →
                </Link>
              </div>
            </div>
          </section>
        )}

        {/* Proportional Treemap Container */}
        <section className="cmc-heatmap-board" aria-label="Proportional market heatmap">
          {tiles.map((t) => {
            const tone = tileToneBg(t, colorBy);
            const flexWeight = Math.max(12, Math.round(t.sharePct * 10));
            const primaryMetric =
              colorBy === 'ship_rate'
                ? `${t.shipRatePct.toFixed(1)}% ship`
                : colorBy === 'velocity'
                  ? `${t.velocity.toFixed(1)} vel`
                  : `${Math.round(t.cachePct)}% cache`;
            return (
              <Link
                key={t.id}
                href={t.href}
                className="cmc-heatmap-tile"
                style={{
                  flex: `${flexWeight} 1 ${Math.max(170, Math.round(t.sharePct * 6.5))}px`,
                  minHeight: t.sharePct >= 30 ? 220 : t.sharePct >= 14 ? 175 : 145,
                  background: tone.bg,
                  borderColor: tone.border,
                }}
                onMouseEnter={() => setHoveredId(t.id)}
                onFocus={() => setHoveredId(t.id)}
              >
                <div className="cmc-heatmap-tile__top">
                  <span className="cmc-heatmap-tile__ticker">{t.ticker}</span>
                  <span className="cmc-heatmap-tile__share">{t.sharePct.toFixed(1)}%</span>
                </div>
                <div className="cmc-heatmap-tile__title">{t.title}</div>
                <div className="cmc-heatmap-tile__metric">{primaryMetric}</div>
                <div className="cmc-heatmap-tile__sub">
                  {formatCompactTokens(t.verifiedCap)} vTOK · {t.turns.toLocaleString()} turns ·{' '}
                  {formatLatencyMs(t.p50Ms)}
                </div>
              </Link>
            );
          })}
        </section>

        {/* Legend */}
        <div className="cmc-heatmap-legend" aria-label="Heatmap color legend">
          <span><i style={{ background: '#30d158' }} /> ≥ 82 (Peak)</span>
          <span><i style={{ background: '#4be390' }} /> 65–81 (Strong)</span>
          <span><i style={{ background: '#ffb340' }} /> 45–64 (Balanced)</span>
          <span><i style={{ background: '#ff5c7c' }} /> &lt; 45 (Friction Risk)</span>
        </div>
      </div>
    </main>
  );
}
