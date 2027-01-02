<!-- [LAYER: UI] -->
<!-- [DOC-VERSION: v1.0.0] -->
# HEAV3NS — AGENT REPLAY (`MA-002`)
## Representative Release-to-Release Regression Comparison Deliverables

**Commission:** COMMISSION 002 — `PROJECT PIERCE THE THRONE` (Phase 2 Deliverable)  
**Parent Strategy:** [`AGENT_ARENA_COMMERCIALIZATION_STRATEGY_v2.0.0.md`](./AGENT_ARENA_COMMERCIALIZATION_STRATEGY_v2.0.0.md)  
**Provisional Commercial SKU:** `AGENT REPLAY — $59` *(Pay-per-release; zero subscriptions; private by default)*  
**Authorization Boundary:** Representative commercial deliverable specimens only. *Zero external customer runs executed.*

---

## Why AGENT REPLAY Drives Repeat Revenue (`[REASONABLE ASSUMPTION]`)

Every time an AI agent team tweaks a system prompt, adds a compaction step, swaps a tool parser, or refactors its orchestration loop, they face an agonizing blind spot: **local unit tests stay green while real-world accuracy, KV cache reuse, or tail latency silently regresses.**

`AGENT REPLAY` runs **Release B** through the exact same pinned hidden suite (`suite_sha256`), model weights, and OS sandbox as a previously evaluated **Release A**, producing an automated **Ship / Conditional Ship / Block Release** verdict backed by paired statistics.

Below are two complete specimens:
1. **Specimen A (`[VERIFIED]` Live Internal HEAV3NS Release History)** — Real live Modal progressions of `heav3ns-micro` across `v2` (`1.1.52 baseline`) → `v3` (`1.1.52 aggressive-trim`, catching a **real `-11.1 pp` accuracy regression!**) → `v4` (`1.1.52 prefix-opt`) → `v6` (`1.1.54 hardened`) on the exact matched 6-task intersection.
2. **Specimen B (`[SYNTHETIC EXAMPLE]` Clearly Labeled)** — Illustrative mixed-outcome release (`Release A → Release B`: `+7.1 pp` accuracy, `-22.6%` cost/solve, `+7.7 pp` prefix reuse, **`+29.6%` latency regression**), showing how AGENT REPLAY exposes trade-offs before shipping.

---

# SPECIMEN A — `[VERIFIED]` LIVE EMPIRICAL REPLAY REPORT
## Subject: `heav3ns-micro` Real Engineering Progression (`v2` → `v3` → `v4` → `v6`, Matched 6-Task Slice)

> **Methodological Disclosure (`[VERIFIED]` — Enforced by `AGENT_ARENA_EVALUATION_STANDARD.md` §3.1)**:
> - Runs `v2` (`modal-harness-eval-1798785644`), `v3` (`modal-harness-eval-1798787298`), and `v4` (`modal-harness-eval-1798789595`) executed on the **exact identical 6-task suite** (`18` trials each, `heav3ns-micro 1.1.52`, `DeepSeek-V4.1-Flash-1214`) — strictly apples-to-apples!
> - Run `v6` (`modal-harness-eval-v6-1798857217`, `heav3ns-micro 1.1.54`) executed the **same 6 task IDs** (`node-csv-pivot`, `py-sliding-limiter`, `sh-log-correlator`, `swe-dag-scheduler`, `swe-mini-query-engine`, `swe-ttl-lru-cache`) inside the **hardened OS-sandboxed `v6` suite with EvalPlus property fuzzers added to `py-sliding-limiter` and `swe-ttl-lru-cache`**. In production `AGENT REPLAY`, a cross-suite comparison displays a prominent **`SUITE UPGRADED (HARDER GRADER)`** banner so improvements are never conflated with an easier test bar.

### A.1 Release Gate 1 — Catching a Real Silent Regression (`v2 Baseline` → `v3 Aggressive Prompt Trim`) (`[VERIFIED]`)

```text
REPLAY ID:       RPLY-2026-INT-001             VERDICT:  🔴 BLOCK RELEASE (SEVERE RELIABILITY REGRESSION)
BASELINE (A):    heav3ns-micro 1.1.52 [v2]     CANDIDATE (B):  heav3ns-micro 1.1.52-trim [v3]
MATCHED SUITE:   6 core tasks × 3 attempts = 18 paired trials · DeepSeek-V4.1-Flash-1214 (exact parity)
```

| Metric (`n = 18` Matched Trials) | Release A (`v2` Baseline) | Release B (`v3` Aggressive Trim) | Delta (`B vs. A`) | Gate Status |
| :--- | :---: | :---: | :---: | :---: |
| **Hidden Accuracy** | **`72.2%`** (`13/18`) | **`61.1%`** (`11/18`) | **`-11.1 pp`** | 🔴 **REGRESSED** |
| **`pass^3` Unanimous Consistency** | **`66.7%`** (`4/6`) | **`33.3%`** (`2/6`) | **`-33.4 pp`** *(cut in half!)* | 🔴 **CRITICAL REGRESSION** |
| **Cost per Trial / Cost per Solve** | `$0.00723` / `$0.01001` | `$0.00519` / `$0.00850` | **`-28.2%`** / **`-15.1%`** | ✅ Improved |
| **Median Latency (`p50`) / Mean Latency** | `12.51s` / `16.80s` | `8.54s` / `12.15s` | **`-31.7%`** / **`-27.7%`** | ✅ Improved |
| **Prompt Cache Reuse** | `82.8%` | `85.5%` | **`+2.7 pp`** | ✅ Improved |
| **Total Tokens / Trial** | `48,083` | `28,812` | **`-40.1%`** | ✅ Improved |

**What Happened & Why `AGENT REPLAY` Saved the Release (`[VERIFIED]`):**
- Looking only at speed and token telemetry, `v3` looked like a home run (`-40.1%` fewer tokens, `-31.7%` faster `p50`!).
- **Task-Level Flip Matrix Exposed the Trap**: Over-aggressive prompt trimming broke `node-csv-pivot` (`3/3 → 1/3`), `py-sliding-limiter` (`1/3 → 0/3`), and `swe-mini-query-engine` (`3/3 → 2/3`), even while fixing `swe-ttl-lru-cache` (`0/3 → 2/3`). Net result: `pass^3` reliability collapsed from `66.7%` to `33.3%`!
- **Automated Replay Action**: `BLOCK RELEASE` — keep the token discipline, restore structural verification cues, and re-test in `v4` → `v6`.

### A.2 Release Gate 2 — Full Multi-Release Trajectory (`v2` → `v4` → `v6 Hardened 1.1.54`) (`[VERIFIED]`)

```text
REPLAY ID:       RPLY-2026-INT-002             VERDICT:  🟢 SHIP RELEASE (WITH 1 MINOR WATCH ITEM)
BASELINE (A):    heav3ns-micro 1.1.52 [v2]     CANDIDATE (C):  heav3ns-micro 1.1.54 [v6 Hardened Slice]
NOTE:            Cross-suite historical view — v6 adds OS sandbox + EvalPlus property fuzzers (stricter bar)
```

| Metric (Matched 6-Task Slice, `n = 18`) | `v2` (`1.1.52` Base) | `v4` (`1.1.52` Pfx-Opt) | `v6` (`1.1.54` Hardened) | Net Delta (`v6 vs. v2`) | Verdict |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Hidden Accuracy** | `72.2%` (`13/18`) | `72.2%` (`13/18`) | **`100.0%`** (`18/18`) | **`+27.8 pp`** | 🟢 **BREAKTHROUGH** |
| **`pass^3` Consistency** | `66.7%` (`4/6`) | `50.0%` (`3/6`) | **`100.0%`** (`6/6`) | **`+33.3 pp`** | 🟢 **ROCK-SOLID** |
| **Cost per Solved Task** | `$0.01001` | `$0.00943` | **`$0.00427`** | **`-57.3%`** (`2.34×` cheaper) | 🟢 **ELITE WIN** |
| **Median Latency (`p50`) / Mean** | `12.51s` / `16.80s` | `8.89s` / `15.59s` | **`8.42s` / `11.92s`** | **`-32.7%`** / **`-29.0%`** | 🟢 **ELITE WIN** |
| **Pure Harness Overhead** | `0.308s` | `0.318s` | **`0.124s`** | **`-59.7%`** | 🟢 **ELITE WIN** |
| **Overall KV Cache Reuse** | `82.8%` | `90.0%` | **`93.1%`** | **`+10.3 pp`** | 🟢 **STRONG WIN** |
| **Total Tokens / Trial** | `48,083` | `44,407` | **`30,443`** | **`-36.7%`** | 🟢 **STRONG WIN** |

#### Per-Task Attribution Diff (`v2 Baseline` → `v6 Hardened 1.1.54`) (`[VERIFIED]`)

| Task ID | `v2` Pass → `v6` Pass | `v2` Cost → `v6` Cost | `v2` Lat → `v6` Lat | `v2` Cache → `v6` Cache | Diagnostic Note |
| :--- | :---: | :---: | :---: | :---: | :--- |
| `py-sliding-limiter` *(fuzzed in v6)* | `1/3` → **`3/3`** | `$0.01979` → **`$0.00201`** (`-89.8%`) | `42.48s` → **`6.74s`** (`-84.1%`) | `84.5%` → **`97.2%`** | Massive thrash loop eliminated (`9.8×` cheaper!) |
| `swe-ttl-lru-cache` *(fuzzed in v6)* | `0/3` → **`3/3`** | `$0.00279` → `$0.00463` | `7.29s` → `11.03s` | `80.3%` → **`79.8%`** ⚠️ | Solved `3/3`, **WATCH**: `pstab = 72.4%` drift on `a1`/`a3` |
| `node-csv-pivot` | `3/3` → `3/3` | `$0.00749` → **`$0.00384`** (`-48.7%`) | `18.51s` → **`11.47s`** (`-38.0%`) | `81.6%` → **`96.0%`** | Clean efficiency gain (`pstab = 100.0%`) |
| `sh-log-correlator` | `3/3` → `3/3` | `$0.00489` → **`$0.00222`** (`-54.6%`) | `10.84s` → **`7.30s`** (`-32.7%`) | `76.0%` → **`96.5%`** | `+20.5 pp` KV reuse jump |
| `swe-dag-scheduler` | `3/3` → `3/3` | `$0.00282` → **`$0.00237`** (`-16.0%`) | `7.25s` → `7.81s` | `81.5%` → **`96.5%`** | Stable |
| `swe-mini-query-engine` | `3/3` → `3/3` | `$0.00561` → **`$0.01057`** ⚠️ | `14.45s` → **`27.18s`** ⚠️ | `86.2%` → **`94.8%`** | **WATCH**: Higher calls (`5.0 → 8.7`) on recursive SQL |

> **Notice the Forensic Honesty**: Even on a celebratory `100.0%` breakthrough release (`v6`), `AGENT REPLAY` still flags the two subtle localized watch items (`swe-ttl-lru-cache` prefix drift at `72.4%` and `swe-mini-query-engine` latency expansion from `14.5s → 27.2s`) so the engineering team ships with full eyes open!

---

# SPECIMEN B — `[SYNTHETIC EXAMPLE]` COMMERCIAL REPLAY REPORT
## Subject: `AcmeCoder` Release A (`v0.9`) → Release B (`v0.10`) *(Mixed Trade-Off Release — SYNTHETIC DATA)*

> **[SYNTHETIC EXAMPLE — ILLUSTRATIVE ONLY]**: Mirrors MAJO's illustrative Release A → Release B commercial scenario to show how `AGENT REPLAY` evaluates a release that simultaneously improves accuracy, cost, and KV reuse while introducing an unintended latency regression.

```text
REPLAY ID:       RPLY-2026-SYNTH-004           STATUS:  PRIVATE — SYNTHETIC ILLUSTRATIVE EXAMPLE
BASELINE (A):    AcmeCoder v0.9 (sha256:9f3c...)   CANDIDATE (B):  AcmeCoder v0.10 (sha256:4a8d...)
PINNED SUITE:    arena-s0-v6.0.0 (20 tasks × 3 attempts = 60 paired trials · SHA 376e464e3964eda7...)
VERDICT:         🟡 CONDITIONAL SHIP — APPROVE FOR ASYNC/CI FLEETS; FIX LATENCY BEFORE INTERACTIVE IDE ROLLOUT
```

### B.1 Paired Release Comparison Scorecard (`[SYNTHETIC EXAMPLE]`)

| Metric (`n = 60` Paired Trials) | Release A (`v0.9`) | Release B (`v0.10`) | Change (`B vs. A`) | Statistical Confidence (`Paired Bootstrap / McNemar`) | Release Gate |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Task Accuracy (Hidden)** | `71.2%` *(43/60)* | **`78.3%`** *(47/60)* | **`+7.1 pp`** *(+4 solves)* | Directional win (`95% CI [-1.2, +15.0]`, McNemar `p = 0.21`) | 🟢 **Improved** *(note: below 8.1 pp MDE for standalone superiority)* |
| **Cost per Solved Task** | `$0.031` | **`$0.024`** | **`-22.6%`** | **Statistically significant (`p = 0.018`)** | 🟢 **PASS** |
| **Prompt Prefix Reuse (`intraKV`)** | `35.1%` | **`42.8%`** | **`+7.7 pp`** | **Statistically significant (`p = 0.009`)** | 🟢 **PASS (still room to reach 90%+)** |
| **Median Execution Latency (`p50`)** | **`14.2 s`** | **`18.4 s`** | **`+29.6%` (`+4.2 s`)** | **Statistically significant regression (`p = 0.004`)** | 🔴 **REGRESSION FLAGGED** |
| **`pass^3` Consistency** | `60.0%` (`12/20`) | **`70.0%`** (`14/20`) | **`+10.0 pp`** | Improved stability (`rerun_flip` dropped `11.7% → 6.7%`) | 🟢 **PASS** |
| **Infrastructure Failures** | `0 / 60` | `0 / 60` | `0` | Clean parity | 🟢 **PASS** |

### B.2 Root-Cause Attribution of the `+29.6%` Latency Regression (`[SYNTHETIC EXAMPLE]`)

Why did Release B become **cheaper (`-22.6%`)** AND **more accurate (`+7.1 pp`)**, yet **`+4.2s` slower**?

- **Plumbing vs. Water Heater Decomposition**:
  - `model_s` (LLM wait) actually *dropped* by `-1.1s` (thanks to `+7.7 pp` better KV cache reuse).
  - **`agent_s − model_s` (local harness overhead) jumped by `+5.3s`**!
- **Pinpointed Cause**: Release B added an unbounded pre-commit AST linter + synchronous sequential `read_file` verification pass (`+3.1` sequential subprocess spawns/trial) instead of batching reads in parallel.
- **Concrete Decision for the Engineering Lead**:
  1. **Ship `v0.10` immediately to background CI / batch PR bots** (where `-22.6%` lower cost and `+7.1 pp` accuracy matter more than `4.2s` wall-clock).
  2. **Parallelize the verification reads (`v0.10.1`)** before shipping to interactive IDE users — then verify the fix in `48 hours` with another **`$59` AGENT REPLAY**.

---

## Summary of `AGENT REPLAY` Commercial Stickiness

Without requiring a single monthly subscription, `AGENT REPLAY ($59)` creates natural, value-driven repeat transactions:
- Customer buys **`$99` AGENT XRAY** → uncovers 2–3 concrete harness bugs → ships a fix sprint → buys **`$59` AGENT REPLAY** to prove empirically that accuracy held, cache jumped, and latency didn't regress (`[REASONABLE ASSUMPTION]`).
- Because Release A's container image already passed local calibration and archived its `suite_sha256` baseline, Release B requires **`~2–4 minutes`** of automated verification overhead, yielding **`80.6%` cash contribution (`$47.57`)** in Base and **`78.4%` (`$46.27`)** under `C=4` Stress (`[VERIFIED]` in [`AGENT_ARENA_UNIT_ECONOMICS.md`](./AGENT_ARENA_UNIT_ECONOMICS.md)).

Next: Explore the brand experience, Resident Boss `MA-001 MEOWACC`, and *Pierce the Throne* campaign in **[`AGENT_ARENA_CREATIVE_DIRECTION.md`](./AGENT_ARENA_CREATIVE_DIRECTION.md)**.
