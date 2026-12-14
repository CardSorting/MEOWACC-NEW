// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import { Icon } from '@/components/Icon';
import { useMarketData } from '@/rankings/useMarketData';
import { formatCompactTokens } from '@/rankings/tokenomics';
import { MarketOmnibox } from './MarketOmnibox';
import { MarketSubNav } from './MarketSubNav';

const GLOSSARY: Array<{ term: string; category: string; definition: string }> = [
  {
    term: 'Verified Token Cap (vTOK)',
    category: 'Valuation',
    definition:
      'Primary MEOW/ACC market cap metric: Raw Token Volume multiplied by Verified Ship Rate and Velocity Multiplier (0.5 + 0.5 × Velocity/100). Prevents failed or rolled-back token burn from inflating rankings.',
  },
  {
    term: 'Raw Token Volume',
    category: 'Valuation',
    definition:
      'Total unadjusted prompt plus completion tokens processed across observed HEAV3NS-MICRO turns before discounting failed runs or CAS rollbacks.',
  },
  {
    term: 'Cap Inversion Delta',
    category: 'Valuation',
    definition:
      'Difference between a model’s Raw Token Volume rank and its Verified Token Cap rank. Positive values identify disciplined high-ship models that outperform noisier token burners.',
  },
  {
    term: 'Zenith Velocity Score (0–100)',
    category: 'Scoring',
    definition:
      '5-pillar composite execution index: Verified Ship Rate (35 pts), KV-Cache Discipline (20 pts), Wall-Clock Responsiveness (20 pts), DAG Tool Parallelism (15 pts), and Low Friction Hygiene (10 pts).',
  },
  {
    term: 'KV-Cache Supply Reuse %',
    category: 'Supply',
    definition:
      'Share of total prompt tokens served from warm provider prefix cache rather than billed as fresh prompt tokens. Directly lowers marginal run cost and TTFT.',
  },
  {
    term: 'Prefix Stability Rate',
    category: 'Supply',
    definition:
      'Percentage of turns whose prompt prefix remained pinned or stable without busting the upstream KV cache.',
  },
  {
    term: 'Cross-Provider Arbitrage',
    category: 'Markets',
    definition:
      'Measured cost and latency spread when the exact same canonical model weight executes across multiple provider rails (for example OpenAI Metered vs OpenAI Codex Subscription Seat).',
  },
  {
    term: 'Exchange Trust & Velocity Score',
    category: 'Exchanges',
    definition:
      'Weighted execution score for each of the 65 Factory provider exchanges combining turn-weighted model velocity (94%) and active model liquidity bonus (6%).',
  },
  {
    term: 'Failure Waste Tax %',
    category: 'Economics',
    definition:
      'Percentage of metered USD spend consumed by turns that failed CI gates, errored out, or triggered CAS undo rollbacks.',
  },
  {
    term: 'Velocity Sentiment Index (0–100)',
    category: 'Indicators',
    definition:
      'Fleet-wide macro efficiency gauge analogous to CoinMarketCap’s Fear & Greed Index: Ship Reliability (45 pts) + KV-Cache Reuse (25 pts) + Speed (15 pts) + Low Friction (15 pts).',
  },
  {
    term: 'Cloud vs Local Season Index (0–100)',
    category: 'Indicators',
    definition:
      'Routing regime index analogous to the Altcoin Season Index: 0 indicates Frontier Cloud Metered dominance, 50 indicates Hybrid Routing, and 100 indicates Sovereign Local ($0) dominance.',
  },
  {
    term: 'MEOW Composite Index',
    category: 'Indicators',
    definition:
      'Verified-Token-Cap weighted average Zenith Velocity Score across all observed canonical models—MEOW/ACC’s flagship benchmark analogous to CMC100.',
  },
  {
    term: 'GLXB v2 / v3 Binary Shard',
    category: 'Proof of Telemetry',
    definition:
      'Deterministic FNV-1a partitioned JSONB container with winner-take-all zstd/deflate compression, IEEE CRC32 checksum, key interning, and decompression bomb guards.',
  },
  {
    term: 'Zero-PII Privacy Firewall',
    category: 'Proof of Telemetry',
    definition:
      'Ingest-time validation rejecting prompts, code snippets, file paths, emails, API keys, placeholder names, and mock test artifacts before any turn enters the ledger.',
  },
  {
    term: 'Exact Token Metering Rate',
    category: 'Proof of Telemetry',
    definition:
      'Fraction of turns whose prompt, cached, completion, and reasoning token counts came directly from authoritative provider usage payloads rather than heuristics.',
  },
  {
    term: 'Efficiency Leader vs Spend Trap',
    category: 'Economics',
    definition:
      'Efficiency Leaders sustain >=78% verified ship rates with disciplined token budgets; Spend Traps fall below 55% verified ship or exceed 30 friction events per 100 turns.',
  },
  {
    term: 'Harness Orchestration Time (Plumbing)',
    category: 'Harness Telemetry',
    definition:
      'Harness-controlled overhead per turn (dispatch, scheduling, context assembly, tool execution, CAS checkpointing) — strictly isolated from upstream provider inference latency and human approval wait.',
  },
  {
    term: 'Time to Dispatch',
    category: 'Harness Telemetry',
    definition:
      'Scheduling and routing efficiency: elapsed milliseconds from turn intake (or prior tool completion) until the outbound provider request leaves the harness.',
  },
  {
    term: 'Provider Response Latency (Water Heater)',
    category: 'Harness Telemetry',
    definition:
      'External upstream inference behavior across rounds (queue, prefill, streaming delivery, and 429/5xx backoff). TTFT is strictly scoped here as a context-stratified provider diagnostic rather than a headline harness metric.',
  },
  {
    term: 'Quality-Adjusted Throughput (QAT)',
    category: 'Harness Telemetry',
    definition:
      'Useful, runtime-verified work completed per active execution hour (Verified Ships/hr, Verified Lines/min, vTOK/s). Excludes failed runs, CAS rollbacks, failed CI gates, and idle human approval wait.',
  },
  {
    term: 'Controlled Plumbing Speedup (×)',
    category: 'Harness Telemetry',
    definition:
      'Weighted geometric mean of orchestration speedup against peer harnesses matched on identical (provider, model, prompt context bucket) cohorts — proving architectural harness gains without conflating upstream model speed.',
  },
];

export function MethodologyClient() {
  const { data, hasLiveData } = useMarketData('all');
  const [glossaryQuery, setGlossaryQuery] = useState('');

  const filteredGlossary = useMemo(() => {
    const q = glossaryQuery.trim().toLowerCase();
    if (!q) return GLOSSARY;
    return GLOSSARY.filter(
      (g) =>
        g.term.toLowerCase().includes(q) ||
        g.category.toLowerCase().includes(q) ||
        g.definition.toLowerCase().includes(q),
    );
  }, [glossaryQuery]);

  return (
    <main id="main" className="cmc-page">
      <div className="cmc-ribbon" role="region" aria-label="Methodology and Proof of Telemetry ribbon">
        <div className="cmc-ribbon__inner">
          <div className="cmc-ribbon__metrics">
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Schema:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--accent">meowacc.market/v1</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Source Telemetry:</span>
              <span className="cmc-ribbon__v">{data.schedule.source_telemetry_schema}</span>
            </span>
            <span className="cmc-ribbon__stat">
              <span className="cmc-ribbon__k">Audit Revision:</span>
              <span className="cmc-ribbon__v cmc-ribbon__v--up">
                Rev #{data.schedule.revision} · {data.global.total_turns.toLocaleString()} verified turns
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
              Zero-PII Verified
            </span>
          </div>
        </div>
      </div>

      <MarketSubNav
        active="methodology"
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
              <h1 className="cmc-head__title">Methodology, Proof of Telemetry &amp; Glossary</h1>
              <p className="cmc-head__lede">
                Open, auditable formulas behind MEOW/ACC&rsquo;s Verified Token Cap rankings,
                cryptographic <code>GLXB</code> shard verification, and the complete AI model
                tokenomics glossary.
              </p>
            </div>
            <div className="cmc-head__controls">
              <Link href="/snapshots" className="cmc-action-btn">
                Historical Snapshots
              </Link>
              <Link href="/widgets" className="cmc-action-btn cmc-action-btn--pink">
                Embed Live Widgets <Icon name="arrow-right" />
              </Link>
            </div>
          </div>
        </header>

        <div className="cmc-charts-grid">
          {/* Valuation & Scoring Formulas */}
          <section className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Verified Token Cap &amp; Scoring Equations</h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">Deterministic Rust Core</span>
            </div>
            <pre className="cmc-code-block">{`# 1. Verified Token Cap (vTOK)
vTOK = RawTokens × VerifiedShipRate × (0.5 + 0.5 × VelocityScore / 100)

# 2. Zenith Velocity Score (0..100)
Velocity = ShipRate(35) + KVCache(20) + Speed(20) + DAGParallel(15) + Hygiene(10)

# 3. Cap Inversion Delta
InversionDelta = Rank(RawTokenVolume) - Rank(VerifiedTokenCap)

# 4. Exchange Trust Score (65-Provider Factory)
ExchangeScore = TurnWeightedVelocity × 0.94 + min(ActiveModels / 5, 1) × 6.0

# 5. Plumbing vs. Water Heater Attribution (Disjoint Turn Waterfall)
Duration_E2E = Orchestration(Plumbing) + ProviderWait(External) + ApprovalWait(Human)
ActiveTime   = Duration_E2E - ApprovalWait
PlumbingScore = ShipRate(35) + KVCache(25) + PlumbingSpeed(25) + LowWaste(15)
QAT_ShipsHr  = VerifiedShippedTurns / sum(ActiveHours)
ControlledPlumbingSpeedup = exp(weighted_mean(ln(FleetOrch_p50 / HarnessOrch_p50)))`}</pre>
            <div className="cmc-plate__foot" style={{ marginTop: 8 }}>
              <span>
                Live Verified Cap <strong>{formatCompactTokens(data.global.total_verified_token_cap)} vTOK</strong>
              </span>
              <span>
                MEOW Composite <strong>{(data.global.meow_composite_index ?? 0).toFixed(1)}</strong>
              </span>
            </div>
          </section>

          {/* Proof of Telemetry (CMC Proof of Reserves Equivalent) */}
          <section className="cmc-plate">
            <div className="cmc-plate__head">
              <h2 className="cmc-plate__title">Proof of Telemetry (Cryptographic Audit)</h2>
              <span className="cmc-plate__badge cmc-plate__badge--up">GLXB v2/v3 Verified</span>
            </div>
            <p className="cmc-drawer__takehome">
              Every turn in the MEOW/ACC ledger passes a zero-PII privacy firewall, rejects
              synthetic placeholders and test artifacts, seals into IEEE CRC32-verified{' '}
              <code>GLXB</code> shards, and publishes a deterministic SHA-256 snapshot digest every
              15 minutes via Cloudflare Cron.
            </p>
            <div className="cmc-drawer__kv-grid">
              <div className="cmc-drawer__kv">
                <span>Published Revision</span>
                <strong>Rev #{data.schedule.revision}</strong>
              </div>
              <div className="cmc-drawer__kv">
                <span>Observed Real Turns</span>
                <strong>{data.global.total_turns.toLocaleString()}</strong>
              </div>
              <div className="cmc-drawer__kv">
                <span>Sealed GLXB Shards</span>
                <strong>{data.schedule.sealed_shards}</strong>
              </div>
              <div className="cmc-drawer__kv">
                <span>Cadence</span>
                <strong>Every {Math.round(data.schedule.cadence_seconds / 60)}m UTC</strong>
              </div>
            </div>
            <div className="cmc-drawer__links" style={{ marginTop: 8 }}>
              <Link href="/snapshots" className="cmc-drawer__link">
                <span>Inspect SHA-256 Revision History</span>
                <Icon name="arrow-right" />
              </Link>
              <Link href="/meow10" className="cmc-drawer__link">
                <span>Inspect MEOW-10 Benchmark Index</span>
                <Icon name="arrow-right" />
              </Link>
            </div>
          </section>

          {/* Searchable Tokenomics Glossary */}
          <section className="cmc-plate cmc-charts-grid__full">
            <div className="cmc-plate__head" style={{ marginBottom: 10 }}>
              <h2 className="cmc-plate__title">
                AI Model Tokenomics Glossary ({filteredGlossary.length} terms)
              </h2>
              <input
                type="search"
                value={glossaryQuery}
                onChange={(e) => setGlossaryQuery(e.target.value)}
                placeholder="Filter terms (e.g. vTOK, arbitrage, cache, GLXB)…"
                aria-label="Filter glossary terms"
                className="cmc-converter__input"
                style={{
                  width: 280,
                  textAlign: 'left',
                  padding: '6px 10px',
                  borderRadius: 8,
                  background: '#04060c',
                  border: '1px solid rgba(169, 185, 255, 0.22)',
                  fontSize: '0.8rem',
                }}
              />
            </div>

            <div
              style={{
                display: 'grid',
                gridTemplateColumns: 'repeat(auto-fit, minmax(300px, 1fr))',
                gap: 14,
              }}
            >
              {filteredGlossary.map((item) => (
                <div
                  key={item.term}
                  style={{
                    padding: '12px 14px',
                    borderRadius: 11,
                    background: 'rgba(4, 6, 12, 0.65)',
                    border: '1px solid rgba(169, 185, 255, 0.14)',
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 6,
                  }}
                >
                  <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
                    <strong style={{ color: '#ffffff', fontSize: '0.88rem' }}>{item.term}</strong>
                    <span className="cmc-tag">{item.category}</span>
                  </div>
                  <p style={{ margin: 0, fontSize: '0.8rem', lineHeight: 1.5, color: 'rgba(202, 214, 248, 0.84)' }}>
                    {item.definition}
                  </p>
                </div>
              ))}
            </div>
          </section>
        </div>
      </div>
    </main>
  );
}
