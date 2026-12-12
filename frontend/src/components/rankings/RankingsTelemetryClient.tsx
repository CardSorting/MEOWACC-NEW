// [LAYER: UI]
'use client';

import Link from 'next/link';
import { Icon } from '@/components/Icon';
import { useCuratedTelemetry } from '@/rankings/useCuratedRankings';
import { RankingsShell } from './RankingsShell';
import { TokenCompositionBar } from './TokenCompositionBar';

function fmtMs(ms: number): string {
  return ms >= 1000 ? `${(ms / 1000).toFixed(2)}s` : `${Math.round(ms)}ms`;
}

function fmtBytes(bytes: number): string {
  if (bytes >= 1_048_576) return `${(bytes / 1_048_576).toFixed(2)} MiB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${bytes} B`;
}

export function RankingsTelemetryClient() {
  const {
    hasLiveData,
    usingPublishedSnapshot,
    activeTier,
    data,
    schedule,
    replaying,
    publishing,
    syncing,
    feedback,
    setPreviewTier,
    replayTurn,
    syncHeav3ns,
    triggerPublish,
    reload,
  } = useCuratedTelemetry();

  const { execution, dag, ergonomics, safety, storage, token_breakdown, sync_diagnostics } = data;
  const syncDiag = sync_diagnostics ?? schedule.sync_diagnostics ?? null;
  const fleetPrompt = token_breakdown
    ? token_breakdown.fresh_prompt_tokens + token_breakdown.cached_prompt_tokens
    : 0;
  const fleetCached = token_breakdown?.cached_prompt_tokens ?? 0;
  const fleetComp = token_breakdown?.completion_tokens ?? 0;
  const fleetReas = token_breakdown?.reasoning_tokens ?? 0;
  const latencyRows = [
    { label: 'End-to-End Turn', p: execution.turn_latency },
    { label: 'Time to First Token (TTFT)', p: execution.ttft_latency },
    { label: 'LLM Provider Wait', p: execution.llm_wait_latency },
    { label: 'Local Tool Execution', p: execution.tool_exec_latency },
    { label: 'CAS Checkpoint Snapshot', p: execution.cas_latency },
  ];

  return (
    <main id="main">
      <RankingsShell
        current="telemetry"
        schemaId="meowacc.rankings.telemetry/v1"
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
            <h1>HEAV3NS-MICRO Runtime &amp; DAG Telemetry</h1>
            <p>
              Direct 6-pillar observability over zero-PII <code>heav3ns.telemetry/v2</code>{' '}
              envelopes projected from real <code>HEAV3NS-MICRO</code> turn receipts: HDR latency
              waterfalls, MEOW DAG tool concurrency, ergonomics, CAS safety, and GLXB v3 codec
              health.
            </p>
          </div>
          <div className="rk-subpage-hero__meta">
            <Link href="/analytics/drift" className="btn btn--ghost-plum">
              Drift Chronicle
            </Link>
            <button
              type="button"
              className="btn btn--pink"
              disabled={publishing}
              onClick={() => void triggerPublish(reload)}
            >
              {publishing ? 'Publishing…' : 'Publish Scheduled Snapshot'}
            </button>
          </div>
        </div>
      </header>

      <section className="rk-tel-section" aria-label="Six-pillar runtime telemetry">
        <div className="section-inner">
          <div className="ink-plate rk-token-plate">
            <div className="rk-token-plate__head">
              <div>
                <h2 className="econ-plate__title">
                  Pillar 3 · Fleet Token Usage &amp; KV Prompt Cache Dissection
                </h2>
                <p className="econ-plate__sub">
                  Exact token composition across authentic <code>HEAV3NS-MICRO</code> turns —
                  separating discounted cached prompt reads from full-price fresh input and
                  completion output tokens.
                </p>
              </div>
              {syncDiag && (
                <div className="rk-sync-pill" title="Latest incremental HEAV3NS-MICRO sync run">
                  <span>{syncDiag.incremental_mode ? 'Incremental cursor' : 'Full sync'}</span>
                  <code>{syncDiag.sync_duration_ms}ms</code>
                </div>
              )}
            </div>

            <TokenCompositionBar
              promptTokens={fleetPrompt}
              cachedPromptTokens={fleetCached}
              completionTokens={fleetComp}
              reasoningTokens={fleetReas}
              turns={execution.total_turns}
              tokensPerVerifiedShip={token_breakdown?.tokens_per_verified_ship ?? null}
              exactMeteringRate={token_breakdown?.exact_metering_rate}
              tone="dark"
            />

            {syncDiag && (
              <dl className="rk-sync-diag-grid" aria-label="HEAV3NS-MICRO sync pipeline diagnostics">
                <div>
                  <dt>Workspace Files</dt>
                  <dd>
                    {syncDiag.receipt_files_scanned.toLocaleString()} scanned ·{' '}
                    {syncDiag.files_unchanged_skipped.toLocaleString()} cached
                  </dd>
                </div>
                <div>
                  <dt>Receipts Parsed</dt>
                  <dd>{syncDiag.receipts_parsed.toLocaleString()}</dd>
                </div>
                <div>
                  <dt>Test Artifacts Filtered</dt>
                  <dd>{syncDiag.skipped_test_artifacts.toLocaleString()}</dd>
                </div>
                <div>
                  <dt>Placeholders Blocked</dt>
                  <dd>{syncDiag.skipped_placeholders.toLocaleString()}</dd>
                </div>
                <div>
                  <dt>GLXB Shards &amp; Coalesced</dt>
                  <dd>
                    {syncDiag.spool_events_ingested.toLocaleString()} frames ·{' '}
                    {(syncDiag.glxb_shards_verified ?? 0).toLocaleString()} SHA-256 ok
                    {(syncDiag.canonical_dedup_coalesced ?? 0) > 0
                      ? ` · ${syncDiag.canonical_dedup_coalesced} merged`
                      : ''}
                  </dd>
                </div>
              </dl>
            )}
          </div>

          <div className="rk-tel-grid" style={{ marginTop: 20 }}>
            <div className="ink-plate">
              <h2 className="econ-plate__title">Pillar 1 · HDR Latency Waterfall</h2>
              <p className="econ-plate__sub">
                Fixed-memory log-linear HdrHistogram percentiles across{' '}
                <code>{execution.total_turns.toLocaleString()}</code> real HEAV3NS-MICRO turns (
                <code>{execution.completed_turns.toLocaleString()}</code> completed ·{' '}
                <code>{execution.cancelled_turns.toLocaleString()}</code> cancelled ·{' '}
                <code>{execution.failed_turns.toLocaleString()}</code> failed).
              </p>
              <div style={{ overflowX: 'auto', marginTop: 14 }}>
                <table className="rk-tel-table">
                  <thead>
                    <tr>
                      <th scope="col">Stage</th>
                      <th scope="col" className="num">p50</th>
                      <th scope="col" className="num">p90</th>
                      <th scope="col" className="num">p95</th>
                      <th scope="col" className="num">p99</th>
                      <th scope="col" className="num">Mean</th>
                    </tr>
                  </thead>
                  <tbody>
                    {latencyRows.map((row) => (
                      <tr key={row.label}>
                        <td>{row.label}</td>
                        <td className="num">{fmtMs(row.p.p50_ms)}</td>
                        <td className="num">{fmtMs(row.p.p90_ms)}</td>
                        <td className="num">{fmtMs(row.p.p95_ms)}</td>
                        <td className="num">{fmtMs(row.p.p99_ms)}</td>
                        <td className="num">{fmtMs(row.p.mean_ms)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>

              <h2 className="econ-plate__title" style={{ marginTop: 26 }}>
                Pillar 2 · MEOW DAG Concurrency &amp; Tool Matrix
              </h2>
              <p className="econ-plate__sub">
                <code>{dag.total_tools_run.toLocaleString()}</code> total tool calls ·{' '}
                <code>{dag.avg_max_parallel_tools.toFixed(1)}×</code> avg max fan-out ·{' '}
                <code>{dag.total_coalesced_reads.toLocaleString()}</code> coalesced reads ·{' '}
                <code>{dag.total_retries.toLocaleString()}</code> retries.
              </p>
              <div style={{ overflowX: 'auto', marginTop: 14 }}>
                <table className="rk-tel-table">
                  <thead>
                    <tr>
                      <th scope="col">Canonical Tool</th>
                      <th scope="col" className="num">Calls</th>
                      <th scope="col" className="num">Success</th>
                      <th scope="col" className="num">Denied</th>
                      <th scope="col" className="num">Mean</th>
                      <th scope="col" className="num">Max</th>
                    </tr>
                  </thead>
                  <tbody>
                    {dag.tool_matrix.length === 0 ? (
                      <tr>
                        <td colSpan={6} style={{ color: 'var(--mist)' }}>
                          Per-tool breakdown populates automatically from live TelemetryShipper
                          streams (receipts.jsonl tracks aggregate toolsRun count:{' '}
                          {dag.total_tools_run.toLocaleString()}).
                        </td>
                      </tr>
                    ) : (
                      dag.tool_matrix.map((t) => (
                        <tr key={t.name}>
                          <td>
                            <code>{t.name}</code>
                          </td>
                          <td className="num">{t.calls.toLocaleString()}</td>
                          <td className="num">{Math.round(t.success_rate * 100)}%</td>
                          <td className="num">{t.denied}</td>
                          <td className="num">{fmtMs(t.mean_duration_ms)}</td>
                          <td className="num">{fmtMs(t.max_duration_ms)}</td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>

            <div style={{ display: 'flex', flexDirection: 'column', gap: 20 }}>
              <div className="ink-plate">
                <h2 className="econ-plate__title">Pillars 4 &amp; 5 · Ergonomics &amp; Safety</h2>
                <p className="econ-plate__sub">
                  Roundtrip reduction, approval posture mix, and CAS transactional verification.
                </p>
                <dl className="rk-tel-kpis">
                  <div className="rk-tel-kpi">
                    <dt>Roundtrip Cache Hit</dt>
                    <dd>{Math.round(ergonomics.roundtrip_cache_hit_rate * 100)}%</dd>
                    <span>
                      {ergonomics.total_subprocesses_avoided.toLocaleString()} subprocesses avoided
                    </span>
                  </div>
                  <div className="rk-tel-kpi">
                    <dt>Approvals Granted</dt>
                    <dd>
                      {ergonomics.approval_grant_rate != null
                        ? `${Math.round(ergonomics.approval_grant_rate * 100)}%`
                        : '—'}
                    </dd>
                    <span>
                      {ergonomics.approvals_requested.toLocaleString()} requested ·{' '}
                      {ergonomics.approvals_denied} denied
                    </span>
                  </div>
                  <div className="rk-tel-kpi">
                    <dt>Sandboxed Commands</dt>
                    <dd>{Math.round(safety.sandboxed_command_rate * 100)}%</dd>
                    <span>
                      CI gate:{' '}
                      {safety.ci_gate_pass_rate != null
                        ? `${Math.round(safety.ci_gate_pass_rate * 100)}% pass`
                        : 'n/a'}
                    </span>
                  </div>
                  <div className="rk-tel-kpi">
                    <dt>Verified Diff Volume</dt>
                    <dd>{safety.total_verified_lines_changed.toLocaleString()}</dd>
                    <span>
                      {safety.total_verified_files_changed.toLocaleString()} files ·{' '}
                      {(safety.cas_rollback_rate * 100).toFixed(1)}% rollback
                    </span>
                  </div>
                </dl>
                <p className="drawer-footnote" style={{ marginTop: 14 }}>
                  Postures: Ask <code>{ergonomics.posture_breakdown.ask}</code> · Accept Edits{' '}
                  <code>{ergonomics.posture_breakdown.accept_edits}</code> · Auto{' '}
                  <code>{ergonomics.posture_breakdown.auto}</code>
                </p>
              </div>

              <div className="ink-plate">
                <h2 className="econ-plate__title">Pillar 6 · GLXB Storage &amp; D1 WAL Ledger</h2>
                <p className="econ-plate__sub">
                  Compressed GLXB v2/v3 shards in R2 paired with generational WAL durability,
                  monotonic <code>state_version</code> guards, and async Cloudflare D1 mirroring.
                </p>
                <dl className="rk-tel-kpis">
                  <div className="rk-tel-kpi">
                    <dt>GLXB Compression</dt>
                    <dd>{storage.compression_ratio.toFixed(2)}×</dd>
                    <span>
                      {fmtBytes(storage.sealed_compressed_bytes)} /{' '}
                      {fmtBytes(storage.sealed_raw_bytes)}
                    </span>
                  </div>
                  <div className="rk-tel-kpi">
                    <dt>Sealed / Hot Events</dt>
                    <dd>{storage.sealed_total_records.toLocaleString()}</dd>
                    <span>
                      {storage.sealed_shard_count} shards · {storage.hot_buffered_events} hot
                    </span>
                  </div>
                  <div className="rk-tel-kpi">
                    <dt>R2 LRU Cache</dt>
                    <dd>
                      {storage.r2_cache_hits + storage.r2_cache_misses > 0
                        ? `${Math.round((storage.r2_cache_hits / (storage.r2_cache_hits + storage.r2_cache_misses)) * 100)}%`
                        : '100%'}
                    </dd>
                    <span>
                      {storage.r2_cache_entries} entries · {fmtBytes(storage.r2_cache_bytes)}
                    </span>
                  </div>
                  <div className="rk-tel-kpi">
                    <dt>D1 WAL &amp; Mirror</dt>
                    <dd>
                      {storage.d1_persistence
                        ? `v${storage.d1_persistence.state_version} · gen ${storage.d1_persistence.active_generation}`
                        : `Rev #${schedule.revision}`}
                    </dd>
                    <span>
                      {storage.d1_persistence
                        ? `${storage.d1_persistence.durability_mode} · lag ${storage.d1_persistence.d1_mirror_lag} · ${storage.d1_persistence.mirror_recovery_status}`
                        : schedule.cron_expression}
                    </span>
                  </div>
                </dl>
              </div>
            </div>
          </div>

          <div className="replay-strip" style={{ marginTop: 28 }}>
            <div className="replay-strip__copy">
              <strong>Live Telemetry Controls:</strong> Sync fresh receipts from{' '}
              <code>HEAV3NS-MICRO</code> workspaces, verify live ingest, or test the HTTP 422
              Privacy Firewall against a simulated PII leak.
            </div>
            <div className="replay-strip__actions">
              <button
                type="button"
                className="btn btn--pink replay-btn"
                disabled={syncing}
                onClick={() => void syncHeav3ns(reload)}
              >
                <Icon name="activity" size={16} />
                <span>{syncing ? 'Syncing…' : 'Sync HEAV3NS-MICRO Receipts'}</span>
              </button>
              <button
                type="button"
                className="btn btn--ghost-plum replay-btn"
                disabled={replaying}
                onClick={() => void replayTurn('privacy_test', reload)}
              >
                <Icon name="shield" size={16} />
                <span>Test Privacy Firewall (422)</span>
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
    </main>
  );
}
