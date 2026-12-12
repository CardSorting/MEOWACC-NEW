// [LAYER: UI]
'use client';

import Link from 'next/link';
import { Icon } from '@/components/Icon';
import { useCuratedEconomics } from '@/rankings/useCuratedRankings';
import { RankingsShell } from './RankingsShell';
import { OrgCostAnalyzer } from './OrgCostAnalyzer';

function fmtUsd(val: number | null): string {
  if (val == null) return 'Pro Desk';
  return `$${val.toFixed(2)}`;
}

export function RankingsEconomicsClient() {
  const {
    hasLiveData,
    usingPublishedSnapshot,
    activeTier,
    isProDesk,
    serverEnforced,
    economics,
    fleetEconomics,
    watchlist,
    portfolios,
    schedule,
    syncing,
    setPreviewTier,
    toggleWatch,
    savePortfolio,
    syncHeav3ns,
    reload,
  } = useCuratedEconomics();

  const totalTurns = Math.max(fleetEconomics.total_turns, 1);
  const meteredPct = (fleetEconomics.metered_turns / totalTurns) * 100;
  const localPct = (fleetEconomics.local_no_bill_turns / totalTurns) * 100;
  const subPct = (fleetEconomics.subscription_turns / totalTurns) * 100;
  const unkPct = (fleetEconomics.unknown_billing_turns / totalTurns) * 100;

  return (
    <main id="main">
      <RankingsShell
        current="economics"
        schemaId="meowacc.rankings.economics/v1"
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
            <h1>Run Economics &amp; Failure Waste Tax</h1>
            <p>
              Evaluate real <code>HEAV3NS-MICRO</code> models by true cost per verified shipped
              outcome—never list price per million tokens. Honest billing separates metered API
              spend, local zero-cost runs, subscriptions, and unpriced models.
            </p>
          </div>
          <div className="rk-subpage-hero__meta">
            <Link href="/ops/budgets" className="btn btn--ghost-plum">
              Org FinOps Budgets
            </Link>
            <Link href="/analytics/models" className="btn btn--pink">
              Model Leaderboard <Icon name="arrow-right" />
            </Link>
          </div>
        </div>
      </header>

      <section className="rk-econ-summary-band" aria-label="Fleet billing and waste summary">
        <div className="section-inner">
          <dl className="rk-pulse-strip">
            <div className="rk-pulse-cell">
              <dt>Blended Verified Ship Rate</dt>
              <dd>{Math.round(fleetEconomics.blended_verified_ship_rate * 100)}%</dd>
              <span>
                {fleetEconomics.efficiency_leaders_count} efficiency leaders ·{' '}
                {fleetEconomics.spend_traps_count} spend traps
              </span>
            </div>
            <div className="rk-pulse-cell">
              <dt>Observed Metered Spend</dt>
              <dd>{isProDesk ? fmtUsd(fleetEconomics.total_metered_usd) : 'Pro Desk'}</dd>
              <span>{fleetEconomics.metered_turns.toLocaleString()} metered turns tracked</span>
            </div>
            <div className="rk-pulse-cell">
              <dt>Estimated Failure Waste Tax</dt>
              <dd>
                {isProDesk ? fmtUsd(fleetEconomics.estimated_failure_waste_usd) : 'Pro Desk'}
              </dd>
              <span>Spend burned on failed or cancelled turns</span>
            </div>
            <div className="rk-pulse-cell">
              <dt>Subscription &amp; Local Share</dt>
              <dd>{Math.round(localPct + subPct)}%</dd>
              <span>
                {fleetEconomics.local_no_bill_turns.toLocaleString()} local ·{' '}
                {fleetEconomics.subscription_turns.toLocaleString()} subscription
              </span>
            </div>
          </dl>

          <div className="rk-pulse-cell" style={{ marginBottom: 4 }}>
            <dt>Honest Billing Mix ({fleetEconomics.total_turns.toLocaleString()} real turns)</dt>
            <div
              className="rk-billing-mix-bar"
              role="img"
              aria-label={`Billing mix: ${Math.round(meteredPct)}% metered, ${Math.round(localPct)}% local, ${Math.round(subPct)}% subscription, ${Math.round(unkPct)}% unknown`}
            >
              <span className="rk-mix-metered" style={{ width: `${meteredPct}%` }} />
              <span className="rk-mix-local" style={{ width: `${localPct}%` }} />
              <span className="rk-mix-sub" style={{ width: `${subPct}%` }} />
              <span className="rk-mix-unknown" style={{ width: `${unkPct}%` }} />
            </div>
            <div className="rk-billing-legend">
              <span>
                Metered: <code>{fleetEconomics.metered_turns.toLocaleString()}</code> (
                {Math.round(meteredPct)}%)
              </span>
              <span>
                Local ($0.0000): <code>{fleetEconomics.local_no_bill_turns.toLocaleString()}</code>{' '}
                ({Math.round(localPct)}%)
              </span>
              <span>
                Subscription: <code>{fleetEconomics.subscription_turns.toLocaleString()}</code> (
                {Math.round(subPct)}%)
              </span>
              <span>
                Unpriced / Unknown: <code>{fleetEconomics.unknown_billing_turns}</code> (
                {Math.round(unkPct)}%)
              </span>
            </div>
          </div>
        </div>
      </section>

      <OrgCostAnalyzer
        economics={economics}
        tier={activeTier}
        serverEnforced={serverEnforced}
        watchlist={watchlist}
        portfolios={portfolios}
        onToggleWatch={toggleWatch}
        onSavePortfolio={savePortfolio}
        onTierPreviewChange={setPreviewTier}
      />
    </main>
  );
}
