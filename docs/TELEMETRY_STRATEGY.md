<!-- [LAYER: UI] -->
# MEOW/ACC × HEAV3NS-MICRO Streaming Telemetry Strategy

## 1. Why OpenRouter Rankings Does Not Tell Our Story

`openrouter.ai/rankings` is a strong public baseline for **stateless LLM brokerage**: it measures raw token volume, model market share, prompt category ("programming"), single-call TTFT, and output TPS.

That keyhole **cannot** explain what **HEAV3NS-CODE** (powered by the **HEAV3NS-MICRO** Rust runtime) is actually optimizing. Ranking coding models by raw token volume *rewards* thrashing, cache-busting, and repetitive retries. A model that burns 400,000 tokens in 12 sequential tool loops and still breaks the build looks "popular" on a token leaderboard—while feeling terrible to the engineer using it.

Our product thesis is **verified engineering velocity and frictionless local ergonomics**:
> *How fast, cleanly, safely, and reversibly did a human–agent turn ship runtime-verified work—and how much latency/friction did our runtime eliminate?*

---

## 2. The Six Telemetry Pillars (`heav3ns.telemetry/v2`)

Every telemetry envelope is projected deterministically from `HEAV3NS-MICRO`'s runtime-verified `TurnReceipt` (`heav3ns.receipt/v1`), `OrchestrationMetrics`, `PrefixStabilityTracker`, `RoundtripAdapterStats`, and `CompactionReport`.

| Pillar | What We Capture | What It Proves (Beyond Token Volume) |
|---|---|---|
| **1. Execution Flow & Latency Waterfall** | `durationMs`, `ttftMs`, `llmRounds`, `llmWaitMs`, `toolExecMs`, `casMs`, `approvalWaitMs`, `outcome`, `turnKind` | Separates provider wait vs local tool execution vs disk checkpoint overhead vs human approval wait; exposes agent thrashing (`llmRounds`). |
| **2. MEOW DAG Concurrency & Tool Mechanics** | `toolsRun`, `parallelToolRounds`, `maxParallelTools`, `coalescedReads`, `serializedEdges`, `retries`, per-tool canonical summaries | Quantifies real wall-clock savings from MEOW's dependency-aware DAG scheduler & read coalescing vs naive sequential loops. |
| **3. KV-Cache & Honest Token Economics** | `promptTokens`, `cachedPromptTokens`, `completionTokens`, `reasoningTokens`, `tokensExact`, `billingKind` (`metered`/`local_no_bill`/`subscription`/`unknown`), `prefixStatus` (`pinned_initial`/`stable`/`repinned`/`drift`), compaction ratios | Exposes accidental prompt-cache busts (`drift`), rewards KV-cache reuse, enforces Codewhale Honest Pricing (never fakes `$0.00` for unknown/subscription), and computes **Tokens per Verified Line Changed**. |
| **4. Development Ergonomics & Roundtrip Friction** | `posture`, `approvalsRequested/Granted/Denied`, `staleFileSaves` (`FileReadTracker`), `readBeforeWriteGuards`, zero-warm `freshCacheHits`, `notModified304Hits`, `negativeCacheHits`, `singleFlightCoalesced`, `subprocessesAvoided`, `laneRejections`, `activePods` | Measures *feel*: how many redundant subprocesses and filesystem scans disappeared without background pollers, how often stale-file guards prevented overwriting user edits, and how much approval/lane friction occurred. |
| **5. Transactional Safety & Verified Work** | `filesChangedCount`, `linesAdded`, `linesRemoved` (from CAS diff, zero trust in prose), `casSnapshotCreated`, `casUndoInvoked`, `commandsRun/Sandboxed/Failed`, `ciGateRan/Passed/BlockingCount/DurationMs` | Grounds every ranking in **verified diffs and green CI gates**, plus fearlessness via CAS snapshots and rollback rates. |
| **6. Runtime Provenance & Codec Efficiency** | `runtimeVersion`, `appVersion`, `arch`, `osFamily`, salted `clientInstallHash`/`sessionHash`, plus live `GLXB` v3 compression ratio, shard header pruning rate, and `IntrusiveLru` hit/eviction telemetry | Tracks Apple Silicon vs Intel performance, release regressions, and storage/bandwidth efficiency of the telemetry kernel itself. |

### Zenith Velocity Score (`GET /api/telemetry/rankings`)
Rather than sorting by total tokens, `(provider, model)` rankings compute a transparent 0–100 **Zenith Velocity Score**:
- **30 pts — Verified Ship Rate**: `completed` non-rolled-back turns weighted by CI gate pass rate
- **20 pts — KV-Cache & Prefix Discipline**: 50% KV-cache hit ratio + 50% prefix stability (non-drift) rate
- **20 pts — Responsiveness**: smooth decay over `p50` turn duration (`1 / (1 + p50_ms / 15_000)`)
- **15 pts — MEOW DAG Parallelism**: parallel tool width & intra-batch read coalescing efficiency
- **15 pts — Low Ergonomic Friction**: penalizes retries, approval denials, prefix drift, lane rejections, rollbacks, and failures per 100 turns

---

## 3. Zero-Prose, Zero-Code Privacy Boundary

1. **Source-side projection (`HEAV3NS-MICRO/src/domain/telemetry_projection.rs`)**: Projects directly from `TurnReceipt` while discarding file paths, command strings, tool arguments, tool outputs, error prose, and approval text.
2. **Server-side Privacy Firewall (`MEOWACC/src/domain/telemetry/privacy.rs`)**: Rejects any event containing secret patterns (`sk-`, `ghp_`, `AKIA`, `Bearer `, `-----BEGIN`), absolute filesystem paths (`/Users/`, `/home/`, `C:\`), email addresses, multiline strings, oversized free text (> 96 chars), or dishonest non-metered USD figures.

---

## 4. Raising the Technical Ceiling Over `dreambees-alpha`

| Component | Original Ceiling (`dreambees-alpha` / Turn 1) | Zenith Upgrade (`MEOWACC`) |
|---|---|---|
| **Compression (`plumbing/compression.rs`)** | Fixed `Compression::fast()`, no standalone frame CRC32, `Vec::with_capacity(expected_raw_len)` vulnerable to forged-header OOM | Adaptive `Fast` (hot stream) vs `Balanced` (cold compaction), pure-Rust IEEE CRC32, `DecompressionBudget` (64 MiB cap + 128x ratio bomb guard + 64 KiB capped initial allocation) |
| **Shard Format (`domain/telemetry/codec.rs`)** | `GLXB` v1/v2 plain JSON-per-record, no header timestamps, requires full decompression to check time range | Backward-compatible `GLXB` v1/v2 **plus `GLXB` v3**: lossless structural key-dictionary interning + varint value stream before zlib (2x–4x denser), standalone CRC32, and a **40-byte fixed header exposing `[min_ts_ms, max_ts_ms]` + `record_count`** for **O(1) zero-decompression shard pruning** |
| **Sharding Strategy** | Pure `fnv1a(id) % N` scatters time windows across all shards; offline batch export only | Composite **UTC hourly time-bucket (`YYYYMMDD-HH`) + deterministic FNV-1a partition** (`telemetry/shards/<bucket>/shard_<XXXX>_<seq>.glxb`) with hot ring-buffer auto-sealing and online cold shard compaction |
| **Latency Percentiles** | Raw sorted `Vec<u64>` allocations or averages | Zero-dependency, fixed-1.4 KiB **Log-Linear `HdrHistogram`** (O(1) record, O(1) merge, exact p50/p90/p95/p99/max across 6+ orders of magnitude) |
| **Storage Coherence** | Unbounded `HashMap` in Turn-1 `MEOWACC`, no `flock(2)`, no `.bak` rotation | Upgraded with `dreambees-alpha`'s `DiskFileLock` (`flock(2)`), `TempFileGuard`, `atomic_write_stream` + `fsync_dir`, lazy disk metadata indexing, and O(1) byte-bounded `IntrusiveLru` |
| **Live Delivery** | Polling / offline batch only | Real-time **Server-Sent Events (`GET /api/telemetry/stream`)** backed by `tokio::sync::broadcast` with provider/model filters and lagged-subscriber recovery, plus binary `GLXB` ingest on `POST /api/telemetry/ingest` |

---

## 5. Curated Multi-Route Rankings Architecture & Scheduled Publication Cadence

Rather than bundling every analysis into a single monolithic `/rankings` scroll page or silently falling back to synthetic fixtures, MEOW/ACC partitions rankings into **7 dedicated routes backed by 6 unique versioned schemas** materialized on a **15-minute UTC schedule (`*/15 * * * *`)**:

| Route | Dedicated API & Schema | Curated Focus |
|---|---|---|
| `/rankings` | `GET /api/rankings/overview` (`meowacc.rankings.overview/v1`) | Executive fleet pulse, Hero Turn Waterfall Race, Top-3 podium, legacy `#economics` / `#ledger` hash redirects, and curated directory |
| `/rankings/models` | `GET /api/rankings/models` (`meowacc.rankings.models/v1`) | Filterable multi-lens leaderboard (provider, arch, confidence tier, search, 7 lenses, inline 5-pillar attribution) |
| `/rankings/economics` | `GET /api/rankings/economics` (`meowacc.rankings.economics/v1`) | Cost vs. Velocity Efficient Frontier, Failure Waste Tax, honest billing mix, and Org Budget & Blended Routing Simulator |
| `/rankings/telemetry` | `GET /api/rankings/telemetry` (`meowacc.rankings.telemetry/v1`) | Direct 6-pillar `HEAV3NS-MICRO` runtime signals: HDR latency waterfalls, MEOW DAG tool reliability matrix, zero-warm ergonomics, CAS safety, and GLXB v3 codec health |
| `/rankings/drift` | `GET /api/rankings/drift` (`meowacc.rankings.drift/v1`) | Chronological divergence trajectories, automated regression/breakout alerts, period movers, and scheduled publication revision log |
| `/rankings/compare` | `GET /api/rankings/compare` (`meowacc.rankings.compare/v1`) | 40-turn Workday Translator (`?a=&b=`), Cost-per-100-Verified-Lines cliff calculator, Challenge-Our-Weights personas, and Zero-PII boundary proofs |
| `/rankings/desk` | `GET /api/rankings/schedule` (`meowacc.rankings.schedule/v1`) | Public Tape vs. Pro Desk matrix, `X-MEOWACC-Desk-Key` verification, pinned watchlist, and saved terminal routing mixes |

### Scheduled Publication Pipeline
1. **Cloudflare Cron Trigger (`cloudflare/wrangler.toml` + `worker.ts::scheduled`)** fires every 15 minutes (`*/15 * * * *`) and invokes `POST /api/rankings/publish` on `MeowaccContainer` (complemented by the in-process Tokio background scheduler in `src/main.rs`).
2. **`TelemetryKernel::publish_curated_snapshot`** seals hot partitions into compressed `GLXB` v3 R2 shards, compacts fragmented shards, computes a deterministic SHA-256 revision digest, and writes the immutable `CuratedPublicationRecord` to both D1 (`0006_curated_rankings_schedule.sql`) and R2 (`telemetry/curated/latest.json`).
3. **Cold-Start Resilience**: On container cold boot with an empty local ledger, `TelemetryKernel` automatically hydrates sealed shards and the latest curated revision from R2 (`auto_restore_from_r2: true`).
4. **Honest Provenance**: Every response carries `X-MEOWACC-Schema`, `X-MEOWACC-Revision`, `X-MEOWACC-Provenance` (`live_scheduled` | `live_streaming` | `awaiting_telemetry`), and `X-MEOWACC-Tier`. Synthetic Lab Cohorts are strictly opt-in and never presented as live production traffic.

---

## 6. Plumbing vs. Water Heater — Harness Telemetry Separation Standard

Reducing distributed LLM inference to a single headline **TTFT** conflates two independent systems: **external provider inference** (hardware, queueing, context prefill, streaming cadence, network RTT, 429/5xx backoff) and **harness orchestration** (context assembly, prefix discipline, routing/dispatch, DAG tool concurrency, CAS checkpointing).

Every MEOW/ACC harness rollup (`MarketHarnessSummary.attribution`, `HarnessProviderShare.attribution`, and `HarnessProviderModelPair.attribution`) separates turn timing into **three disjoint domains** (`Harness Plumbing` + `External Provider` + `Human Approval Wait`) and reports six canonical measurements:

| Measurement | What It Tells You | Canonical Fields / Units |
|---|---|---|
| **Harness orchestration time** | Your system's overhead (the plumbing) | `orchestration_p50_ms`, `orchestration_p95_ms`, `harness_control_p50_ms`, `orchestration_share_pct` |
| **Time to dispatch** | Scheduling and routing efficiency | `dispatch_p50_ms`, `dispatch_p95_ms` |
| **Provider response latency** | External inference behavior (the water heater) | `provider_wait_p50_ms`, `provider_per_round_p50_ms`, `provider_ttft_p50_ms` (provider diagnostic only), `provider_output_tps`, `backoff_wait_share_pct` |
| **End-to-end completion** | Actual user experience | `e2e_p50_ms`, `e2e_p90_ms`, `e2e_p95_ms`, `e2e_p99_ms`, `active_p50_ms`, `tail_jitter_ratio` |
| **Throughput** | Work completed per unit active time | `turns_per_active_hour`, `tokens_per_active_sec`, `tools_per_active_min` |
| **Quality-adjusted throughput (QAT)** | Useful, runtime-verified work per unit active time | `qat_verified_ships_per_active_hour`, `qat_verified_lines_per_active_min`, `qat_vtok_per_active_sec` |

### Honesty & Controlled Benchmarking Invariants
1. **Explicit `TimingPrecision` (`full_waterfall` | `partial_split` | `e2e_only`):** External MCP harnesses that submit only `duration_ms` are tagged `e2e_only` and never fabricated into `0ms` orchestration or `100%` provider wait. Legacy MCP records are retroactively classified as `e2e_only`.
2. **Dark-Time Residual Accounting (`waterfall_residual_pct`):** On `full_waterfall` turns, MEOW/ACC tracks `|active_ms - (orchestration_ms + provider_wait_ms)| / active_ms` so uninstrumented dark time is flagged immediately (SLI `< 15%`).
3. **Controlled Same-Provider Normalization:** `plumbing_speedup_vs_fleet`, `dispatch_speedup_vs_fleet`, and `qat_multiplier_vs_fleet` are computed as the **weighted geometric mean** across matched `(provider, model, context_bucket)` cohorts (`<8K`, `8K–32K`, `32K–128K`, `128K+`) — proving architectural plumbing speedups (e.g., 30×) without attributing provider latency differences to the harness.
4. **Dedicated Pareto Frontiers:** `/harnesses/trends/plumbing` (`QAT Ships/hr` vs `Orchestration p50`) and `/harnesses/trends/throughput` (`QAT Ships/hr` vs `Provider Wait p50`) expose plumbing dominance directly on the Pareto frontier.
