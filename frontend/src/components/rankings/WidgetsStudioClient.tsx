// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import { Icon } from '@/components/Icon';
import { useMarketData } from '@/rankings/useMarketData';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';

type BadgeMetric = 'summary' | 'cap' | 'ship' | 'cache' | 'latency';

export function WidgetsStudioClient() {
  const { data, hasLiveData } = useMarketData('all');
  const [selectedSlug, setSelectedSlug] = useState<string>('');
  const [metric, setMetric] = useState<BadgeMetric>('summary');
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const activeAsset = useMemo(() => {
    if (selectedSlug) {
      const found = data.assets.find((a) => a.slug === selectedSlug);
      if (found) return found;
    }
    return data.assets[0] ?? null;
  }, [data.assets, selectedSlug]);

  const slug = activeAsset?.slug ?? 'gpt-5-6-terra';
  const metricQs = metric === 'summary' ? '' : `?metric=${metric}`;
  const liveBadgePath = `/api/market/v1/badge/canonical/${slug}.svg${metricQs}`;
  const liveBadgeAbs = `https://meowacc.com${liveBadgePath}`;
  const tickerAbs = 'https://meowacc.com/api/market/v1/ticker.svg';

  const badgeMd = `[![MEOW/ACC ${activeAsset?.display_name ?? slug}](${liveBadgeAbs})](https://meowacc.com/models/${slug})`;
  const badgeHtml = `<a href="https://meowacc.com/models/${slug}" target="_blank" rel="noopener"><img src="${liveBadgeAbs}" alt="MEOW/ACC ${activeAsset?.display_name ?? slug} Tokenomics" /></a>`;
  const tickerMd = `[![MEOW/ACC Live AI Tokenomics Ticker](${tickerAbs})](https://meowacc.com/)`;
  const tickerHtml = `<a href="https://meowacc.com/" target="_blank" rel="noopener"><img src="${tickerAbs}" alt="MEOW/ACC Live AI Tokenomics Ticker" /></a>`;

  const copyText = async (id: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedId(id);
      setTimeout(() => setCopiedId(null), 1800);
    } catch {
      // Ignore clipboard failure
    }
  };

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Widgets studio ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Embeddable SVG Endpoints:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">Edge KV Cached · 60s TTL</span>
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
        active="widgets"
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
              <h1 className="cmc-head__title">Embeddable Live Ticker &amp; Tokenomics Widgets</h1>
              <p className="cmc-head__lede">
                Zero-JavaScript SVG shields and live market ticker strips for GitHub READMEs,
                status pages, and engineering wikis—rendered directly from verified{' '}
                <code>HEAV3NS-MICRO</code> telemetry at the Cloudflare edge.
              </p>
            </div>
            <div className="cmc-head__controls">
              <Link href="/meow10" className="cmc-action-btn cmc-action-btn--pink">
                MEOW-10 Index <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        <div className="cmc-charts-grid">
          {/* Live Ticker Marquee Strip Widget */}
          <section className="cmc-plate cmc-charts-grid__full">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Live Global AI Tokenomics Ticker Strip (SVG)</h2>
              <div style={{ display: 'flex', gap: 8 }}>
                <button
                  type="button"
                  className="cmc-cols-popover__reset"
                  onClick={() => void copyText('ticker-md', tickerMd)}
                >
                  {copiedId === 'ticker-md' ? 'Copied Markdown' : 'Copy Markdown'}
                </button>
                <button
                  type="button"
                  className="cmc-cols-popover__reset"
                  onClick={() => void copyText('ticker-html', tickerHtml)}
                >
                  {copiedId === 'ticker-html' ? 'Copied HTML' : 'Copy HTML'}
                </button>
              </div>
            </div>

            <div
              style={{
                padding: '16px',
                borderRadius: 12,
                background: '#04060c',
                border: '1px solid rgba(169, 185, 255, 0.16)',
                overflowX: 'auto',
              }}
            >
              {/* eslint-disable-next-line @next/next/no-img-element */}
              <img
                src="/api/market/v1/ticker.svg"
                alt="MEOW/ACC Live AI Tokenomics Ticker Strip"
                style={{ maxWidth: '100%', height: 'auto', display: 'block' }}
              />
            </div>

            <pre className="cmc-code-block">{tickerMd}</pre>
          </section>

          {/* Canonical Model Shield Builder */}
          <section className="cmc-plate cmc-charts-grid__full">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Canonical Model Shield Builder</h2>
              <div style={{ display: 'flex', gap: 8 }}>
                <button
                  type="button"
                  className="cmc-cols-popover__reset"
                  onClick={() => void copyText('badge-md', badgeMd)}
                >
                  {copiedId === 'badge-md' ? 'Copied Markdown' : 'Copy Markdown'}
                </button>
                <button
                  type="button"
                  className="cmc-cols-popover__reset"
                  onClick={() => void copyText('badge-html', badgeHtml)}
                >
                  {copiedId === 'badge-html' ? 'Copied HTML' : 'Copy HTML'}
                </button>
              </div>
            </div>

            <div className="cmc-converter-controls">
              <div>
                <span className="cmc-converter__label">Select Canonical Model</span>
                <div className="cmc-converter__presets" style={{ marginTop: 6 }}>
                  {data.assets.map((a) => (
                    <button
                      key={a.slug}
                      type="button"
                      className={`cmc-converter__preset ${slug === a.slug ? 'is-active' : ''}`}
                      onClick={() => setSelectedSlug(a.slug)}
                    >
                      {a.display_name} ({a.ticker})
                    </button>
                  ))}
                </div>
              </div>

              <div>
                <span className="cmc-converter__label">Badge Metric</span>
                <div className="cmc-mini-tabs" role="tablist" aria-label="Badge metric" style={{ marginTop: 6 }}>
                  {(
                    [
                      ['summary', 'Summary'],
                      ['cap', 'vTOK Cap'],
                      ['ship', 'Ship %'],
                      ['cache', 'KV-Cache'],
                      ['latency', 'Latency p50'],
                    ] as const
                  ).map(([id, label]) => (
                    <button
                      key={id}
                      type="button"
                      role="tab"
                      aria-selected={metric === id}
                      className={metric === id ? 'is-active' : ''}
                      onClick={() => setMetric(id)}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <div
              style={{
                padding: '18px 16px',
                borderRadius: 12,
                background: '#04060c',
                border: '1px solid rgba(169, 185, 255, 0.16)',
                display: 'flex',
                alignItems: 'center',
                gap: 14,
                flexWrap: 'wrap',
              }}
            >
              {/* eslint-disable-next-line @next/next/no-img-element */}
              <img
                src={liveBadgePath}
                alt={`Live MEOW/ACC badge for ${activeAsset?.display_name ?? slug}`}
                style={{ height: 26, width: 'auto' }}
              />
              <code style={{ fontFamily: "var(--font-mono, 'Red Hat Mono', monospace)", fontSize: '0.76rem', color: '#a9b9ff' }}>
                GET {liveBadgePath}
              </code>
            </div>

            <pre className="cmc-code-block">{badgeMd}</pre>
          </section>
        </div>
      </div>
    </main>
  );
}
