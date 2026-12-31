// [LAYER: UI]
'use client';

import { startTransition, useEffect, useMemo, useState } from 'react';
import { useMarketData } from '../../rankings/useMarketData';
import type { RankingWindow } from '../../rankings/types';
import type { MarketHarnessTrendsResponse } from '../../rankings/marketTypes';
import type { HarnessTrendSlug } from '../../rankings/paretoEngine';
import {
  getTrendsDict,
  resolveBrowserTrendsLocale,
  type TrendsLocale,
} from '../../rankings/trendsI18n';
import { formatCompactTokens } from '../../rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';
import { HarnessParetoChart } from './HarnessParetoChart';
import { HarnessTrendNav, HarnessTrendsDirectory } from './HarnessTrendNav';

const WINDOWS: Array<{ id: RankingWindow; label: string }> = [
  { id: '24h', label: '24h' },
  { id: '7d', label: '7d' },
  { id: '30d', label: '30d' },
  { id: 'all', label: 'All' },
];

export function HarnessTrendViewClient({
  mode = 'hub',
  trendSlug = 'frontier',
}: {
  mode?: 'hub' | 'detail';
  trendSlug?: HarnessTrendSlug;
}) {
  const [windowFilter, setWindowFilter] = useState<RankingWindow>('all');
  const [locale, setLocale] = useState<TrendsLocale>('en');
  const { data, hasLiveData } = useMarketData(windowFilter);
  const [liveTrendsPayload, setLiveTrendsPayload] = useState<MarketHarnessTrendsResponse | null>(
    null,
  );

  useEffect(() => {
    setLocale(resolveBrowserTrendsLocale());
  }, []);

  // Hydrate directly from the live backend `/api/market/v1/harnesses/trends` endpoint
  // and re-sync automatically whenever SSE updates `schedule.revision` or `observed_turns`.
  useEffect(() => {
    let active = true;
    const qs = windowFilter !== 'all' ? `?window=${encodeURIComponent(windowFilter)}` : '';
    const endpoint =
      mode === 'hub'
        ? `/api/market/v1/harnesses/trends${qs}`
        : `/api/market/v1/harnesses/trends/${encodeURIComponent(trendSlug)}${qs}`;

    fetch(endpoint, { headers: { Accept: 'application/json' } })
      .then((res) => (res.ok ? (res.json() as Promise<MarketHarnessTrendsResponse>) : null))
      .then((payload) => {
        if (active && payload && Array.isArray(payload.harnesses)) {
          setLiveTrendsPayload(payload);
        }
      })
      .catch(() => {
        // Gracefully retain live snapshot / GLXB shard fallback
      });

    return () => {
      active = false;
    };
  }, [
    mode,
    trendSlug,
    windowFilter,
    data.schedule.revision,
    data.schedule.observed_turns,
  ]);

  const harnesses = useMemo(
    () =>
      liveTrendsPayload && liveTrendsPayload.harnesses.length > 0
        ? liveTrendsPayload.harnesses
        : (data.harnesses ?? []),
    [liveTrendsPayload, data.harnesses],
  );
  const observedHarnesses = useMemo(
    () => harnesses.filter((h) => h.observed_live),
    [harnesses],
  );
  const totalRawTokens = useMemo(
    () => observedHarnesses.reduce((s, h) => s + h.raw_token_volume, 0),
    [observedHarnesses],
  );
  const sources = liveTrendsPayload?.telemetry_sources ?? null;
  const activeRevision = liveTrendsPayload?.schedule.revision ?? data.schedule.revision;
  const isLive = hasLiveData || liveTrendsPayload !== null;

  const dict = getTrendsDict(locale);
  const trendCopy = dict.trends[trendSlug];

  return (
    <main id="main" className="ht-page">
      {/* Global Harness Telemetry Ribbon */}
      <div className="cmc-ribbon" role="region" aria-label="Harness trends telemetry ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Harnesses:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">
                {observedHarnesses.length} live / {harnesses.length} Factory
              </span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Volume:</span>
              <span className="cmc-ribbon__v">{formatCompactTokens(totalRawTokens)} tok</span>
            </span>
            {sources && (
              <span className="cmc-ribbon__stat">
                <span className="cmc-ribbon__k">Captured:</span>
                <span className="cmc-ribbon__v">
                  {sources.native_glxb_turns.toLocaleString()} native ·{' '}
                  {sources.mcp_turns.toLocaleString()} MCP
                  {sources.http_ingest_turns > 0
                    ? ` · ${sources.http_ingest_turns.toLocaleString()} ingest`
                    : ''}
                </span>
              </span>
            )}
          </div>
          <div className="cmc-ribbon__right">
            <MarketOmnibox assets={data.assets} exchanges={data.exchanges} />
            <span className="cmc-live-pill">
              <span
                className={`cmc-live-dot ${isLive ? '' : 'cmc-live-dot--shard'}`}
                aria-hidden="true"
              />
              {isLive ? `Live · Rev #${activeRevision}` : `GLXB · Rev #${activeRevision}`}
            </span>
          </div>
        </div>
      </div>

      <MarketSubNav
        active="harness_trends"
        counts={{
          models: data.assets.length,
          exchanges: data.exchanges.length,
          harnesses: observedHarnesses.length,
          categories: data.categories?.length ?? 0,
        }}
      />

      <div className="ht-wrap">
        <HarnessTrendNav active={mode === 'hub' ? 'hub' : trendSlug} locale={locale} />

        <header className="ht-page-head">
          <div>
            <h1 className="ht-page-head__title">
              {mode === 'hub' ? dict.hubTitle : trendCopy.title}
            </h1>
            <p className="ht-page-head__lead">
              {mode === 'hub' ? dict.hubSubtitle : trendCopy.pedagogyLead}
            </p>
          </div>

          <div className="ht-page-head__controls">
            <div className="cmc-segmented" role="tablist" aria-label="Time window">
              {WINDOWS.map((w) => (
                <button
                  key={w.id}
                  type="button"
                  role="tab"
                  aria-selected={windowFilter === w.id}
                  className={windowFilter === w.id ? 'is-active' : ''}
                  onClick={() => startTransition(() => setWindowFilter(w.id))}
                >
                  {w.label}
                </button>
              ))}
            </div>
          </div>
        </header>

        {mode === 'hub' && <HarnessTrendsDirectory locale={locale} />}

        <HarnessParetoChart
          harnesses={harnesses}
          trendSlug={trendSlug}
          locale={locale}
          onLocaleChange={setLocale}
          syncUrl
        />

        {mode === 'detail' && (
          <section aria-label="Other dedicated harness trend pages" style={{ marginTop: 6 }}>
            <HarnessTrendsDirectory locale={locale} excludeSlug={trendSlug} />
          </section>
        )}
      </div>
    </main>
  );
}
