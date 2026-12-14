// [LAYER: UI]
'use client';

import { useEffect } from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { Icon } from '@/components/Icon';
import { useCuratedOverview } from '@/rankings/useCuratedRankings';
import { RankingsShell } from './RankingsShell';
import { WaterfallRace } from './WaterfallRace';
import { MarketShareBoard } from './MarketShareBoard';
import { formatTokenCount } from './TokenCompositionBar';

const LEGACY_HASH_ROUTES: Record<string, string> = {
  '#economics': '/analytics/economics',
  '#ledger': '/analytics/models',
  '#chronicle': '/analytics/drift',
  '#desk-access': '/analytics/desk',
  '#methodology': '/analytics/compare',
};

function fmtSec(ms: number): string {
  return ms >= 1000 ? `${(ms / 1000).toFixed(1)}s` : `${ms}ms`;
}

export function RankingsPageClient() {
  const router = useRouter();

  // Preserve backward compatibility for legacy bookmarks like https://meowacc.com/rankings#economics
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const target = LEGACY_HASH_ROUTES[window.location.hash.toLowerCase()];
    if (target) {
      router.replace(target);
    }
  }, [router]);

  const {
    hasLiveData,
    usingPublishedSnapshot,
    activeTier,
    serverEnforced,
    data,
    schedule,
    routeCounts,
    syncing,
    feedback,
    setPreviewTier,
    syncHeav3ns,
    reload,
  } = useCuratedOverview();

  const champion = data.champion_turn;
  const tokenMill = data.token_mill_turn;
  const raceMode = hasLiveData ? 'live' : 'lab-replay';
  const pulse = data.fleet_pulse;

  return (
    <main id="main">
      <RankingsShell
        current="overview"
        schemaId="meowacc.rankings.overview/v1"
        schedule={schedule}
        usingPublishedSnapshot={usingPublishedSnapshot}
        hasLiveData={hasLiveData}
        tier={activeTier}
        serverEnforced={serverEnforced}
        routeCounts={routeCounts}
        syncing={syncing}
        onTierPreviewChange={setPreviewTier}
        onSyncHeav3ns={() => void syncHeav3ns(reload)}
        onRefreshNow={() => void reload()}
      />

      <section className="rankings-hero" aria-labelledby="rankings-title">
        <div className="rankings-hero__inner">
          <div className="rankings-hero__copy">
            <h1 id="rankings-title" className="rankings-hero__title">
              Token volume rewards <span className="rankings-hero__pink">thrashing.</span>
            </h1>
            <p className="rankings-hero__lede">
              A raw token leaderboard rewards loops that burn tokens without shipping. MEOW/ACC
              curates real <code>HEAV3NS-MICRO</code> turn telemetry on a scheduled cadence—ranking
              real models by verified diffs, wall-clock speed, prompt-cache reuse, and true shipped
              cost.
            </p>
            <div className="rankings-hero__actions">
              <Link href="/" className="btn btn--pink">
                Tokenomics Market Cap <Icon name="arrow-right" />
              </Link>
              <Link href="/analytics/models" className="btn btn--ghost-plum">
                Model Velocity Ledger
              </Link>
              <Link href="/analytics/economics" className="btn btn--ghost-plum">
                Run Economics
              </Link>
            </div>
            <p className="rankings-hero__provenance">
              <span
                className={`prov-dot ${hasLiveData ? 'prov-dot--live' : 'prov-dot--lab'}`}
                aria-hidden="true"
              />
              {hasLiveData
                ? `Live Scheduled Index · Rev #${schedule.revision} · ${schedule.observed_turns.toLocaleString()} real HEAV3NS-MICRO turns.`
                : `HEAV3NS-MICRO GLXB v2 Shards · Rev #${schedule.revision} · ${schedule.observed_turns.toLocaleString()} real turns across ${schedule.observed_models} models.`}
            </p>
            {feedback && (
              <p className={`replay-feedback replay-feedback--${feedback.tone}`} role="status">
                {feedback.message}
              </p>
            )}
          </div>

          {champion && tokenMill && (
            <WaterfallRace champion={champion} tokenMill={tokenMill} mode={raceMode} />
          )}
        </div>
      </section>

      {data.market_share && <MarketShareBoard marketShare={data.market_share} />}

      <section className="rk-pulse-section" aria-labelledby="rk-directory-title">
        <div className="section-inner">
          <dl className="rk-pulse-strip" aria-label="Fleet 6-pillar pulse">
            <div className="rk-pulse-cell">
              <dt>Verified Ship Rate</dt>
              <dd>{Math.round(pulse.verified_ship_rate * 100)}%</dd>
              <span>
                {pulse.completed_turns.toLocaleString()} / {pulse.total_turns.toLocaleString()} turns
                shipped
              </span>
            </div>
            <div className="rk-pulse-cell">
              <dt>Median Turn / p95</dt>
              <dd>{fmtSec(pulse.median_turn_ms)}</dd>
              <span>{fmtSec(pulse.p95_turn_ms)} p95 across real receipts</span>
            </div>
            <div className="rk-pulse-cell">
              <dt>Token Usage &amp; Cache</dt>
              <dd>
                {formatTokenCount(
                  (pulse.total_prompt_tokens ?? 0) + (pulse.total_completion_tokens ?? 0),
                )}{' '}
                tok
              </dd>
              <span>
                {Math.round(pulse.kv_cache_hit_rate * 100)}% cached (
                {formatTokenCount(pulse.total_cached_prompt_tokens ?? 0)} saved) ·{' '}
                {Math.round((pulse.exact_token_metering_rate ?? 0) * 100)}% exact
              </span>
            </div>
            <div className="rk-pulse-cell">
              <dt>Verified Diff Volume</dt>
              <dd>{pulse.total_verified_lines_changed.toLocaleString()} lines</dd>
              <span>{Math.round(pulse.sandboxed_command_rate * 100)}% sandboxed commands</span>
            </div>
          </dl>

          <div className="methodology-head" style={{ marginBottom: 20 }}>
            <div>
              <h2 id="rk-directory-title" className="studio-h2">
                Six curated rankings views. Real HEAV3NS-MICRO telemetry.
              </h2>
              <p className="studio-sub">
                Each surface owns a dedicated route and versioned schema derived from real{' '}
                <code>heav3ns.telemetry/v2</code> receipts and refreshed automatically every{' '}
                <code>{Math.max(1, Math.round(schedule.cadence_seconds / 60))}m</code>.
              </p>
            </div>
          </div>

          <div className="rk-directory-list">
            <Link href="/analytics/models" className="rk-dir-link">
              <div>
                <div className="rk-dir-link__top">
                  <h3>Model Velocity Leaderboard</h3>
                  <code className="rk-dir-link__schema">meowacc.rankings.models/v1</code>
                </div>
                <p>
                  Flip between Verified Velocity, Trending Now, and Raw Token Volume across real
                  providers and coding workflow categories.
                </p>
              </div>
              <div className="rk-dir-link__foot">
                <span>Inspect rankings →</span>
                <span className="rk-dir-link__stat">
                  {routeCounts.tracked_models} real models
                </span>
              </div>
            </Link>

            <Link href="/analytics/economics" className="rk-dir-link">
              <div>
                <div className="rk-dir-link__top">
                  <h3>Run Economics &amp; Failure Waste Tax</h3>
                  <code className="rk-dir-link__schema">meowacc.rankings.economics/v1</code>
                </div>
                <p>
                  Plot the Cost vs. Velocity Efficient Frontier, audit honest billing splits
                  (metered vs. local zero-cost vs. subscription), and simulate blended org routing.
                </p>
              </div>
              <div className="rk-dir-link__foot">
                <span>Open economics desk →</span>
                <span className="rk-dir-link__stat">
                  {routeCounts.efficiency_leaders} leaders · {routeCounts.spend_traps} traps
                </span>
              </div>
            </Link>

            <Link href="/analytics/telemetry" className="rk-dir-link">
              <div>
                <div className="rk-dir-link__top">
                  <h3>HEAV3NS-MICRO Runtime &amp; DAG Telemetry</h3>
                  <code className="rk-dir-link__schema">meowacc.rankings.telemetry/v1</code>
                </div>
                <p>
                  Observe live latency waterfalls (LLM wait, tool exec, CAS checkpoints), MEOW DAG
                  parallelism, approval posture mix, CAS safety, and GLXB v3 codec health.
                </p>
              </div>
              <div className="rk-dir-link__foot">
                <span>Inspect runtime signals →</span>
                <span className="rk-dir-link__stat">
                  {schedule.observed_turns.toLocaleString()} turns
                </span>
              </div>
            </Link>

            <Link href="/analytics/drift" className="rk-dir-link">
              <div>
                <div className="rk-dir-link__top">
                  <h3>Drift Watch &amp; Regression Chronicle</h3>
                  <code className="rk-dir-link__schema">meowacc.rankings.drift/v1</code>
                </div>
                <p>
                  Track multi-period velocity vs. token divergence, catch overnight cache cliffs and
                  p50 latency regressions, and audit every scheduled publication revision.
                </p>
              </div>
              <div className="rk-dir-link__foot">
                <span>Inspect drift alerts →</span>
                <span className="rk-dir-link__stat">{routeCounts.active_alerts} active alerts</span>
              </div>
            </Link>

            <Link href="/analytics/compare" className="rk-dir-link">
              <div>
                <div className="rk-dir-link__top">
                  <h3>Workday Translator &amp; Methodology Lab</h3>
                  <code className="rk-dir-link__schema">meowacc.rankings.compare/v1</code>
                </div>
                <p>
                  Compare any two real models across a 40-turn workday, stress-test prompt-cache
                  cost cliffs, re-weight our scoring formula, and verify the Zero-PII boundary.
                </p>
              </div>
              <div className="rk-dir-link__foot">
                <span>Open comparison lab →</span>
                <span className="rk-dir-link__stat">40-turn workday model</span>
              </div>
            </Link>

            <Link href="/analytics/desk" className="rk-dir-link">
              <div>
                <div className="rk-dir-link__top">
                  <h3>Pro Desk Access &amp; Terminal Vault</h3>
                  <code className="rk-dir-link__schema">meowacc.rankings.schedule/v1</code>
                </div>
                <p>
                  Verify a contributor or org Desk Key, review your pinned model watchlist and saved
                  org routing scenarios, and inspect the Give-to-Get telemetry schedule.
                </p>
              </div>
              <div className="rk-dir-link__foot">
                <span>Manage desk access →</span>
                <span className="rk-dir-link__stat">
                  {activeTier === 'pro_desk' ? 'Pro Desk Active' : 'Public Tape'}
                </span>
              </div>
            </Link>
          </div>
        </div>
      </section>

      <section className="rankings-close" aria-label="Connect MEOWACC">
        <div className="section-inner">
          <div className="provenance">
            <div>
              <h2 className="provenance__title">Built for developers who care what ships.</h2>
              <p>
                Stream zero-PII structural turn telemetry from <strong>MEOWACC</strong> or any
                MCP-compatible coding harness to benchmark real ship rates, KV-cache reuse, and
                verified engineering economics.
              </p>
            </div>
            <div className="rankings-close__actions">
              <Link href="/harnesses" className="btn btn--pink">
                Explore Coding Harnesses <Icon name="arrow-right" />
              </Link>
              <Link href="/ops" className="btn btn--ghost-plum">
                Org Intelligence Ops
              </Link>
            </div>
          </div>
        </div>
      </section>
    </main>
  );
}
