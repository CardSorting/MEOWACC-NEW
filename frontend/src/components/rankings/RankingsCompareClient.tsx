// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useCuratedCompare } from '../../rankings/useCuratedRankings';
import { RankingsShell } from './RankingsShell';
import { WorkdayComparator } from './WorkdayComparator';
import { MetricGuide } from './MetricGuide';

export function RankingsCompareClient() {
  const {
    hasLiveData,
    usingPublishedSnapshot,
    activeTier,
    serverEnforced,
    models,
    privacyGuarantees,
    schedule,
    syncing,
    setPreviewTier,
    syncHeav3ns,
    reload,
  } = useCuratedCompare();

  return (
    <main id="main">
      <RankingsShell
        current="compare"
        schemaId="meowacc.rankings.compare/v1"
        schedule={schedule}
        usingPublishedSnapshot={usingPublishedSnapshot}
        hasLiveData={hasLiveData}
        tier={activeTier}
        serverEnforced={serverEnforced}
        syncing={syncing}
        onTierPreviewChange={setPreviewTier}
        onSyncHeav3ns={() => void syncHeav3ns(reload)}
        onRefreshNow={() => void reload()}
      />

      <header className="rk-subpage-hero">
        <div className="rk-subpage-hero__inner">
          <div>
            <h1>Workday Translator &amp; Methodology Lab</h1>
            <p>
              Translate real <code>HEAV3NS-MICRO</code> latency and ship-rate metrics into
              developer minutes across a 40-turn workday, stress-test prompt-cache cost cliffs, and
              challenge our scoring weights directly.
            </p>
          </div>
          <div className="rk-subpage-hero__meta">
            <Link href="/analytics/models" className="btn btn--ghost-plum">
              Model Leaderboard
            </Link>
            <Link href="/analytics/economics" className="btn btn--pink">
              Run Economics
            </Link>
          </div>
        </div>
      </header>

      <WorkdayComparator rankings={models} />
      <MetricGuide rankings={models} />

      <section className="methodology-section" aria-labelledby="methodology-title">
        <div className="section-inner">
          <div className="methodology-head">
            <div>
              <h2 id="methodology-title" className="studio-h2">
                Zero-PII Methodology &amp; Privacy Boundary
              </h2>
              <p className="studio-sub">
                Enforced structurally at both the <code>HEAV3NS-MICRO</code> client projection layer
                and the MEOW/ACC ingest Privacy Firewall (which also blocks synthetic/test
                placeholders).
              </p>
            </div>
          </div>

          <ol className="principles-list">
            {privacyGuarantees.map((g) => (
              <li key={g.id}>
                <h3>{g.title}</h3>
                <p>{g.detail}</p>
                <p style={{ marginTop: 8 }}>
                  <code>{g.enforcement_layer}</code>
                </p>
              </li>
            ))}
          </ol>
        </div>
      </section>
    </main>
  );
}
