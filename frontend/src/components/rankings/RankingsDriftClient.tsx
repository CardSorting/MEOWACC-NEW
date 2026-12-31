// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useCuratedDrift } from '../../rankings/useCuratedRankings';
import { RankingsShell } from './RankingsShell';
import { VelocityChronicle } from './VelocityChronicle';

function fmtTs(ms: number): string {
  try {
    return new Date(ms).toLocaleString('en-US', {
      month: 'short',
      day: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    });
  } catch {
    return String(ms);
  }
}

export function RankingsDriftClient() {
  const {
    hasLiveData,
    usingPublishedSnapshot,
    activeTier,
    trends,
    publicationHistory,
    schedule,
    syncing,
    setPreviewTier,
    syncHeav3ns,
    reload,
  } = useCuratedDrift();

  return (
    <main id="main">
      <RankingsShell
        current="drift"
        schemaId="meowacc.rankings.drift/v1"
        schedule={schedule}
        usingPublishedSnapshot={usingPublishedSnapshot}
        hasLiveData={hasLiveData}
        tier={activeTier}
        serverEnforced={false}
        syncing={syncing}
        onTierPreviewChange={setPreviewTier}
        onSyncHeav3ns={() => void syncHeav3ns(reload)}
        onRefreshNow={() => void reload()}
      />

      <header className="rk-subpage-hero">
        <div className="rk-subpage-hero__inner">
          <div>
            <h1>Drift Watch &amp; Regression Chronicle</h1>
            <p>
              Continuous period-over-period telemetry from real <code>HEAV3NS-MICRO</code> turns
              tracking prompt-cache cliffs, median latency regressions, velocity breakouts, and
              scheduled publication revisions.
            </p>
          </div>
          <div className="rk-subpage-hero__meta">
            <Link href="/analytics/telemetry" className="btn btn--ghost-plum">
              Runtime Telemetry
            </Link>
            <Link href="/analytics/models" className="btn btn--pink">
              Model Leaderboard
            </Link>
          </div>
        </div>
      </header>

      <VelocityChronicle
        trends={trends}
        mode="live"
        tier={activeTier}
        serverEnforced={false}
        onTierPreviewChange={setPreviewTier}
      />

      <section className="rk-pulse-section" aria-labelledby="pub-history-title">
        <div className="section-inner">
          <div className="rk-pub-history">
            <h3 id="pub-history-title">
              Scheduled Publication Revision Log ({schedule.cron_expression})
            </h3>
            {publicationHistory.length === 0 ? (
              <p className="studio-sub">
                Revisions are appended automatically every{' '}
                <code>{Math.max(1, Math.round(schedule.cadence_seconds / 60))} minutes</code> by
                the Cloudflare Cron worker and Rust background scheduler.
              </p>
            ) : (
              <div className="ink-plate" style={{ overflowX: 'auto' }}>
                <table className="rk-tel-table">
                  <thead>
                    <tr>
                      <th scope="col">Revision</th>
                      <th scope="col">Published</th>
                      <th scope="col">Trigger</th>
                      <th scope="col" className="num">Turns</th>
                      <th scope="col" className="num">Models</th>
                      <th scope="col" className="num">Sealed Shards</th>
                      <th scope="col">Digest (SHA-256)</th>
                    </tr>
                  </thead>
                  <tbody>
                    {publicationHistory.map((pub) => (
                      <tr key={pub.revision}>
                        <td>
                          <code>Rev #{pub.revision}</code>
                        </td>
                        <td>{fmtTs(pub.published_at_ms)}</td>
                        <td>
                          <code>{pub.trigger_source}</code>
                        </td>
                        <td className="num">{pub.observed_turns.toLocaleString()}</td>
                        <td className="num">{pub.observed_models}</td>
                        <td className="num">{pub.sealed_shards}</td>
                        <td>
                          <code>{pub.snapshot_sha256.slice(0, 14)}…</code>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </div>
      </section>
    </main>
  );
}
