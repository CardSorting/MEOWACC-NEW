// [LAYER: UI]
'use client';

import Link from 'next/link';
import { useCuratedSchedule } from '../../rankings/useCuratedRankings';
import { RankingsShell } from './RankingsShell';
import { DeskAccess } from './DeskAccess';

export function RankingsDeskClient() {
  const {
    hasLiveData,
    usingPublishedSnapshot,
    activeTier,
    serverEnforced,
    deskKey,
    deskFeedback,
    watchlist,
    portfolios,
    schedule,
    syncing,
    setPreviewTier,
    applyDeskKey,
    removePortfolio,
    syncHeav3ns,
    reload,
  } = useCuratedSchedule();

  return (
    <main id="main">
      <RankingsShell
        current="desk"
        schemaId="meowacc.rankings.schedule/v1"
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
            <h1>Pro Desk Access &amp; Terminal Vault</h1>
            <p>
              Authenticate with a contributor or organization Desk Key to unlock intraday 24h/7d
              tapes, full 5-pillar attribution, Failure Waste Tax metering, and saved routing mixes.
            </p>
          </div>
          <div className="rk-subpage-hero__meta">
            <Link href="/auth/device" className="btn btn--ghost-plum">
              Bind HEAV3NS-MICRO Device
            </Link>
            <Link href="/ops" className="btn btn--pink">
              Org Intelligence Ops
            </Link>
          </div>
        </div>
      </header>

      <DeskAccess
        tier={activeTier}
        serverEnforced={serverEnforced}
        deskKey={deskKey}
        deskFeedback={deskFeedback}
        watchlist={watchlist}
        portfolios={portfolios}
        onTierPreviewChange={setPreviewTier}
        onApplyDeskKey={async (key) => {
          await applyDeskKey(key);
          await reload();
        }}
        onRemovePortfolio={removePortfolio}
      />
    </main>
  );
}
