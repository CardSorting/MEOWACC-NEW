// [LAYER: UI]
'use client';

import { useEffect, useState } from 'react';
import Link from 'next/link';
import { Icon } from '@/components/Icon';
import { useTelemetryRankings } from '@/rankings/useTelemetryRankings';
import type { RankingLens, RankingWindow } from '@/rankings/types';
import { WaterfallRace } from './WaterfallRace';
import { RankingLedger } from './RankingLedger';
import { OrgCostAnalyzer } from './OrgCostAnalyzer';
import { VelocityChronicle } from './VelocityChronicle';
import { WorkdayComparator } from './WorkdayComparator';
import { MetricGuide } from './MetricGuide';
import { DeskAccess } from './DeskAccess';

const VALID_LENSES: RankingLens[] = [
  'zenith',
  'tokens',
  'ship_rate',
  'latency',
  'kv_cache',
  'friction',
  'efficiency',
];
const VALID_WINDOWS: RankingWindow[] = ['24h', '7d', '30d', 'all'];

export function RankingsPageClient() {
  const [lens, setLens] = useState<RankingLens>('zenith');
  const [windowVal, setWindowVal] = useState<RankingWindow>('all');
  const [hydratedUrl, setHydratedUrl] = useState(false);

  // Hydrate lens/window from shareable URL query params on mount.
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    const qLens = params.get('lens') as RankingLens | null;
    const qWin = params.get('window') as RankingWindow | null;
    if (qLens && VALID_LENSES.includes(qLens)) setLens(qLens);
    if (qWin && VALID_WINDOWS.includes(qWin)) setWindowVal(qWin);
    setHydratedUrl(true);
  }, []);

  // Keep URL query params cleanly synced for shareable views.
  useEffect(() => {
    if (!hydratedUrl || typeof window === 'undefined') return;
    const url = new URL(window.location.href);
    if (lens === 'zenith') url.searchParams.delete('lens');
    else url.searchParams.set('lens', lens);
    if (windowVal === 'all') url.searchParams.delete('window');
    else url.searchParams.set('window', windowVal);
    window.history.replaceState(null, '', `${url.pathname}${url.search}${url.hash}`);
  }, [lens, windowVal, hydratedUrl]);

  const {
    activeMode,
    activeTier,
    serverEnforced,
    hasLiveTurns,
    sseConnected,
    rankings,
    summary,
    championTurn,
    tokenMillTurn,
    trends,
    economics,
    watchlist,
    portfolios,
    deskKey,
    deskFeedback,
    replaying,
    feedback,
    setPreferredMode,
    setPreviewTier,
    applyDeskKey,
    toggleWatch,
    savePortfolio,
    removePortfolio,
    replayTurn,
  } = useTelemetryRankings(lens, windowVal);

  return (
    <main id="main">
      <section className="rankings-hero" aria-labelledby="rankings-title">
        <div className="rankings-hero__inner">
          <div className="rankings-hero__copy">
            <h1 id="rankings-title" className="rankings-hero__title">
              Token volume rewards <span className="rankings-hero__pink">thrashing.</span>
            </h1>
            <p className="rankings-hero__lede">
              A raw token leaderboard crowns a 9-round failing loop #1. MEOW/ACC ranks coding models
              by what actually ships: end-to-end turn speed, verified diffs, prompt-cache reuse, and
              low developer friction.
            </p>
            <div className="rankings-hero__actions">
              <a href="#ledger" className="btn btn--pink">
                Flip the leaderboard <Icon name="arrow-right" />
              </a>
              <a href="#economics" className="btn btn--ghost-plum">
                Org cost desk
              </a>
            </div>
            <p className="rankings-hero__provenance">
              <span
                className={`prov-dot ${activeMode === 'live' ? 'prov-dot--live' : 'prov-dot--lab'}`}
                aria-hidden="true"
              />
              {activeMode === 'live'
                ? `Live verified rankings (${summary.total_turns} turns observed${sseConnected ? ' · streaming' : ''}) · ${activeTier === 'pro_desk' ? 'Pro Desk' : 'Public Tape'}.`
                : `Lab Replay · Synthetic cohort (${activeTier === 'pro_desk' ? 'Pro Desk Preview' : 'Public Tape · Free'}).`}
            </p>
          </div>

          <WaterfallRace champion={championTurn} tokenMill={tokenMillTurn} mode={activeMode} />
        </div>
      </section>

      <RankingLedger
        rankings={rankings}
        lens={lens}
        window={windowVal}
        onLensChange={setLens}
        onWindowChange={setWindowVal}
        mode={activeMode}
        tier={activeTier}
        serverEnforced={serverEnforced}
        onTierPreviewChange={setPreviewTier}
      />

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

      <VelocityChronicle
        trends={trends}
        mode={activeMode}
        tier={activeTier}
        serverEnforced={serverEnforced}
        onTierPreviewChange={setPreviewTier}
      />

      <WorkdayComparator rankings={rankings} />

      <MetricGuide rankings={rankings} />

      <DeskAccess
        tier={activeTier}
        serverEnforced={serverEnforced}
        deskKey={deskKey}
        deskFeedback={deskFeedback}
        watchlist={watchlist}
        portfolios={portfolios}
        onTierPreviewChange={setPreviewTier}
        onApplyDeskKey={applyDeskKey}
        onRemovePortfolio={removePortfolio}
      />

      <section id="methodology" className="methodology-section" aria-labelledby="methodology-title">
        <div className="section-inner">
          <div className="methodology-head">
            <div>
              <h2 id="methodology-title" className="studio-h2">
                Why you can trust this board.
              </h2>
              <p className="studio-sub">
                A ranking is only worth coming back to when its rules are simple, its billing is
                honest, and it never touches your private code.
              </p>
            </div>
            {hasLiveTurns && (
              <div className="mode-switch" role="group" aria-label="Dataset mode">
                <button
                  type="button"
                  className={activeMode === 'live' ? 'is-active' : ''}
                  onClick={() => setPreferredMode('live')}
                >
                  Live ({summary.total_turns})
                </button>
                <button
                  type="button"
                  className={activeMode === 'lab-replay' ? 'is-active' : ''}
                  onClick={() => setPreferredMode('lab-replay')}
                >
                  Lab Replay
                </button>
              </div>
            )}
          </div>

          <ol className="principles-list">
            <li>
              <h3>Zero source code. Zero prompts.</h3>
              <p>
                Only aggregate turn timings, token counts, diff line counts, and pass/fail outcomes
                are measured. File paths, prompts, commands, and secrets are never collected.
              </p>
            </li>
            <li>
              <h3>Honest cost accounting.</h3>
              <p>
                Metered API spend, local zero-cost models, subscriptions, and unpriced models are
                tracked separately—so a subscription or unknown model is never mislabelled as{' '}
                <code>$0.00</code>.
              </p>
            </li>
            <li>
              <h3>Confidence-weighted ranks.</h3>
              <p>
                Small samples are shrunk toward neutral until enough verified turns accumulate,
                preventing a single lucky run from outranking a proven workhorse.
              </p>
            </li>
          </ol>

          <div className="replay-strip">
            <div className="replay-strip__copy">
              <strong>Try it on a live sample:</strong> Inject a verified 2.4s turn or a 9-round
              failing loop to watch the board recalculate in real time.
            </div>
            <div className="replay-strip__actions">
              <button
                type="button"
                className="btn btn--pink replay-btn"
                disabled={replaying}
                onClick={() => void replayTurn('verified')}
              >
                <Icon name="activity" size={16} />
                <span>Add verified turn</span>
              </button>
              <button
                type="button"
                className="btn btn--ghost-plum replay-btn"
                disabled={replaying}
                onClick={() => void replayTurn('token_mill')}
              >
                <Icon name="flip" size={16} />
                <span>Add token-mill turn</span>
              </button>
            </div>
          </div>

          {feedback && (
            <p className={`replay-feedback replay-feedback--${feedback.tone}`} role="status">
              {feedback.message}
            </p>
          )}
        </div>
      </section>

      <section className="rankings-close" aria-label="Try HEAV3NS-CODE">
        <div className="section-inner">
          <div className="provenance">
            <div>
              <h2 className="provenance__title">Built for developers who care what ships.</h2>
              <p>
                Explore <strong>MA-001 · HEAV3NS-CODE</strong>—our native macOS workspace with
                inline approvals, automatic checkpoints, and verifiable builds.
              </p>
            </div>
            <div className="rankings-close__actions">
              <Link href="/code" className="btn btn--pink">
                Explore MA-001 <Icon name="arrow-right" />
              </Link>
              <Link href="/" className="btn btn--ghost-plum">
                Back to Studio
              </Link>
            </div>
          </div>
        </div>
      </section>
    </main>
  );
}
