// [LAYER: UI]
'use client';

import { startTransition, useMemo, useState } from 'react';
import Link from 'next/link';
import { Icon } from '@/components/Icon';
import { useMarketData } from '@/rankings/useMarketData';
import { formatCompactTokens, formatLatencyMs } from '@/rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import {
  HorizontalRankBarChart,
  InteractiveDonutChart,
} from './MarketChartsPrimitives';

interface ProtocolRow {
  protocol: string;
  displayName: string;
  color: string;
  verifiedTokenCap: number;
  verifiedCapSharePct: number;
  rawTokenVolume: number;
  turns: number;
  verifiedShipRate: number;
  avgKvCacheHitRate: number;
  medianP50Ms: number;
  liveExchangesCount: number;
  catalogExchangesCount: number;
  activeModelsCount: number;
  topExchanges: Array<{ id: string; displayName: string; monogram: string; colorHex: string }>;
}

type ProtocolChartLens = 'cap' | 'exchanges' | 'raw' | 'ship';

const PROTOCOL_PALETTE = [
  '#30d158',
  '#4c73ff',
  '#ff4fa3',
  '#ffb340',
  '#38bdf8',
  '#a78bfa',
  '#f97316',
  '#14b8a6',
];

function protocolDisplayName(proto: string): string {
  switch (proto.toLowerCase()) {
    case 'openai_codex':
    case 'open_ai_codex':
      return 'OpenAI Codex Wire';
    case 'openai_responses':
    case 'open_ai_responses':
      return 'OpenAI Responses API';
    case 'openai_chat':
    case 'open_ai_chat':
    case 'openai_compatible':
    case 'open_ai_compatible':
      return 'OpenAI-Compatible Chat';
    case 'local_open_ai':
    case 'local_openai':
      return 'Local OpenAI-Compatible';
    case 'custom_open_ai':
    case 'custom_openai':
      return 'Custom OpenAI-Compatible';
    case 'anthropic_messages':
      return 'Anthropic Messages API';
    case 'gemini_generate':
    case 'google_gemini':
      return 'Google Gemini GenerateContent';
    case 'ollama_native':
    case 'ollama':
      return 'Ollama Native Local Runtime';
    case 'aws_bedrock':
      return 'AWS Bedrock Converse';
    default:
      return proto
        .split('_')
        .map((w) => (w ? w[0].toUpperCase() + w.slice(1) : ''))
        .join(' ');
  }
}

export function ProtocolsClient() {
  const { data, hasLiveData } = useMarketData('all');
  const [chartLens, setChartLens] = useState<ProtocolChartLens>('cap');

  const rows = useMemo<ProtocolRow[]>(() => {
    const grouped = new Map<string, typeof data.exchanges>();
    for (const ex of data.exchanges) {
      const key = (ex.wire_protocol || 'openai_compatible').toLowerCase();
      const arr = grouped.get(key) ?? [];
      arr.push(ex);
      grouped.set(key, arr);
    }

    const totalCap = data.global.total_verified_token_cap;
    const result: ProtocolRow[] = [];
    for (const [proto, list] of grouped.entries()) {
      const verifiedTokenCap = list.reduce((s, e) => s + e.verified_token_cap, 0);
      const rawTokenVolume = list.reduce((s, e) => s + e.raw_token_volume, 0);
      const turns = list.reduce((s, e) => s + e.turns, 0);
      const wSum = Math.max(1, turns);
      const verifiedShipRate =
        turns > 0 ? list.reduce((s, e) => s + e.verified_ship_rate * e.turns, 0) / wSum : 0;
      const avgKvCacheHitRate =
        turns > 0 ? list.reduce((s, e) => s + e.avg_kv_cache_hit_rate * e.turns, 0) / wSum : 0;
      const medianP50Ms =
        turns > 0
          ? Math.round(list.reduce((s, e) => s + e.median_p50_ms * e.turns, 0) / wSum)
          : 0;
      const liveExchangesCount = list.filter((e) => e.observed_live).length;
      const activeModelsCount = list.reduce((s, e) => s + e.active_models_count, 0);
      const topExchanges = [...list]
        .sort(
          (a, b) =>
            Number(b.observed_live) - Number(a.observed_live) ||
            b.verified_token_cap - a.verified_token_cap ||
            a.display_name.localeCompare(b.display_name),
        )
        .slice(0, 4)
        .map((e) => ({
          id: e.id,
          displayName: e.display_name,
          monogram: e.monogram,
          colorHex: e.color_hex,
        }));

      result.push({
        protocol: proto,
        displayName: protocolDisplayName(proto),
        color: '#4c73ff',
        verifiedTokenCap,
        verifiedCapSharePct: totalCap > 0 ? (verifiedTokenCap / totalCap) * 100 : 0,
        rawTokenVolume,
        turns,
        verifiedShipRate,
        avgKvCacheHitRate,
        medianP50Ms,
        liveExchangesCount,
        catalogExchangesCount: list.length,
        activeModelsCount,
        topExchanges,
      });
    }

    return result
      .sort(
        (a, b) =>
          b.verifiedTokenCap - a.verifiedTokenCap ||
          b.liveExchangesCount - a.liveExchangesCount ||
          b.catalogExchangesCount - a.catalogExchangesCount,
      )
      .map((row, idx) => ({
        ...row,
        color: PROTOCOL_PALETTE[idx % PROTOCOL_PALETTE.length],
      }));
  }, [data.exchanges, data.global.total_verified_token_cap]);

  const donutSlices = useMemo(() => {
    return rows.map((r) => ({
      id: r.protocol,
      label: r.displayName,
      value:
        chartLens === 'exchanges'
          ? r.catalogExchangesCount
          : chartLens === 'raw'
            ? r.rawTokenVolume
            : chartLens === 'ship'
              ? Math.round(r.verifiedShipRate * 100)
              : r.verifiedTokenCap,
      color: r.color,
    }));
  }, [rows, chartLens]);

  const barItems = useMemo(() => {
    return [...rows]
      .sort((a, b) => {
        if (chartLens === 'exchanges') return b.catalogExchangesCount - a.catalogExchangesCount;
        if (chartLens === 'raw') return b.rawTokenVolume - a.rawTokenVolume;
        if (chartLens === 'ship') return b.verifiedShipRate - a.verifiedShipRate;
        return b.verifiedTokenCap - a.verifiedTokenCap || b.catalogExchangesCount - a.catalogExchangesCount;
      })
      .map((r) => ({
        id: r.protocol,
        label: r.displayName,
        sublabel:
          chartLens === 'exchanges'
            ? `${r.liveExchangesCount} live`
            : r.turns > 0
              ? `${r.turns.toLocaleString()} turns`
              : `${r.catalogExchangesCount} catalog venues`,
        value:
          chartLens === 'exchanges'
            ? r.catalogExchangesCount
            : chartLens === 'raw'
              ? r.rawTokenVolume
              : chartLens === 'ship'
                ? r.verifiedShipRate * 100
                : r.verifiedTokenCap,
        formattedValue:
          chartLens === 'exchanges'
            ? `${r.catalogExchangesCount} venues`
            : chartLens === 'raw'
              ? `${formatCompactTokens(r.rawTokenVolume)} tok`
              : chartLens === 'ship'
                ? `${(r.verifiedShipRate * 100).toFixed(1)}%`
                : `${formatCompactTokens(r.verifiedTokenCap)} vTOK`,
        color: r.color,
      }));
  }, [rows, chartLens]);

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Wire protocol rankings ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Wire Protocols:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">{rows.length} ecosystems</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Tracked Exchanges:</span>
              <span className="cmc-ribbon__v">{data.exchanges.length}</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Verified Cap:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">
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
              Rev #{data.schedule.revision}
            </span>
          </div>
        </div>
      </div>

      <MarketSubNav
        active="protocols"
        counts={{
          models: data.assets.length,
          exchanges: data.exchanges.length,
          categories: data.categories?.length ?? 0,
        }}
      />

      <div className="cmc-wrap" style={{ paddingBottom: 56 }}>
        <header className="cmc-head">
          <div className="cmc-head__row">
            <div>
              <h1 className="cmc-head__title">AI Wire Protocols &amp; Inference Ecosystem Rankings</h1>
              <p className="cmc-head__lede">
                Interactive protocol dominance and ecosystem charts across all{' '}
                {data.exchanges.length} Factory exchanges—comparing OpenAI Responses, Anthropic
                Messages, Gemini, Ollama Native, and OpenAI-Compatible rails by Verified Token Cap,
                exchange breadth, and ship rate.
              </p>
            </div>
            <div className="cmc-head__controls">
              <Link href="/charts" className="cmc-action-btn">
                Global Charts
              </Link>
              <Link href="/meow10" className="cmc-action-btn cmc-action-btn--pink">
                MEOW-10 Index <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        {/* CMC Chain-Ranking Style Lens Switcher */}
        <div className="cmc-toolbar" style={{ marginBottom: 14 }}>
          <div className="cmc-cat-pills" role="tablist" aria-label="Protocol chart metric">
            {(
              [
                ['cap', 'Verified Token Cap'],
                ['exchanges', 'Exchange Breadth (65)'],
                ['raw', 'Raw Token Volume'],
                ['ship', 'Verified Ship %'],
              ] as const
            ).map(([id, label]) => (
              <button
                key={id}
                type="button"
                role="tab"
                aria-selected={chartLens === id}
                className={`cmc-pill ${chartLens === id ? 'is-active' : ''}`}
                onClick={() => startTransition(() => setChartLens(id))}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        {/* 2-Panel Interactive Chain-Ranking Visual Deck */}
        <section className="cmc-charts-grid" style={{ paddingBottom: 18 }} aria-label="Protocol ranking charts">
          <div className="cmc-plate">
            <InteractiveDonutChart
              title="Ecosystem Share by Wire Protocol"
              badge={
                chartLens === 'exchanges'
                  ? '65 Factory Rails'
                  : chartLens === 'raw'
                    ? 'Raw Tokens'
                    : chartLens === 'ship'
                      ? 'Ship Rate'
                      : 'Verified Cap'
              }
              slices={donutSlices}
              centerLabel="Protocols"
              formatValue={(v) =>
                chartLens === 'exchanges'
                  ? `${Math.round(v)} venues`
                  : chartLens === 'ship'
                    ? `${v.toFixed(1)}%`
                    : formatCompactTokens(Math.round(v))
              }
            />
          </div>

          <div className="cmc-plate">
            <HorizontalRankBarChart
              title="Protocol Ecosystem Ranking Comparison"
              badge={rows.length + ' Protocols'}
              items={barItems}
            />
          </div>
        </section>

        <section className="cmc-table-plate" aria-label="Wire protocol rankings table">
          <div className="cmc-table-scroll">
            <table className="cmc-table" style={{ minWidth: 960 }}>
              <thead>
                <tr>
                  <th style={{ width: 46 }}>#</th>
                  <th className="is-left">Wire Protocol / Runtime</th>
                  <th className="is-left">Leading Exchanges</th>
                  <th>Verified Cap</th>
                  <th>Share %</th>
                  <th>Ship %</th>
                  <th>KV-Cache</th>
                  <th>p50</th>
                  <th>Exchanges</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((p, idx) => (
                  <tr key={p.protocol} className="cmc-row">
                    <td>
                      <span className="cmc-rank-num">{idx + 1}</span>
                    </td>
                    <td className="is-left">
                      <div className="cmc-asset__meta">
                        <div className="cmc-asset__top">
                          <span
                            style={{
                              width: 9,
                              height: 9,
                              borderRadius: 3,
                              background: p.color,
                              display: 'inline-block',
                              marginRight: 4,
                            }}
                          />
                          <span className="cmc-asset__name">{p.displayName}</span>
                          <span className="cmc-asset__ticker">{p.protocol}</span>
                        </div>
                        <div className="cmc-asset__sub">
                          <span>{p.activeModelsCount} observed live models</span>
                        </div>
                      </div>
                    </td>
                    <td className="is-left">
                      <div className="cmc-cat-top-models">
                        {p.topExchanges.map((ex) => (
                          <Link
                            key={`${p.protocol}-${ex.id}`}
                            href={`/providers/${ex.id}`}
                            className="cmc-cat-pill"
                          >
                            <span
                              className="cmc-monogram cmc-monogram--sm"
                              style={{
                                background: ex.colorHex,
                                width: 16,
                                height: 16,
                                fontSize: '0.52rem',
                                borderRadius: 4,
                              }}
                            >
                              {ex.monogram}
                            </span>
                            <span>{ex.displayName}</span>
                          </Link>
                        ))}
                      </div>
                    </td>
                    <td>
                      <div className="cmc-cell-stack">
                        <span className="cmc-cell-primary">
                          {p.verifiedTokenCap > 0
                            ? `${formatCompactTokens(p.verifiedTokenCap)} vTOK`
                            : '—'}
                        </span>
                        <span className="cmc-cell-sub">
                          {p.turns > 0 ? `${p.turns.toLocaleString()} turns` : 'Catalog'}
                        </span>
                      </div>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {p.verifiedCapSharePct > 0 ? `${p.verifiedCapSharePct.toFixed(1)}%` : '—'}
                      </span>
                    </td>
                    <td>
                      <span
                        className={`cmc-ship-badge ${
                          p.turns === 0
                            ? ''
                            : p.verifiedShipRate >= 0.8
                              ? 'cmc-ship-badge--high'
                              : p.verifiedShipRate >= 0.55
                                ? 'cmc-ship-badge--mid'
                                : 'cmc-ship-badge--low'
                        }`}
                      >
                        {p.turns > 0 ? `${(p.verifiedShipRate * 100).toFixed(1)}%` : '—'}
                      </span>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {p.turns > 0 ? `${Math.round(p.avgKvCacheHitRate * 100)}%` : '—'}
                      </span>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {p.medianP50Ms > 0 ? formatLatencyMs(p.medianP50Ms) : '—'}
                      </span>
                    </td>
                    <td>
                      <span className="cmc-cell-primary">
                        {p.liveExchangesCount}
                        <span className="cmc-cell-sub"> / {p.catalogExchangesCount}</span>
                      </span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      </div>
    </main>
  );
}
