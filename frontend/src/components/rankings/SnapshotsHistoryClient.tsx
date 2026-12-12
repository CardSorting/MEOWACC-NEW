// [LAYER: UI]
'use client';

import Link from 'next/link';
import { Icon } from '@/components/Icon';
import {
  useMarketData,
  useMarketSnapshotsAudit,
} from '@/rankings/useMarketData';
import { formatCompactTokens } from '@/rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';

function fmtUtc(ms: number | null | undefined): string {
  if (!ms) return '—';
  const d = new Date(ms);
  if (Number.isNaN(d.getTime())) return '—';
  return d.toISOString().replace('T', ' ').slice(0, 19) + ' UTC';
}

export function SnapshotsHistoryClient() {
  const { data, hasLiveData } = useMarketData('all');
  const liveAudit = useMarketSnapshotsAudit();

  const publications = liveAudit?.publications ?? [];
  const glxbShards = liveAudit?.glxb_shards ?? [];
  const persistence = liveAudit?.persistence;

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Historical snapshots ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Latest Revision:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">Rev #{data.schedule.revision}</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Freshness:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">{data.schedule.freshness}</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Verified Cap:</span>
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
              {persistence?.durability_mode ?? 'D1 + GLXB v2'}
            </span>
          </div>
        </div>
      </div>

      <MarketSubNav
        active="snapshots"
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
              <h1 className="cmc-head__title">Historical Snapshots &amp; GLXB Proof of Telemetry</h1>
              <p className="cmc-head__lede">
                Every scheduled 15-minute UTC publication revision, cryptographic SHA-256 digest,
                and compressed <code>GLXB</code> shard catalog entry backing the MEOW/ACC market
                rankings.
              </p>
            </div>
            <div className="cmc-head__controls">
              <Link href="/methodology" className="cmc-action-btn">
                Methodology &amp; Glossary
              </Link>
              <Link href="/meow10" className="cmc-action-btn cmc-action-btn--pink">
                MEOW-10 Index <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        <section className="cmc-bento" aria-label="Ledger durability summary">
          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Active Publication</h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">{data.schedule.freshness}</span>
            </div>
            <div className="cmc-plate__big">Rev #{data.schedule.revision}</div>
            <div className="cmc-plate__foot">
              <span>{fmtUtc(data.schedule.published_at_ms)}</span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">D1 State Version</h2>
              <span className="cmc-plate__badge cmc-plate__badge--neutral">Monotonic WAL</span>
            </div>
            <div className="cmc-plate__big">v{persistence?.state_version ?? 1}</div>
            <div className="cmc-plate__foot">
              <span>Seq #{persistence?.authoritative_seq ?? 0}</span>
              <span>Compactions {persistence?.compactions ?? 0}</span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Sealed Event Shards</h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">CRC32 Checked</span>
            </div>
            <div className="cmc-plate__big">{data.schedule.sealed_shards}</div>
            <div className="cmc-plate__foot">
              <span>Observed Turns <strong>{data.global.total_turns.toLocaleString()}</strong></span>
            </div>
          </article>

          <article className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Snapshot Digest</h2>
              <span className="cmc-plate__badge cmc-plate__badge--neutral">SHA-256</span>
            </div>
            <div className="cmc-plate__big" style={{ fontSize: '0.92rem' }}>
              {data.schedule.snapshot_sha256
                ? `${data.schedule.snapshot_sha256.slice(0, 14)}…`
                : 'Seeded GLXB'}
            </div>
            <div className="cmc-plate__foot">
              <span>Cron <strong>{data.schedule.cron_expression}</strong></span>
            </div>
          </article>
        </section>

        {/* Chronological Publications Table */}
        <section className="cmc-table-plate" style={{ marginBottom: 18 }}>
          <div
            style={{
              padding: '14px 16px',
              borderBottom: '1px solid rgba(169, 185, 255, 0.14)',
              display: 'flex',
              justifyContent: 'space-between',
              alignItems: 'center',
              gap: 10,
            }}
          >
            <h2 className="cmc-plate__title" style={{ fontSize: '0.96rem' }}>
              Scheduled Publication Revisions ({publications.length})
            </h2>
            <span className="cmc-cell-sub">15m UTC Cron Ledger</span>
          </div>
          {publications.length === 0 ? (
            <div className="cmc-empty">
              <h3>Current revision #{data.schedule.revision} active</h3>
              <p>
                Published via <code>{data.schedule.trigger_source}</code> with{' '}
                {data.global.total_turns.toLocaleString()} verified turns across{' '}
                {data.global.observed_models} canonical models.
              </p>
            </div>
          ) : (
            <div className="cmc-table-scroll">
              <table className="cmc-table" style={{ minWidth: 840 }}>
                <thead>
                  <tr>
                    <th className="is-left">Revision</th>
                    <th className="is-left">Published UTC</th>
                    <th className="is-left">Trigger</th>
                    <th>Turns</th>
                    <th>Models</th>
                    <th>Sealed Shards</th>
                    <th className="is-left">SHA-256 Fingerprint</th>
                  </tr>
                </thead>
                <tbody>
                  {publications.map((p) => (
                    <tr key={`${p.revision}-${p.published_at_ms}`} className="cmc-row">
                      <td className="is-left">
                        <span className="cmc-cell-primary">Rev #{p.revision}</span>
                      </td>
                      <td className="is-left">
                        <span className="cmc-cell-sub">{fmtUtc(p.published_at_ms)}</span>
                      </td>
                      <td className="is-left">
                        <span className="cmc-tag">{p.trigger_source}</span>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">{p.observed_turns.toLocaleString()}</span>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">{p.observed_models}</span>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">{p.sealed_shards}</span>
                      </td>
                      <td className="is-left">
                        <code style={{ fontFamily: "var(--font-mono, 'Red Hat Mono', monospace)", fontSize: '0.76rem', color: '#a9b9ff' }}>
                          {p.snapshot_sha256 ? p.snapshot_sha256.slice(0, 20) : '—'}
                        </code>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>

        {/* GLXB Shard Integrity Catalog (when populated in D1) */}
        {glxbShards.length > 0 && (
          <section className="cmc-table-plate">
            <div
              style={{
                padding: '14px 16px',
                borderBottom: '1px solid rgba(169, 185, 255, 0.14)',
              }}
            >
              <h2 className="cmc-plate__title" style={{ fontSize: '0.96rem' }}>
                Verified GLXB Binary Shard Catalog ({glxbShards.length})
              </h2>
            </div>
            <div className="cmc-table-scroll">
              <table className="cmc-table" style={{ minWidth: 820 }}>
                <thead>
                  <tr>
                    <th className="is-left">Route / File</th>
                    <th className="is-left">Schema</th>
                    <th>Records</th>
                    <th>Compressed</th>
                    <th>Ratio</th>
                    <th className="is-left">SHA-256</th>
                  </tr>
                </thead>
                <tbody>
                  {glxbShards.map((s) => (
                    <tr key={`${s.route}-${s.shard_id}-${s.file_name}`} className="cmc-row">
                      <td className="is-left">
                        <span className="cmc-cell-primary">{s.file_name}</span>
                      </td>
                      <td className="is-left">
                        <span className="cmc-tag">{s.schema_id}</span>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">{s.record_count}</span>
                      </td>
                      <td>
                        <span className="cmc-cell-primary">{(s.byte_size / 1024).toFixed(1)} KB</span>
                      </td>
                      <td>
                        <span className="cmc-ship-badge cmc-ship-badge--high">
                          {s.compression_ratio.toFixed(2)}x
                        </span>
                      </td>
                      <td className="is-left">
                        <code style={{ fontFamily: "var(--font-mono, 'Red Hat Mono', monospace)", fontSize: '0.75rem', color: '#a9b9ff' }}>
                          {s.sha256.slice(0, 20)}
                        </code>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </section>
        )}
      </div>
    </main>
  );
}
