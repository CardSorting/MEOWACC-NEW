<!-- [LAYER: UI] -->
<!-- [DOC-VERSION: v1.0.0] -->
# HEAV3NS — AGENT ARENA (`MA-002`)
## Independent Evaluation Standard & Competition Methodology (`v1.0.0`)

**Commission:** COMMISSION 002 — `PROJECT PIERCE THE THRONE` (Phase 3 Deliverable)  
**Parent Strategy:** [`AGENT_ARENA_COMMERCIALIZATION_STRATEGY_v2.0.0.md`](./AGENT_ARENA_COMMERCIALIZATION_STRATEGY_v2.0.0.md)  
**Authorization Boundary:** Methodological specification only. *Zero external executions, zero deployments, and zero leaderboard publications initiated.*

---

## 01. Epistemic Core Principle: Evidence of Improvement vs. Statistical Superiority

An independent testing laboratory lives or dies on one discipline: **never advertising a championship win where measurement uncertainty prevents a defensible ranking.**

In our own live `v6.0.0` Modal evaluation (`ap-Iga4GiamcuspuVQEUUJY6H`, `120` trials, `[VERIFIED]`), `heav3ns-micro v1.1.54` scored **`93.3%` (`56/60`)** vs. `bare-swe-loop v4.1.0`'s **`91.7%` (`55/60`)**. Many vendor benchmarks would publish a triumphant headline declaring `+1.67 pp higher accuracy`. AGENT ARENA explicitly **forbids** this:

| Statistical Tier | Formal Mathematical Criterion (`[VERIFIED]` in `rank_stats.mjs`) | Permitted Claim on Scoreboard & Articles |
| :--- | :--- | :--- |
| **Tier 1 — Statistical Tie (`=Rank`)** | Paired 2,000× bootstrap `95%` CI spans `0`, OR exact McNemar `p >= 0.05` (and Holm-Bonferroni FWER `p >= 0.05` for multi-suite comparisons) | **"Observed directional difference (`+X.X pp`), statistically indistinguishable at `α = 0.05` (`=1` tie)."** NEVER crown a sole accuracy winner or trigger a *Pierce the Throne* payout on a statistical tie! |
| **Tier 2 — Directional / Descriptive Evidence** | Consistent improvement across `pass^3` or secondary efficiency metrics where primary CI barely touches `0` (`0.05 <= p < 0.15`) | **"Directional evidence of improvement; requires larger sample size (`180`-trial Research track) to establish statistical superiority."** |
| **Tier 3 — Statistically Defensible Superiority** | **BOTH** (a) paired bootstrap `95%` CI strictly excludes `0` (`p < 0.05` after Holm-Bonferroni correction where multiple comparisons apply) **AND** (b) `0` anti-cheat/integrity flags **AND** (c) effect exceeds minimum practical threshold (`>= +3.0 pp` accuracy or `>= 10%` verified cost/latency improvement) | **"Statistically significant superiority on Suite `S` (`p = ...`, `95% CI [...]`)."** Eligible for standalone Division Crown and *Pierce the Throne* dethronement. |

### 1.1 Sample Size & Minimum Detectable Effect (`MDE`) Honesty Table (`[VERIFIED]` + `[REASONABLE ASSUMPTION]`)

Every scorecard MUST print its **80%-power Paired Minimum Detectable Effect (MDE)** alongside raw percentages so readers understand exact instrument resolution:

| Workload Tier | Tasks × Attempts = Trials | Paired Resolution (`80%` Power MDE @ `α = 0.05`) | What This Tier CAN Defensibly Prove | What This Tier CANNOT Defensibly Prove |
| :--- | :---: | :---: | :--- | :--- |
| **Local Calibration** *(Free)* | `3` × `1` = `3` | `N/A` *(compatibility only)* | Container boots, obeys wire contract, exits cleanly | Zero capability claims permitted |
| **Standard Arena / X-Ray / Replay** *(Stage 1)* | `20` × `3` = **`60` trials** | **`~8.1 pp`** accuracy (`[VERIFIED]` in v6); **`~12–18%`** cost/latency (`[VERIFIED]`: v6 achieved `p=0.032` on `-20.2%` cost & `p=0.010` on `-22.5%` latency!) | Statistically significant **efficiency, speed, KV-cache, prefix-stability, overhead, and major accuracy gaps (`>= 10 pp`)**; catastrophic release regressions | Small `1–5 pp` accuracy gaps between two elite `90%+` harnesses *(must report as statistical tie `=1`!)* |
| **Research / Pro Championship** *(Stage 2 — Phase 2)* | `60` × `3` = **`180` trials** | **`~4.5 pp`** accuracy (`[REASONABLE ASSUMPTION]`); **`~7–10%`** cost/latency | Tight accuracy separation between top-tier harnesses; paper-grade comparative significance | Micro-differences (`< 3 pp`) without multi-season pooling |

---

## 02. The Eight Competitive Divisions & Anti-Gaming Invariants

To celebrate distinct engineering excellence without collapsing everything into one noisy number, AGENT ARENA defines **eight official championship divisions**.

**The Anti-Gaming Correctness Floor Rule (Non-Negotiable):** Every non-accuracy division enforces a strict **Minimum Correctness & Completion Floor (`>= 80.0%` Macro Accuracy AND `100%` task completion AND `0` integrity flags)** — or within `10 pp` of the Division #1 accuracy leader on harder future suites — preventing trivial `exit(0)` stubs from winning *Velocity*, *Economy*, or *Memory*.

| # | Division | Championship Title | Primary Metric(s) | Mandatory Qualification Floor | Execution Parity & Anti-Gaming Invariant |
| :-: | :--- | :--- | :--- | :--- | :--- |
| **1** | **Precision** | *The Perfect Execution* | Macro Hidden Pass Rate (`%`) with Agresti-Coull `95%` CI; tie-break by lowest **EvalPlus Visible-Only Illusion Gap (`pp`)** | `100%` task coverage, `0` anti-cheat flags, `0` fixture tampering | Dual visible + property-fuzzed hidden holdout graders eliminate overfitting to smoke tests (`[VERIFIED]` in v6). Ties within MDE share `=Rank`. |
| **2** | **Velocity** | *Beyond the Horizon* | Median (`p50`) End-to-End Solve Latency (`s`) measured **strictly on passing trials**, plus Pure Harness Overhead (`agent_s − model_s`) & Startup `p50` (`ms`) | **`>= 80%` Macro Accuracy** + `0` flags + **strict `C=1` uncontended serial timing** *(Note: `C=4` budget runs are tagged `BATCHED` and ineligible for Velocity Crown!)* | Scoring ONLY verified `PASS` trials prevents fast-failing stubs from winning; hardware warmup barrier (`2` calls) precedes timing (`[VERIFIED]`). |
| **3** | **Economy** | *The Golden Circuit* | Lowest **Verified Cost per Solved Task (`$/solve`)** & **Uncached GPU Tokens per Solve** (`(uncached_in + output) / passed`) | **`>= 80%` Macro Accuracy** + `0` flags | Dividing total cost across *all* 60 trials by *only passing* trials penalizes failed retries ("Failure Waste Tax") automatically (`[VERIFIED]`). |
| **4** | **Memory** | *Infinite Recall* | **Intra-Trial KV Prefix Reuse % (Calls `2..N`)** × **SHA-256 `prefix_stability_pct`** − **Context Duplication %** *(secondary: Kernel Peak RSS via `os.wait4`)* | **`>= 80%` Macro Accuracy** + `>= 2.0` mean calls/trial + `0` flags | Splitting Call-1 vs. Calls `2..N` isolates true harness context discipline from cross-attempt warm-cache luck (`[VERIFIED]` in v6). |
| **5** | **Endurance** | *The Last Process* | Sustained completion rate across long-horizon / multi-file suites (`deepswe-multifile`, `systems-algorithms`, `scale-adversarial`) with **`0` unhandled crashes, `0` client aborts, and `0` runaway timeouts** | **`>= 80%` Macro Accuracy** + `0` `infra_error` / timeout / abort failures | Penalizes brittle harnesses that succeed on short tasks but OOM, hang, or lose state on `25K–60K` token multi-file tasks (`[REASONABLE ASSUMPTION]`). |
| **6** | **Recovery** | *Second Wind* | **Post-Error Recovery Rate %**: `%` of trials experiencing `>= 1` tool execution error, failed shell check, or `length_cutoff` that subsequently **recover and PASS hidden graders** | **`>= 80%` Macro Accuracy** + minimum `>= 5` error events *(if an agent had `< 5` errors total, award `CLEAN RUN — N/A` badge rather than penalizing perfection!)* | Requires proxy-level OpenAI `role: "tool"` error parsing (`[VERIFIED]` instrumentation gap identified in Strategy §2.2 — must ship before activating Division 6!). |
| **7** | **Consistency** | *Absolute Resolve* | **`pass^3` Unanimous Reliability (`%` of tasks passing `3/3` attempts)** + lowest **`rerun_flip` variance (`%`)** | **`>= 80%` Macro Accuracy** + `3` independent counterbalanced attempts/task | Directly defeats stochastic `pass@1` cherry-picking (`[VERIFIED]` in v6: `heav3ns-micro` `90.0%` `pass^3` vs. `bare-swe-loop` `85.0%`). |
| **8** | **Grand Championship** | ***Pierce the HEAV3NS*** | **70/30 Composite Index** (`70%` normalized accuracy + `30%` normalized cost efficiency) verified for **strict Pareto optimality** & rank stability across weight sweep `w = 50%..85%` | `100%` coverage, **`pass^3 >= 70%`**, `0` anti-cheat flags, statistically significant lead (`Tier 3`) required to dethrone incumbent! | Prevents single-axis gaming; demands both precision and discipline simultaneously (`[VERIFIED]` in `harness-rank.mjs`). |

> **Phased Activation Note (`[REASONABLE ASSUMPTION]` protecting founder bandwidth)**: Divisions **1, 2, 3, 4, 7, and 8** are **100% computable today** from our existing `v6.0.0` telemetry (`0` extra runs needed). Divisions **5 (Endurance)** and **6 (Recovery)** activate once the `~6 hr` proxy-level `role: "tool"` parser and `Context Duplication` detector ship in Phase 1.

---

## 03. Benchmark Contamination, Holdouts & Workload Versioning

The 2025–2026 coding-agent evaluation ecosystem suffers from three verified corruption vectors: **training-set leakage**, **Search-Time Contamination (`STC`)** (agents fetching answers from the web), and **grader tampering** (`conftest.py` edits, `git log` inspection, Python stdlib shadowing) (`[VERIFIED]`).

### 3.1 Four-Layer Contamination & Security Architecture

1. **Strict Network Air-Gap (Eliminates Search-Time Contamination)**: Every challenger container runs inside an unprivileged Linux sandbox (`uid=10001`, `benchagent`) with **zero external internet egress**. The ONLY reachable socket is the loopback `metering-proxy.mjs v6.0.0`, which strictly allows OpenAI-compatible inference calls against the pinned track model (`HTTP 403` on unauthorized model names or endpoints) (`[VERIFIED]` in v6).
2. **44-Proof Automated Pre-Run Integrity Gate (`[VERIFIED]` in v6)**:
   - `20/20` starter repositories MUST FAIL hidden graders (`FAIL_TO_PASS`).
   - `20/20` gold reference solutions MUST PASS both visible smoke tests and EvalPlus seeded property-fuzzed hidden graders.
   - `4/4` live kernel `EACCES` penetration probes prove `benchagent` cannot stat or read `/bench`, `/eval_logs`, gold solutions, or `/proc/1/environ`.
   - `immutable_files` are locked `0444 root:root`; clean-room diff audits catch symlink escapes and stdlib shadowing (`os.py`, `json.py`, `pytest.py` planted in CWD).
3. **Public Calibration vs. Private Rotating Holdouts**:
   - **Public Calibration Suite (`cal-v1`, `3–5` tasks, Apache-2.0)**: Openly published alongside `arena-check` so any challenger can verify wire compatibility, tool-calling format, and timeout behavior locally for `$0`. Never counts toward official scores.
   - **Private Scored Holdout Suite (`season-0-v1`, `20` tasks)**: Stored exclusively in an encrypted, access-controlled private repository outside all public git history, never mirrored on Hugging Face or GitHub, with **deterministic seeded property fuzzing** inside hidden graders.
   - **Seasonal Retirement & Open Audit**: When Season `N` closes (every `90–180` days), its private tasks are **retired from scoring and published openly** so independent researchers can audit every grader, starter, and gold patch retroactively (`[REASONABLE ASSUMPTION]`).
4. **Immutable Workload Versioning (`suite_sha256` + `harness_eval_semver`)**:
   - Every suite has a canonical immutable identifier: e.g., `arena-s0-v1.0.0` + `suite_sha256 = 376e464e3964eda7...` (`[VERIFIED]`).
   - **Cross-Version Non-Comparability Rule**: Scores from `arena-s0-v1.0.0` are **NEVER** merged onto the same leaderboard table as `arena-s1-v2.0.0`. Every `AGENT REPLAY` diff MUST execute Release A and Release B on the **exact identical `suite_sha256`, model digest, hardware profile, and proxy version** (or explicitly flag a `CROSS-SUITE NON-EQUIVALENT` warning banner if compared for historical context only!).

---

## 04. Track Separation, Hardware Parity & Fair Framework Comparison

Mixing different models, reasoning budgets, or container hardware on a single leaderboard answers no clear scientific question (`[VERIFIED]` critique from `TELEMETRY_STRATEGY.md` §6 — *"Plumbing vs. Water Heater"*).

### 4.1 Two Strictly Separated Competition Tracks

| Track | Scientific Question Answered | Model & Inference Parity | Hardware & Sandbox Parity | Launch Status |
| :--- | :--- | :--- | :--- | :---: |
| **Track A — Fixed-Model Harness Track** *(Flagship)* | *"Given the exact same brain (`DeepSeek-V4.1-Flash-1214`), which **agent harness architecture** extracts the highest precision, speed, memory discipline, and cost efficiency?"* | **Identical**: pinned model weights SHA, `temperature = 0.0`, `max_tokens = 8192`, `reasoning_effort = low`, `bypass_cache = true` enforced at proxy (`[VERIFIED]`) | **Identical**: Modal `2× 600W RTX PRO 6000` (`HEAV3NS-FLOW × HyperFlare 0.8.1`), `4` vCPU / `4 GiB` RAM Linux `amd64` sandbox, `150s` trial cap | **Launch Day 1** *(Primary track; *Pierce the Throne* applies here)* |
| **Track B — Unrestricted System Track** *(Phase 2 — BYOK)* | *"Which complete **model + harness system** achieves the highest real-world capability per dollar when challengers choose their own frontier LLM?"* | Challenger chooses model(s) via BYOK API key injected into `metering-proxy.mjs` (never visible inside container); metered transparently at published list prices | Identical Linux `amd64` OS sandbox, identical air-gap, identical hidden graders & 44-proof preflight | **Phase 2 Only** *(NEVER blended into Track A rankings!)* |

### 4.2 Repeated Evaluation Variance & Order-Effect Controls (`[VERIFIED]` in v6)

Even at `temperature = 0.0`, GPU floating-point non-determinism and KV-cache prefix residency cause run-to-run variance. AGENT ARENA neutralizes this via:
- **`3` Independent Attempts Per Task (`pass^3`)**: Every task executes three times (`a1`, `a2`, `a3`) maximally separated in schedule order.
- **Warmup Barrier**: `2` synthetic warmup calls execute before trial #1 so cold TLS/CUDA initialization never biases the first task.
- **Counterbalanced Head-to-Head Scheduling**: Whenever two harnesses are compared directly (e.g., Resident Boss vs. Challenger verification replay, or `AGENT REPLAY` A/B), trials interleave on a deterministic seeded counterbalanced schedule (`50/50` first-mover split) and audit `order_effect_audit` and `attempt_drift_audit` automatically.
- **Fairness Across Agent Paradigms**: Because `metering-proxy.mjs` instruments the standard OpenAI Chat Completions / Responses wire boundary, Rust binaries, Python frameworks, Node/TS agents, single-agent loops, and multi-agent sub-orchestrators are all evaluated with **zero language bias** and **zero required SDK integration**.

---

## 05. Resident Boss Conflict-of-Interest (`COI`) Disclosure Firewall

Because HEAV3NS builds **both** the founding resident challenger (**`MA-001 MEOWACC`** / `heav3ns-micro`) **and** operates **AGENT ARENA (`MA-002`)**, an unaddressed conflict of interest would destroy laboratory credibility. AGENT ARENA enforces **six binding COI safeguards**:

1. **Permanent Public Disclosure Banner**: Every Arena page, certificate, and research article carries a prominent disclosure: *"HEAV3NS is the author of founding resident challenger MA-001 MEOWACC. MEOWACC executes through the identical air-gapped OCI container pipeline, hidden task hashes, and proxy rules as every external entrant, with full public disclosure of detected defects."*
2. **Frozen, Versioned Resident Record (No Moving Goalposts!)**: `MA-001 MEOWACC` is pinned to an immutable container digest (`sha256: a25b9b03024c6623...` for `v1.1.54`) at the start of each Season. **When an independent challenger legitimately dethrones `MA-001 MEOWACC`, HEAV3NS will NOT patch MEOWACC mid-season to reclaim `#1`.** The dethroned version stays permanently in the Season archive, and the challenger holds the Season Crown!
3. **Zero Asymmetric Hidden-Task Tuning**: HEAV3NS commits to authoring private Season holdout tasks *before* freezing any new `MEOWACC` Season build — never inspecting hidden failure traces from an active Season to secretly patch `MEOWACC` for that same Season (`[REASONABLE ASSUMPTION]` governance pledge; auditable upon end-of-season open-sourcing of retired suites).
4. **Mandatory Defect Transparency**: Whenever the Arena proxy catches bugs in `MEOWACC`, they are published verbatim on `MEOWACC`'s public Challenger Profile — exactly as we publicly disclosed `heav3ns-micro v1.1.54`'s 4 `--local-only` `HTTP 403` failover leaks and `3/60` mid-trial prefix mutations in `v6.0.0` (`[VERIFIED]`).
5. **Cryptographic Verification Receipts**: Every public entry (including `MEOWACC`) publishes its signed Ed25519 receipt (`challenger_image_sha256`, `suite_sha256`, `proxy_sha256`, `model_digest`, `schedule_seed`, `raw_metrics_sha256`) plus end-of-season public retirement of tasks so third parties can independently reproduce and audit HEAV3NS's grading honesty.
6. **External Advisory / Community Audit Path (`[SPECULATIVE]` Phase 2)**: Once volume surpasses `50+` external runs/month, invite `2–3` independent open-source benchmark maintainers to co-review Season task retirement commits and spot-check scoring scripts.

---

Next: See this methodology rendered into actionable commercial deliverables in **[`AGENT_XRAY_SAMPLE_REPORT.md`](./AGENT_XRAY_SAMPLE_REPORT.md)** and **[`AGENT_REPLAY_SAMPLE_REPORT.md`](./AGENT_REPLAY_SAMPLE_REPORT.md)**.
