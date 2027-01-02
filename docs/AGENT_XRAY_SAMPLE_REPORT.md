<!-- [LAYER: UI] -->
<!-- [DOC-VERSION: v1.0.0] -->
# HEAV3NS — AGENT XRAY (`MA-002`)
## Representative Commercial Diagnostic Reports & Telemetry Audit

**Commission:** COMMISSION 002 — `PROJECT PIERCE THE THRONE` (Phase 2 Deliverable)  
**Parent Strategy:** [`AGENT_ARENA_COMMERCIALIZATION_STRATEGY_v2.0.0.md`](./AGENT_ARENA_COMMERCIALIZATION_STRATEGY_v2.0.0.md)  
**Confidentiality Template Default:** `PRIVATE BY DEFAULT — NOT PUBLISHED TO AGENT ARENA`  
**Authorization Boundary:** Representative commercial deliverable specimens only. *Zero external customer runs executed.*

---

## Contents & Epistemic Labeling Notice

Per Commission 002 Phase 2, this dossier presents **three representative `AGENT XRAY` commercial diagnostic reports**:

1. **Specimen A (`[VERIFIED]` Live Internal Data)** — **`heav3ns-micro v1.1.54`** (`Modal Run ap-Iga4GiamcuspuVQEUUJY6H`, `60` OS-sandboxed trials). Demonstrates how X-Ray catches subtle, silent production bugs even inside a `93.3%`-accurate elite Rust harness.
2. **Specimen B (`[VERIFIED]` Live Internal Data)** — **`bare-swe-loop v4.1.0`** (`Modal Run ap-Iga4GiamcuspuVQEUUJY6H`, `60` OS-sandboxed trials). Demonstrates how X-Ray quantifies the "Hidden Harness Tax" (token bloat, tool error rates, startup latency, and EvalPlus overfitting) inside a clean 6-tool Node.js agent.
3. **Specimen C (`[SYNTHETIC EXAMPLE]` Clearly Labeled)** — **`AcmeCoder-v0.9`** (realistic commercial customer scenario). Demonstrates how a **`$99` AGENT XRAY** uncovers **`$9,480/month`** in silent prefix-thrashing and context-duplication waste inside a typical production startup agent.

Section 04 concludes with a transparent **Telemetry Readiness Matrix** separating metrics already generated automatically today from metrics requiring `~16–22 hrs` of proxy instrumentation before MVP launch.

---

# SPECIMEN A — `[VERIFIED]` LIVE EMPIRICAL X-RAY REPORT
## Subject: `heav3ns-micro v1.1.54` (Zero-Unsafe Rust Harness)

```text
REPORT ID:        XRAY-2026-S0-INT001          STATUS:        CONFIDENTIAL (INTERNAL SPECIMEN)
RUN PROVENANCE:   modal-harness-eval-v6-1798857217 (Modal ap-Iga4GiamcuspuVQEUUJY6H)
BINARY SHA-256:   a25b9b03024c6623c303450f5ea731e6b22aac975323d5f3fe7d8ff6a75a8d9e
SUITE VERSION:    arena-s0-v6.0.0 (20 tasks × 3 attempts = 60 trials; SHA 376e464e3964eda7...)
MODEL & PARITY:   DeepSeek-V4.1-Flash-1214 (2× 600W RTX PRO 6000 · max_tokens=8192 · temp=0.0 · low)
INTEGRITY GATE:   44/44 PROOFS PASSED (20/20 starter-fail · 20/20 gold-pass · 4/4 EACCES kernel proofs)
```

### A.1 Executive Diagnostic Scorecard (`[VERIFIED]`)

| Diagnostic Dimension | Measured Result | Benchmark Context (`vs. bare-swe-loop`) | Health Verdict |
| :--- | :---: | :---: | :---: |
| **Task Accuracy (Hidden Grader)** | **`93.3%`** (`56/60`) | `91.7%` (`+1.67 pp`, statistical tie `=1`) | **Healthy** |
| **3-Attempt Reliability (`pass^3` / `rerun_flip`)** | **`90.0%`** (`18/20`) / **`3.3%`** | `85.0%` / `6.7%` (`2×` tighter consistency) | **Healthy** |
| **EvalPlus Visible-Only Illusion Gap** | **`1.7 pp`** (`1/60`) | `3.3 pp` (`2/60`, `-50%` overfitting) | **Healthy** |
| **Cost per Solved Task (Arena Metered)** | **`$0.00587`** (`$0.00548/trial`) | `$0.00749` (`-21.7%`, `p = 0.032` sig. win) | **Healthy** |
| **Uncached GPU Tokens / Solve** | **`6,545`** (`30,121` total tok/trial) | `8,174` (`-19.9%` uncached, `-31.9%` total) | **Healthy** |
| **Prefix Stability (`SHA-256` across turns)** | **`97.29%`** (`251/258` checks) | `100.00%` (`426/426`) — **`3/60` trials drifted!** | **Review** ⚠️ |
| **Split KV Reuse (Call-1 / Intra Calls `2..N`)** | **`94.2%` / `93.5%`** *(82.8% cold `a1`!)* | `66.5%` / `95.4%` *(0.0% cold `a1`)* | **Healthy (3 outliers)** |
| **Execution Latency (Mean / `p50` / `p90`)** | **`15.88s` / `12.42s` / `31.24s`** | `20.50s` / `16.66s` / `32.42s` (`p = 0.010` sig.) | **Healthy** |
| **Pure Harness Overhead (`agent − model` / Startup `p50`)** | **`0.215s (1.35%)`** / **`65.7 ms`** | `1.463s (7.14%)` / `253.8 ms` (`6.8×` leaner) | **Elite** |
| **Proxy Policy / Failover Hygiene** | **`4` `HTTP 403` blocks** (`length_cutoffs = 5`) | `0` `HTTP 403` blocks (`length_cutoffs = 4`) | **Action Required** 🔴 |
| **Tool Reliability / Recovery** | *Not emitted (`ATIF = 0`)* | `89.12%` (`62/570` err) / `90.6%` recovery | *See §04 Gap* |
| **Infrastructure Failures (`infra_error`)** | **`0 / 60`** | `0 / 60` | **Healthy** |

### A.2 Suite-by-Suite Breakdown (`[VERIFIED]`)

| Suite (`4` Tasks × `3` Attempts = `12` Trials) | Pass Rate | `pass^3` | Mean Latency | Mean Cost | Mean LLM Calls | Intra-Trial KV % |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `terminal-ops-v2` | `12/12` (`100.0%`) | `4/4` (`100%`) | `9.2s` | `$0.00300` | `4.92` | `96.8%` |
| `resilience-and-concurrency-v2` | `12/12` (`100.0%`) | `4/4` (`100%`) | `18.2s` | `$0.00632` | `5.83` | `96.2%` |
| `scale-and-adversarial-v4` | `12/12` (`100.0%`) | `4/4` (`100%`) | `12.7s` | `$0.00421` | `4.75` | `95.4%` |
| `deepswe-multifile-v2` | `11/12` (`91.7%`) | `3/4` (`75%`) | `19.8s` | `$0.00761` | `6.17` | **`89.1%`** *(drift)* |
| `systems-algorithms-v3` | `9/12` (`75.0%`) | `3/4` (`75%`) | `19.5s` | `$0.00624` | `4.83` | `91.8%` |

### A.3 Pinpointed Forensic Findings & Concrete Engineering Fixes (`[VERIFIED]`)

Even though `heav3ns-micro v1.1.54` achieved `#1` Pareto dominance and passed 729 local unit tests, the wire-level X-Ray uncovered **two concrete, fixable runtime bugs**:

1. **🔴 Finding P1 — `--local-only` Provider Failover Leakage After `max_tokens = 8192` Truncation (`4/60` Trials)**:
   - **Exact Evidence**: All `4` failed trials (`py-incremental-diff-patch` `a1/a2/a3`, `swe-wal-ledger-recovery` `a2`) terminated with `failure_mode = length_cutoff` (`5` total cutoffs; `a2` of `py-incremental-diff-patch` burned `16,499` output tokens and `58.09s` across `2` consecutive `8192` cutoffs). Immediately after truncation, the harness's provider failover ladder attempted to route to an out-of-allowlist fallback model, triggering `4× HTTP 403` (`unauthorized_model_attempt`) at the metering proxy.
   - **Root Cause & Fix**: Enforce an explicit fail-closed guard suppressing all secondary provider failover when `--local-only` is active, and implement structured continuation prompting (splitting large file writes into incremental patches rather than single `8K+` completions).
   - **Projected Impact (`[REASONABLE ASSUMPTION]`)**: Eliminates `100%` of unauthorized fallback calls and unlocks recovery on `swe-wal-ledger-recovery` (`+1.7` to `+6.7 pp` accuracy ceiling).
2. **⚠️ Finding P2 — Mid-Trial System-Prefix Mutation on Long Context Turns (`3/60` Trials)**:
   - **Exact Evidence**: On `57/60` trials, `prefix_stability_pct` held `100.0%` with `96%–99.5%` intra-trial KV cache. On exactly `3` trials, the SHA-256 system+tools prefix mutated mid-run:
     - `swe-ttl-lru-cache a1`: `57.14%` stability (`4/7` checks) → `intraKV` collapsed to **`76.3%`**, spiking uncached input to **`10,495` tokens** (`$0.00698`).
     - `swe-wal-ledger-recovery a1`: `66.67%` stability (`4/6` checks) → `intraKV` collapsed to **`78.1%`**, spiking uncached input to **`14,876` tokens** (`$0.01802` — **`3.3×` mean trial cost!**).
     - `swe-ttl-lru-cache a3`: `60.00%` stability (`3/5` checks) → `intraKV` collapsed to **`75.8%`** (`5,138` uncached tokens).
   - **Root Cause & Fix**: Mid-turn compaction or budget advisories were injected into the system prompt block instead of appended to the trailing user/tool message. Pin the system block strictly immutable after Turn 1.
   - **Projected Impact (`[REASONABLE ASSUMPTION]`)**: Restores `100.0%` prefix stability, raises `intraKV` from `93.5%` → **`~96.5%`**, and trims tail uncached prefill spend by `~8–12%` on long-context enterprise sessions.

---

# SPECIMEN B — `[VERIFIED]` LIVE EMPIRICAL X-RAY REPORT
## Subject: `bare-swe-loop v4.1.0` (6-Tool Parallel Streaming Node.js Harness)

```text
REPORT ID:        XRAY-2026-S0-INT002          STATUS:        CONFIDENTIAL (INTERNAL SPECIMEN)
RUN PROVENANCE:   modal-harness-eval-v6-1798857217 (Modal ap-Iga4GiamcuspuVQEUUJY6H)
SUITE & MODEL:    arena-s0-v6.0.0 · DeepSeek-V4.1-Flash-1214 (exact parity with Specimen A)
```

### B.1 Executive Diagnostic Scorecard (`[VERIFIED]`)

| Diagnostic Dimension | Measured Result | Assessment & Engineering Signal |
| :--- | :---: | :--- |
| **Task Accuracy / `pass^3` / `rerun_flip`** | **`91.7%`** (`55/60`) / **`85.0%`** (`17/20`) / **`6.7%`** | **Healthy** (accuracy tied `=1` with `heav3ns-micro`, `2×` flip variance) |
| **EvalPlus Visible-Only Illusion Gap** | **`3.3 pp`** (`2/60`: `swe-wal-ledger-recovery a2`, `py-interval-index-scale a3`) | **Review** ⚠️ — Stopped early after visible smoke test passed on deceptive `O(N^2)` task |
| **Cost per Solved Task / Total Tokens per Trial** | **`$0.00749`** (`$0.00687/tr`) / **`44,252` tok/tr** | **Review** ⚠️ — **`+27.6%` higher cost/solve** and **`+46.9%` more total tokens** than resident baseline |
| **Prefix Stability / Intra-Trial KV (`2..N`) / Call-1 KV** | **`100.0%` (`426/426`)** / **`95.4%`** / **`66.5%` (`0.0%` on cold `a1`)** | **Elite Intra-Turn; Cold Call-1 Miss** — Embeds task-unique CWD/header ahead of static instructions |
| **Tool Calls / Tool Error Rate / Recovery Rate** | **`9.50/tr`** (`570` total) / **`10.88%`** (`62/570` err) / **`90.6%`** (`29/32` recovered) | **Review** ⚠️ — Strong error recovery, but **1 in 9 tool calls fails** (inflating LLM rounds from `5.30` → `8.10`!) |
| **Execution Latency (`p50` / Mean) & Plumbing Tax** | **`16.66s` / `20.50s`** · Overhead **`1.463s (7.14%)`** · Startup **`253.8 ms`** | **Review** ⚠️ — **`6.8×` more non-model plumbing latency** (`409 ms` Node overhead + `1,054 ms` shell/tool time) |
| **Infrastructure Failures** | **`0 / 60`** | **Healthy** |

### B.2 Prioritized Engineering Recommendations for `bare-swe-loop` (`[VERIFIED]` Evidence)

1. **Fix #1 — Eliminate the `10.88%` Tool Error Rate (`62` Failed Tool Invocations)**: `bare-swe-loop` averaged **`8.10` LLM calls/trial** vs. `heav3ns-micro`'s **`5.30`** (`+52.8%` extra roundtrips). Most extra turns came from failed `edit_file` unique-match mismatches and sequential exploratory reads (`node-patch-semver-resolver`: `40.3s` / `$0.01604` vs. `21.1s` / `$0.00765`; `node-event-loop-cron`: `39.0s` / `$0.01340` vs. `19.0s` / `$0.00603`). Tightening edit-anchor guidance and adding line-range fuzzy fallback would cut **`~25–35%` of total LLM turns and latency** (`[REASONABLE ASSUMPTION]`).
2. **Fix #2 — Hoist Dynamic Task Paths Below the Static System Prompt**: Because `bare-swe-loop` interpolated dynamic task context into Call-1's leading prefix, its cold Attempt-1 Call-1 cache hit rate was **`0.0%`** (vs. `82.8%` for `heav3ns-micro`). Moving static rules + tool schemas strictly to the top of the prompt unlocks cross-session KV caching immediately.
3. **Fix #3 — Add Pre-Completion Adversarial Self-Check**: On `py-interval-index-scale a3`, `bare-swe-loop` passed the visible smoke test in `10.79s` and exited immediately, failing hidden `100K`-scale property tests (`mode = assertion_failure`, `vis = True`). Prompting a quick complexity/edge-case check before final exit eliminates half of its visible-only overfitting gap.

---

# SPECIMEN C — `[SYNTHETIC EXAMPLE]` COMMERCIAL DIAGNOSTIC REPORT
## Subject: `AcmeCoder-v0.9` *(Illustrative Commercial Startup Case — SYNTHETIC DATA)*

> **[SYNTHETIC EXAMPLE — ILLUSTRATIVE ONLY]**: All metrics below are synthetic and designed to demonstrate the exact commercial diagnostic experience for a typical startup customer running **50,000 agent tasks/month** on frontier API pricing (`$3.00/M` uncached input, `$0.30/M` cached input, `$15.00/M` output) who pays **`$99`** to diagnose why their monthly inference bill exploded to **`~$15,900/month`**.

```text
REPORT ID:        XRAY-2026-SYNTH-003          STATUS:        PRIVATE — SYNTHETIC ILLUSTRATIVE EXAMPLE
SUBJECT:          AcmeCoder-v0.9 (Python ReAct + LangGraph wrapper · oci://acme/coder@sha256:9f3c...)
SUITE & MODEL:    arena-s0-v6.0.0 · DeepSeek-V4.1-Flash-1214 (60 trials, C=1 serial)
PRODUCTION SCALE: Customer-entered Production Estimator = 50,000 tasks/month (Frontier API rate card)
```

### C.1 Executive Diagnostic Scorecard (`[SYNTHETIC EXAMPLE]`)

| Diagnostic | Measured Result | Assessment | Estimated Monthly Cost Impact (@ 50K Tasks/Mo) |
| :--- | :---: | :---: | :---: |
| **Task Accuracy (Hidden)** | **`78.3%`** (`47/60`) | **Healthy** | Baseline value delivery (`13` failed tasks = `21.7%` Failure Waste Tax) |
| **Cost per Solve (Frontier API Equiv.)** | **`$0.318 / solve`** (`$0.249 / task` blended) | **Poor** 🔴 | **`$15,900 / mo`** gross fleet spend (`~$12,450` raw + retries) |
| **Prefix Reuse (`intraKV`, Calls `2..N`)** | **`42.8%`** *(target `>= 90%`)* | **Poor** 🔴 | **`+$5,820 / mo`** wasted on full-rate uncached prefill |
| **Prompt Prefix Stability (`SHA-256`)** | **`18.4%`** *(mutated on 82% of turns!)* | **Critical** 🔴 | Root cause of `42.8%` KV reuse — dynamic timestamp in system block |
| **Context Duplication %** | **`36.2%`** *(target `<= 10%`)* | **Poor** 🔴 | **`+$2,410 / mo`** wasted re-injecting unchanged files & raw pytest logs |
| **Tool Execution Reliability** | **`98.4%`** | **Healthy** | Minimal tool crash overhead |
| **Failed Task Recovery Success** | **`61.3%`** | **Review** ⚠️ | **`+$1,250 / mo`** in abandoned tasks after single edit-conflict or timeout |
| **Median Execution Latency (`p50`)** | **`18.4 s`** (`3.9 s` non-model overhead) | **Review** ⚠️ | Python cold-import + sync subprocess overhead (`21%` plumbing tax) |
| **Infrastructure Failures (`infra_error`)** | **`0 / 60`** | **Healthy** | Clean sandbox execution — 100% of defects are customer harness issues |

### C.2 Actionable Dollarized Remediation Plan (`[SYNTHETIC EXAMPLE]`)

| Priority | Defect Identified by X-Ray | Exact Wire-Level Evidence | Recommended Engineering Fix | Projected Savings (`$/mo`) |
| :-: | :--- | :--- | :--- | :---: |
| **P0** | **System Prompt Timestamp & Git-Status Mutation** | Proxy SHA-256 diff flagged byte offset `142` (`Current UTC: 2026-...` + live `git status` tree) changing inside `messages[0]` on `81.6%` of turns, busting KV cache every roundtrip | Freeze `messages[0]` strictly to static instructions + sorted tool schemas; move volatile workspace state to the final `user` turn | **`$5,820 / mo`** |
| **P1** | **Verbatim File & Log Re-Injection (`36.2%` Duplication)** | Chunk-hash detector flagged `AcmeCoder` calling `read_file` on the same `420`-line module `3.4×` per trial and keeping full `8 KB` stack traces in history | Add in-memory file-version cache (`FileReadTracker` pattern) + fold stale `role: "tool"` outputs older than `2` turns to 1-line digests | **`$2,410 / mo`** |
| **P2** | **Single-Strike Recovery Abandonment (`61.3%`)** | On `9` of `13` failed tasks, agent hit a `max_tokens` or assertion mismatch and aborted instead of issuing a targeted diff repair | Add deterministic failure-context injection + 1 bounded repair cycle before giving up | **`$1,250 / mo`** *(+`~6–8 pp` accuracy)* |
| — | **TOTAL IDENTIFIED REMEDIABLE WASTE** | — | *Verify all 3 fixes via **`$59` AGENT REPLAY** after deploying `v0.10`* | **`~$9,480 / mo` (`$113.8K/yr`)** |

> **Why Customers Buy `AGENT XRAY` (`[REASONABLE ASSUMPTION]`)**: Notice that `AcmeCoder-v0.9` never had to risk public embarrassment at `78.3%` on a public leaderboard. For **`$99`**, their CTO received a private, mathematically substantiated engineering brief identifying **`~$9,480/month`** in concrete savings — and immediately booked a **`$59` AGENT REPLAY** for `v0.10` two weeks later to prove the fixes worked!

---

## 04. Telemetry Readiness Matrix (Current `v6.0.0` vs. Required Instrumentation) (`[VERIFIED]`)

| X-Ray Metric | Available in `v6.0.0` Today? | Source Module | Action Needed Before Commercial Launch |
| :--- | :---: | :--- | :--- |
| Hidden Accuracy, `pass^3`, `rerun_flip`, Visible-Only Illusion Gap | **YES (100%)** | `trial_audit.py`, `harness-rank.mjs` | None |
| Arena Metered Cost/Trial, Cost/Solve, Uncached Tokens/Solve | **YES (100%)** | `metering-proxy.mjs v6.0.0` | Add Retail API Rate-Card Dollarizer (`~2 hrs`) |
| Prefix Stability `%`, Call-1 vs. Intra-Trial KV Cache `%` | **YES (100%)** | `metering-proxy.mjs v6.0.0` | Log exact byte-diff offset & message index on mutation (`~3 hrs`) |
| Wall Latency (`mean/p50/p90/p95`), Overhead (`agent − model`), Startup `ms` | **YES (100%)** | `trial_runners.py`, `metering-proxy.mjs` | Re-verify live `os.wait4(WNOHANG)` RSS (`~1 hr`) |
| Length Cutoffs, Unauthorized Model `HTTP 403`, Aborts, `infra_error` | **YES (100%)** | `metering-proxy.mjs v6.0.0` | None |
| **Tool Execution Reliability `%` (Agent-Agnostic)** | **PARTIAL** *(ATIF-only; `heav3ns-micro` was `0`!)* | `trial_runners.py` | **Parse OpenAI `tool_calls` & `role: "tool"` errors directly in `metering-proxy.mjs`** (`~5 hrs`) |
| **Context Duplication `%`** | **NOT YET (`0%`)** | — | **Add chunk-hash repetition scanner across `role: "tool"`/`"user"` messages in `metering-proxy.mjs`** (`~5 hrs`) |
| **Failed Task Recovery Success `%`** | **PARTIAL** *(ATIF-only)* | `harness-rank.mjs` | Unlocked automatically by proxy-level tool error + `length_cutoff` tracking (`~2 hrs`) |

Next: Examine release-to-release regression comparison deliverables in **[`AGENT_REPLAY_SAMPLE_REPORT.md`](./AGENT_REPLAY_SAMPLE_REPORT.md)**.
