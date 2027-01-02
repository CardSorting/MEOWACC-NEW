<!-- [LAYER: UI] -->
<!-- [DOC-VERSION: v1.0.0] -->
# HEAV3NS — AGENT ARENA (`MA-002`)
## Unit Economics, Baseline Audit & Monthly P&L Sensitivity Analysis

**Commission:** COMMISSION 002 — `PROJECT PIERCE THE THRONE` (Phase 4 Deliverable)  
**Parent Strategy:** [`AGENT_ARENA_COMMERCIALIZATION_STRATEGY_v2.0.0.md`](./AGENT_ARENA_COMMERCIALIZATION_STRATEGY_v2.0.0.md)  
**Authorization Boundary:** Financial research and stress modeling only. *Zero expenditure, zero deployment, and zero payment collection initiated.*

---

## 01. Audit of the `v1.0.0` `$6.47` Infrastructure Baseline

Before pricing four separate SKUs (`$49`, `$59`, `$99`, `$249`), we audited the `v1.0.0` **`$6.47`** direct-infrastructure estimate line by line against live Modal rate cards (`modal.com/pricing`), exact container specs in `deploy/modal/hyperflare_app.py`, and observed run timings from Modal run `ap-Iga4GiamcuspuVQEUUJY6H`.

### 1.1 Verified Input Rate Card (`[VERIFIED]`)

| Resource Component | Source | Exact Published / Observed Rate |
| :--- | :--- | :--- |
| **NVIDIA RTX PRO 6000 (Blackwell)** | `modal.com/pricing` | `$0.000942 / s` (`$3.3912 / hr`) |
| **Modal vCPU** | `modal.com/pricing` | `$0.0000131 / core / s` |
| **Modal RAM** | `modal.com/pricing` | `$0.00000222 / GiB / s` |
| **Flagship GPU Pod (`deepseek-v4.1-flash`)** | `deploy/modal/hyperflare_app.py` (`2× GPU`, `16` CPU, `328 GiB` RAM) | **`$0.00282176 / s` (`$10.1583 / hr`)** |
| **Edge GPU Pod (`qwen3.8-flash`)** | `deploy/modal/hyperflare_app.py` (`1× GPU`, `8` CPU, `64 GiB` RAM) | **`$0.00118888 / s` (`$4.2800 / hr`)** |
| **Sandbox Runner Container** | `benchmarks/harness_eval/` (`4` CPU, `4 GiB` RAM) | **`$0.00006128 / s` (`$0.2206 / hr`)** |
| **Observed Cold Wake + Scaledown** | `ap-Iga4GiamcuspuVQEUUJY6H` (`663.38s` wake + `300s` idle scaledown) | **`963.38s` (`16.06 min` = `$2.718` per cold wake)** |
| **Observed Internal 60-Trial Active Time** | `ap-Iga4GiamcuspuVQEUUJY6H` (`C=1` serial) | `heav3ns-micro`: `952.6s` (`15.88s/t`); `bare-swe-loop`: `1,230.0s` (`20.50s/t`) |
| **Stripe Processing Fees** | `stripe.com/pricing` | Domestic US: `2.9% + $0.30`; International: `4.4% + $0.30`; Dispute fee: `$15.00` |

### 1.2 Mathematical Reconstruction & Critical Critique of `$6.47`

Reproducing `v1.0.0`'s `$6.47` (`[VERIFIED]` exact formula):
- Active GPU time (`60` trials × `28.0s/trial` × `1.15` retry factor): `1,932.0s` (`32.20 min`) → `$5.4516`
- Amortized cold wake (`963s / 4` batched runs per wake): `240.75s` (`4.01 min`) → `$0.6793`
- Total GPU pod cost: **`$6.1310`**
- Sandbox runner (`1,932s` + `240s` image pull/build + `90s` grading = `2,262s`): **`$0.1386`**
- Storage & report generation (`R2` + PDF/HTML render): **`$0.2000`**
- **Exact Sum**: `$6.1310 + $0.1386 + $0.2000` = **`$6.4696` (`$6.47`)**

**What `v1.0.0` Got RIGHT vs. Where `$6.47` Is Fragile (`[VERIFIED]` + `[REASONABLE ASSUMPTION]`):**
1. **Verified Sound**: Modal rate math and observed internal speeds (`15.88s` and `20.50s/trial`) are rock-solid; `28.0s/trial` was a reasonable `+37%` buffer over `bare-swe-loop`.
2. **Fragility #1 — Low-Volume Cold-Wake Penalty**: At early launch (`10–25` orders/month), you will **NOT** reliably pack `4` submissions into every GPU wake unless customers wait 5–7 days. At `1.25–1.5` runs/wake, cold-wake cost jumps from **`$0.68` → `$1.81–$2.17`** per run (`+2.7×`).
3. **Fragility #2 — Slow External Challengers**: Clunky Python/Node frameworks (e.g., verbose ReAct loops, heavy Docker startup, repeated full-file reads) routinely average **`45s–75s/trial`** instead of `28s/trial`. At `45s/trial` under `C=1` serial, active GPU cost jumps from `$5.45` → **`$11.63`**!
4. **Fragility #3 — Missing Non-Compute Variable Costs**: `v1.0.0` omitted explicit **refund contra-revenue**, **chargeback fees (`$15 + lost principal`)**, **failed pre-run sandbox build CPU waste**, **report-generation compute**, and **monthly fixed OpEx** (`Cloudflare + monitoring + bookkeeping + insurance`).
5. **Fragility #4 — Founder Labor Dominates Compute**: `v1.0.0` included a flat `$8.00` support reserve (equivalent to just **3.2 minutes** at `$150/hr`!), masking how violently net economics collapse if support drags to `15–30 min/order`.

---

## 02. Revised SKU Unit Economics Across Three Stress Scenarios

We model all four provisional paid offerings under **strict cost separation**:
- **Direct Infrastructure Expenditure**: Modal GPU pod (active + amortized cold wake + infra-interruption retries) + Modal Runner CPU/RAM (trials + image build + grading + failed calibration attempts) + R2 storage/retention & automated report generation.
- **Other Variable Cash Costs**: Stripe blended fee (`3.425% + $0.30`, assuming `65%` US / `35%` international `[REASONABLE ASSUMPTION]`), expected refund loss (note: Stripe does NOT return processing fees on refunded charges), chargeback dispute loss (`(price + $15) × dispute%`), and variable administrative/email/logging overhead (`$0.50–$2.50/order`).
- **Contribution Margin (Cash)**: `Gross Revenue − Direct Infra − Other Variable Cash`.
- **Imputed Founder Labor**: Manual handling minutes valued at **`$150/hr` (`$2.50/min`)** `[REASONABLE ASSUMPTION]` to test whether William is building a real laboratory or subsidizing a low-wage support desk.

### 2.1 Scenario Parameter Definitions (`[REASONABLE ASSUMPTION]`)

| Parameter | Scenario A: **Base** *(Target Steady-State)* | Scenario B: **Conservative Stress** *(Slow Agents + Low Batching)* | Scenario C: **Worst-Case Meltdown** *(Runaway Solo + High Friction)* |
| :--- | :---: | :---: | :---: |
| **External Agent Runtime (`C=1` equiv.)** | `28.0 s / trial` | `45.0 s / trial` | `75.0 s / trial` *(halfway to `150s` hard kill)* |
| **Runs Packed Per GPU Wake** | `4.0` *(2.0 for 180t)* | `1.5` *(1.0 for 180t)* | `1.0` *(cold solo wake every time)* |
| **Trial Retry Multiplier** | `1.10×` | `1.15×` | `1.25×` |
| **Infra Interruption / Preemption Rate** | `5.0%` | `10.0%` | `15.0%` |
| **Failed Calibration Sandbox Waste (CPU)** | `180 s` | `600 s` | `1,200 s` |
| **Refund Rate** | `3.0%` | `6.0%` | `12.0%` |
| **Stripe Dispute / Chargeback Rate** | `0.2%` | `0.5%` | `1.5%` |
| **Manual Founder Handling (`60t` / `180t`)** | **`5 min` / `10 min`** | `12 min` / `24 min` | `30 min` / `60 min` |

*Workload Specifications*: `Arena Challenge ($49)`, `Agent Replay ($59)`, and `Agent X-Ray ($99)` each run `60` trials (`20` tasks × `3` attempts, modeled first at conservative `C=1` serial); `Research Evaluation ($249)` runs `180` trials (`60` tasks × `3` attempts, `C=4` batched with conservative `2.85×` effective concurrency speedup).

### 2.2 Scenario A — Base Case (`Batched 4/wake`, `28s/trial`, `5m` Standard Ops)

| Offering | Price | Direct Infra (`GPU` / `Run+Rep`) | Stripe Fee | Refund & Dispute | Admin Var | **Total Var Cash** | **Cash Contrib (`$`)** | **Cash CM (`%`)** | Founder Labor (`@ $150/h`) | **Net After Labor (`$`)** | **Net After Labor (`%`)** |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Arena Challenge** | `$49.00` | `$6.59` (`$6.19` / `$0.40`) | `$1.98` | `$1.60` | `$0.50` | **`$10.67`** | **`$38.33`** | **`78.2%`** | `$12.50` (`5m`) | **`$25.83`** | **`52.7%`** |
| **Agent Replay** | `$59.00` | `$6.69` (`$6.19` / `$0.50`) | `$2.32` | `$1.92` | `$0.50` | **`$11.43`** | **`$47.57`** | **`80.6%`** | `$12.50` (`5m`) | **`$35.07`** | **`59.4%`** |
| **Agent X-Ray** | `$99.00` | `$6.99` (`$6.19` / `$0.80`) | `$3.69` | `$3.20` | `$1.00` | **`$14.88`** | **`$84.12`** | **`85.0%`** | `$12.50` (`5m`) | **`$71.62`** | **`72.3%`** |
| **Research Eval** | `$249.00` | `$9.09` (`$7.19` / `$1.90`) | `$8.83` | `$8.00` | `$2.50` | **`$28.42`** | **`$220.58`** | **`88.6%`** | `$25.00` (`10m`) | **`$195.58`** | **`78.5%`** |

### 2.3 Scenario B — Conservative Stress (`Low Volume 1.5/wake`, `45s/trial`, `12m` Standard Ops)

| Offering | Price | Direct Infra (`GPU` / `Run+Rep`) | Stripe Fee | Refund & Dispute | Admin Var | **Total Var Cash** | **Cash Contrib (`$`)** | **Cash CM (`%`)** | Founder Labor (`@ $150/h`) | **Net After Labor (`$`)** | **Net After Labor (`%`)** |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Arena Challenge** | `$49.00` | `$12.15` (`$11.63` / `$0.52`) | `$1.98` | `$3.26` | `$0.50` | **`$17.89`** | **`$31.11`** | **`63.5%`** | `$30.00` (`12m`) | **`$1.11`** ⚠️ | **`2.3%`** ⚠️ |
| **Agent Replay** | `$59.00` | `$12.25` (`$11.63` / `$0.62`) | `$2.32` | `$3.91` | `$0.50` | **`$18.98`** | **`$40.02`** | **`67.8%`** | `$30.00` (`12m`) | **`$10.02`** | **`17.0%`** |
| **Agent X-Ray** | `$99.00` | `$12.55` (`$11.63` / `$0.92`) | `$3.69` | `$6.51` | `$1.00` | **`$23.75`** | **`$75.25`** | **`76.0%`** | `$30.00` (`12m`) | **`$45.25`** | **`45.7%`** |
| **Research Eval** | `$249.00` | `$14.34` (`$12.14` / `$2.20`) | `$8.83` | `$16.26` | `$2.50` | **`$41.93`** | **`$207.07`** | **`83.2%`** | `$60.00` (`24m`) | **`$147.07`** | **`59.1%`** |

### 2.4 Scenario C — Worst-Case Meltdown (`Solo 1/wake`, `75s/trial`, `30m` Standard Ops)

| Offering | Price | Direct Infra (`GPU` / `Run+Rep`) | Stripe Fee | Refund & Dispute | Admin Var | **Total Var Cash** | **Cash Contrib (`$`)** | **Cash CM (`%`)** | Founder Labor (`@ $150/h`) | **Net After Labor (`$`)** | **Net After Labor (`%`)** |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Arena Challenge** | `$49.00` | `$22.13` (`$21.38` / `$0.75`) | `$1.98` | `$6.84` | `$0.50` | **`$31.45`** | `$17.55` | `35.8%` | `$75.00` (`30m`) | **`-$57.45`** 🔴 | **`-117.2%`** 🔴 |
| **Agent Replay** | `$59.00` | `$22.23` (`$21.38` / `$0.85`) | `$2.32` | `$8.19` | `$0.50` | **`$33.24`** | `$25.76` | `43.7%` | `$75.00` (`30m`) | **`-$49.24`** 🔴 | **`-83.5%`** 🔴 |
| **Agent X-Ray** | `$99.00` | `$22.53` (`$21.38` / `$1.15`) | `$3.69` | `$13.59` | `$1.00` | **`$40.81`** | `$58.19` | `58.8%` | `$75.00` (`30m`) | **`-$16.81`** 🔴 | **`-17.0%`** 🔴 |
| **Research Eval** | `$249.00` | `$25.15` (`$22.34` / `$2.81`) | `$8.83` | `$33.84` | `$2.50` | **`$70.32`** | `$178.68` | `71.8%` | `$150.00` (`60m`) | **`+$28.68`** | **`+11.5%`** |

### 2.5 Engineering Mitigation: `C=4` Continuous Batching + `<= 5m` Ops Under Stress (`[VERIFIED]` Calculation)

Why did `$49` Arena Challenge hit danger territory (`$1.11` net after labor) under Scenario B (`45s/trial`, `1.5/wake`)? Two reasons: running `C=1` serial leaves `3` of `4` Blackwell batching lanes idle (`$11.63` GPU), AND `12 min` founder labor costs `$30.00`.

When we execute standard 60-trial runs at **`C=4` continuous batching** (which `HyperFlare 0.8.1` already handles cleanly at `1,495+ tok/s`, `[VERIFIED]`) while enforcing the `<= 5m` ops ceiling — **even keeping Scenario B's harsh `45s/trial` slow challenger, `1.5/wake` low volume, `10%` infra interruptions, and `6%` refund rate**:

| Offering (Stress `45s/t`, `1.5/wake`, **`C=4` + `5m` Ops**) | Price | Direct Infra (`GPU`) | Total Var Cash | Cash Contrib (`%`) | Founder Labor (`5m`) | **Net After Labor (`$`)** | **Net After Labor (`%`)** |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Arena Challenge (`C=4`)** | `$49.00` | **`$5.90`** (`$5.37`) | `$11.63` | **`$37.37` (`76.3%`)** | `$12.50` | **`$24.87`** ✅ | **`50.7%`** ✅ |
| **Agent Replay (`C=4`)** | `$59.00` | **`$6.00`** (`$5.37`) | `$12.73` | **`$46.27` (`78.4%`)** | `$12.50` | **`$33.77`** ✅ | **`57.2%`** ✅ |
| **Agent X-Ray (`C=4`)** | `$99.00` | **`$6.30`** (`$5.37`) | `$17.50` | **`$81.50` (`82.3%`)** | `$12.50` | **`$69.00`** ✅ | **`69.7%`** ✅ |

> **Pricing & Architecture Verdict (`[VERIFIED]` math)**:
> 1. **`$99` Agent X-Ray** is bulletproof across both Base (`$71.62` net after labor) and Stress (`$45.25` even at `C=1` & `12m` ops; `$69.00` at `C=4` & `5m` ops).
> 2. **`$59` Agent Replay** is structurally healthy (`$35.07` Base; `$33.77` Stress `C=4`) because repeat challengers already pass calibration with minimal ops friction.
> 3. **`$49` Arena Challenge** is **ONLY economically defensible if**: (a) it runs inside a **packed Calendar Shuttle (`12/wake`)** or **`C=4` continuous batching** (note: `Velocity Division` must then use a standardized `C=4` contention envelope OR require a `C=1` serial calibration sub-slice — see [`AGENT_ARENA_EVALUATION_STANDARD.md`](./AGENT_ARENA_EVALUATION_STANDARD.md) §2), AND (b) founder handling stays strictly `<= 5 min`. If unbatched `C=1` serial is strictly required for all 60 trials on `$49`, raise Arena Challenge to **`$59`–`$69`** to preserve safety margin!

### 2.6 Zero-Overdraft Working-Capital Architecture & 12-Slot Calendar Shuttle Economics (`[VERIFIED]` Calculation)

A critical working-capital risk exists whenever compute is billed faster than merchant payouts settle:
- **Stripe New-Account First Payout (`[VERIFIED]`, `stripe.com`)**: Mandatory **`7–14` calendar days** hold (cannot be waived).
- **Stripe Steady-State US Payout (`[VERIFIED]`, `stripe.com`)**: **`T+2` business days** after the first payout clears; sudden volume spikes or multi-month delivery promises risk a **`10–50%` rolling reserve**.
- **Modal Billing & Hard Caps (`[VERIFIED]`, `modal.com`)**: Monthly billing with mid-cycle threshold charges, protected by a configurable **Workspace Spend Limit** that immediately halts execution at a hard dollar ceiling.

Switching from uncapped ad-hoc intake to **Hard-Capped `12`-Slot Weekly Calendar Shuttles (`12` runs packed into ONE single GPU wake)** simultaneously eliminates overdraft risk AND slashes cold-wake GPU overhead by **`91%` (`$2.72 → $0.23/run`, or `$0.24` with 5% retry buffer)**:

#### A. Per-SKU Unit Economics Inside a 12-Slot Calendar Shuttle (`12/wake`, Cash-Cleared Gate)

| Shuttle Mode | Offering | Amort. Wake | GPU Pod | Direct Infra | Total Var Cash | Cash Contrib (`%`) | Founder Labor (`@ $150/h`) | **Net After Labor (`$`)** | **Net After Labor (`%`)** |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Shuttle Base** *(`28s/t`, `C=1`, `4m` ops)* | **Arena (`$49`)** | `$0.24` | `$5.71` | **`$6.11`** | `$10.19` | `$38.81` (`79.2%`) | `$10.00` (`4m`) | **`$28.81`** | **`58.8%`** |
| **Shuttle Base** *(`28s/t`, `C=1`, `4m` ops)* | **Replay (`$59`)** | `$0.24` | `$5.71` | **`$6.21`** | `$10.95` | `$48.05` (`81.4%`) | `$10.00` (`4m`) | **`$38.05`** | **`64.5%`** |
| **Shuttle Base** *(`28s/t`, `C=1`, `4m` ops)* | **X-Ray (`$99`)** | `$0.24` | `$5.71` | **`$6.51`** | `$14.40` | `$84.60` (`85.5%`) | `$10.00` (`4m`) | **`$74.60`** | **`75.3%`** |
| **Shuttle Stress `C=1`** *(`45s/t`, `5m` ops)* | **Arena (`$49`)** | `$0.25` | `$9.89` | **`$10.41`** | `$16.15` | `$32.85` (`67.0%`) | `$12.50` (`5m`) | **`$20.35`** ✅ | **`41.5%`** ✅ |
| **Shuttle Stress `C=1`** *(`45s/t`, `5m` ops)* | **X-Ray (`$99`)** | `$0.25` | `$9.89` | **`$10.81`** | `$22.01` | `$76.99` (`77.8%`) | `$12.50` (`5m`) | **`$64.49`** ✅ | **`65.1%`** ✅ |
| **Shuttle Stress `C=4`** *(`45s/t`, `4m` ops)* | **Arena (`$49`)** | `$0.25` | `$3.63` | **`$4.15`** | `$9.89` | `$39.11` (`79.8%`) | `$10.00` (`4m`) | **`$29.11`** ✅ | **`59.4%`** ✅ |
| **Shuttle Stress `C=4`** *(`45s/t`, `4m` ops)* | **Replay (`$59`)** | `$0.25` | `$3.63` | **`$4.25`** | `$10.98` | `$48.02` (`81.4%`) | `$10.00` (`4m`) | **`$38.02`** ✅ | **`64.4%`** ✅ |
| **Shuttle Stress `C=4`** *(`45s/t`, `4m` ops)* | **X-Ray (`$99`)** | `$0.25` | `$3.63` | **`$4.55`** | `$15.75` | `$83.25` (`84.1%`) | `$10.00` (`4m`) | **`$73.25`** ✅ | **`74.0%`** ✅ |

#### B. Per-Shuttle Working-Capital Coverage Ledger (`12` Paid Slots: `3` Arena + `5` X-Ray + `4` Replay)

| Cash-Flow Step (Weekly Cadence: Mon Cutoff → Wed Settlement → Thu Launch) | Exact Amount | Working-Capital Coverage | Shuttle Wall Time |
| :--- | :---: | :---: | :---: |
| **Gross Ticket Sales (`12` hard-capped slots; Avg ARPU `$73.17`)** | `$878.00` | — | — |
| **Less Blended Stripe Fees (`3.425% + $0.30/txn`)** | `-$33.67` | — | — |
| **SETTLED CASH CLEARED IN LAB BANK ACCOUNT (Wednesday, `T+2`)** | **`$844.33`** | **100% cleared BEFORE GPU wake!** | — |
| Outflow — **Base `C=1` Full Shuttle Infra** (`12/wake`, `28s/t`) | `$75.78` (`$68.56` GPU) | **`11.1×` covered by settled cash** | `6.43 hrs` |
| Outflow — **Stress `C=1` Full Shuttle Infra** (`12/wake`, `45s/t`) | `$127.31` (`$118.64` GPU) | **`6.6×` covered by settled cash** | `10.62 hrs` |
| Outflow — **Stress `C=4` Full Shuttle Infra** (`12/wake`, `45s/t`) | `$52.23` (`$43.57` GPU) | **`16.2×` covered by settled cash** | `3.90 hrs` |
| Outflow — **Absolute Circuit-Breaker Ceiling** *(all 12 agents hit `45m` kill-switch)* | `$94.14` GPU | **`9.0×` covered by settled cash** | `9.27 hrs` |
| **Recommended Hard Modal Workspace Spend Limit (Dedicated Lab Virtual Card)** | **`$150.00 / shuttle`** | **Leaves `>= $694.33` untouched cash surplus!** | — |

> **Working-Capital Verdict (`[VERIFIED]` math)**: Even if a launch goes viral (`1,000+` visitors), atomic D1 slot capping stops sales cleanly at Slot `12`, Stripe `payout.paid` clears **`$844.33`** into the dedicated Lab bank *before* Thursday's GPU wake, and Modal's `$150.00` hard Spend Limit guarantees William can **never** suffer a compute overdraft or front personal cash.

---

## 03. Monthly P&L Projections (`10`, `25`, `50`, `100`, and `250` Paid Evaluations / Month)

### 3.1 Blended Revenue Mix & Fixed Operating Expense Assumptions (`[REASONABLE ASSUMPTION]`)

- **Provisional Blended SKU Mix**: `25%` Arena Challenge (`$49`) + `35%` Agent X-Ray (`$99`) + `30%` Agent Replay (`$59`) + `10%` Research Evaluation (`$249`) → **Blended ARPU = `$89.50`**. *(Note: Research Evaluation is Phase 2; during Phase 1 without `$249`, a `30%` Arena / `45%` X-Ray / `25%` Replay mix yields Blended ARPU = `$74.00`, reducing revenue by `~17%` while keeping margins nearly identical).*
- **Volume-Linked Batching**: Realistic GPU wake packing scales organically with order volume (`1.25/wake` @ `10/mo` via twice-weekly batches → `2.0/wake` @ `25/mo` → `3.0/wake` @ `50/mo` → `4.0/wake` @ `100/mo` → `6.0/wake` @ `250/mo`). **Zero `min_containers=1` idle burn** (`$0/mo` idle GPU vs. `$7,315/mo` if left warm 24/7 `[VERIFIED]`).
- **Sponsored Academic Challenge Budget**: `1` free run/mo at `10` vol scaling up to `5` free runs/mo at `250` vol (modeled explicitly as direct compute + founder time).
- **Fixed Monthly Operating Expenses (Cash)**:
  - **Base (`$300/mo`)**: Cloudflare Workers Paid + D1/R2/Domain/Transactional Email (`$35`) + Monitoring/Private GitHub Suite/Backups (`$30`) + Amortized Bookkeeping/Tax Prep (`$125`) + Business General/E&O Liability Insurance reserve (`$110`).
  - **Conservative Stress (`$450/mo`)**: Base plus `+50%` legal/compliance/extra cloud tooling reserve.
- **Fixed Monthly Governance Time**: **`4.0 hours/month`** (`$600/mo` imputed @ `$150/hr`) for routine suite health monitoring, accounting check-in, and batch oversight on top of per-order handling minutes.

### 3.2 Base Case Monthly P&L (`28s/trial`, `C=1` Serial `60t`, `3%` Refunds, `5.2m` Avg Ops, `$300/mo` Fixed OpEx)

| Paid Evals / Mo | Batch / Wake | **Gross Revenue** | **Direct Infra Exp.** | **Other Var Cash** *(Stripe+Ref+Adm)* | **Contribution Margin (`$`)** | **CM `%`** | Sponsored Acad. Cost | **Fixed Cash OpEx** | **Cash Net Profit** | **Cash Margin `%`** | Total Founder Hrs | Imputed Labor (`@$150/h`) | **Economic Net Profit** |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **`10`** | `1.25` | `$895.00` | `$85.08` | `$71.34` | `$738.57` | `82.5%` | `$8.26` | `$300.00` | **`$430.31`** | `48.1%` | `5.0 hrs` | `$742.50` | **`-$312.19`** |
| **`25`** | `2.00` | `$2,237.50` | `$191.31` | `$178.36` | `$1,867.83` | `83.5%` | `$14.81` | `$300.00` | **`$1,553.02`** | `69.4%` | `6.3 hrs` | `$950.00` | **`+$603.02`** |
| **`50`** | `3.00` | `$4,475.00` | `$361.22` | `$356.72` | `$3,757.06` | `84.0%` | `$20.78` | `$300.00` | **`$3,436.27`** | `76.8%` | `8.6 hrs` | `$1,287.50` | **`+$2,148.77`** |
| **`100`** | `4.00` | `$8,950.00` | `$701.05` | `$713.44` | `$7,535.52` | `84.2%` | `$26.76` | `$300.00` | **`$7,208.76`** | `80.5%` | `13.0 hrs` | `$1,950.00` | **`+$5,258.76`** |
| **`250`** | `6.00` | `$22,375.00` | `$1,699.12` | `$1,783.59` | `$18,892.29` | `84.4%` | `$32.26` | `$300.00` | **`$18,560.03`** | `82.9%` | `26.1 hrs` | `$3,912.50` | **`+$14,647.53`** |

### 3.3 Conservative Stress Monthly P&L (`45s/trial`, `C=1` Serial `60t`, `6%` Refunds, `12.5m` Avg Ops, `$450/mo` Fixed OpEx)

| Paid Evals / Mo | Batch / Wake | **Gross Revenue** | **Direct Infra Exp.** | **Other Var Cash** *(Stripe+Ref+Adm)* | **Contribution Margin (`$`)** | **CM `%`** | Sponsored Acad. Cost | **Fixed Cash OpEx** | **Cash Net Profit** | **Cash Margin `%`** | Total Founder Hrs | Imputed Labor (`@$150/h`) | **Economic Net Profit** |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **`10`** | `1.25` | `$895.00` | `$129.40` | `$101.33` | `$664.27` | `74.2%` | `$12.19` | `$450.00` | **`$202.08`** | `22.6%` | `6.3 hrs` | `$942.00` | **`-$739.92`** |
| **`25`** | `2.00` | `$2,237.50` | `$301.08` | `$253.32` | `$1,683.10` | `75.2%` | `$22.60` | `$450.00` | **`$1,210.51`** | `54.1%` | `9.6 hrs` | `$1,440.00` | **`-$229.49`** |
| **`50`** | `3.00` | `$4,475.00` | `$579.73` | `$506.64` | `$3,388.62` | `75.7%` | `$32.40` | `$450.00` | **`$2,906.22`** | `64.9%` | `15.0 hrs` | `$2,250.00` | **`+$656.22`** |
| **`100`** | `4.00` | `$8,950.00` | `$1,137.05` | `$1,013.29` | `$6,799.66` | `76.0%` | `$42.20` | `$450.00` | **`$6,307.46`** | `70.5%` | `25.6 hrs` | `$3,840.00` | **`+$2,467.46`** |
| **`250`** | `6.00` | `$22,375.00` | `$2,786.58` | `$2,533.22` | `$17,055.20` | `76.2%` | `$51.51` | `$450.00` | **`$16,553.69`** | `74.0%` | `57.0 hrs` | `$8,550.00` | **`+$8,003.69`** |

---

## 04. Key Financial Thresholds & Uncomfortable Truths

1. **Cash Break-Even Is Tiny (`5–7` Paid Evals/Month, `[VERIFIED]` from model)**: Because Modal scales to `$0` idle and Cloudflare fixed OpEx is tiny (`$300–$450/mo`), AGENT ARENA turns cash-flow positive at just **~`5` orders/month** in Base (`$73.86` avg contribution) and **~`7` orders/month** in Stress (`$66.43` avg contribution). It is almost impossible to lose out-of-pocket cash once running.
2. **True Economic Break-Even (Paying William `$150/hr` for His Time) Is `17–32` Paid Evals/Month (`[VERIFIED]` from model)**:
   - At **`10` orders/mo**, Cash Net is `$430/mo` (Base) or `$202/mo` (Stress) — **economically negative (`-$312` to `-$740/mo`)** once William's `5–6.3 hrs/mo` of fixed governance + handling is priced fairly! At `10` orders/mo, AGENT ARENA is a fun funded hobby, *not* a meaningful commercial laboratory.
   - At **`25` orders/mo**, Base crosses into genuine economic profit (`$1,553/mo` cash; **`+$603/mo` above `$150/hr` imputed labor**; only `6.3 hrs/mo` total founder time).
   - At **`50–100` orders/mo**, Base becomes a dream independent lab: **`$3,436–$7,209/mo` cash net** requiring only **`8.6–13.0 hours/month`** (`~2–3 hrs/week`!) — leaving William `92%+` of his workweek for art, HCI research, and creative direction!
   - At **`250` orders/mo**, Base generates **`$18,560/mo` cash net** (`$222.7K/yr` annualized), easily funding a part-time benchmark operations contractor (`$3k–$4k/mo`) so William's hands-on ops time drops near **zero** (`[REASONABLE ASSUMPTION]`).
3. **One Subtle Seasonal Cost Not in Monthly OpEx — Private Holdout Suite Rotation (`[REASONABLE ASSUMPTION]`)**:
   - Rotating `20` hidden EvalPlus tasks every 90–180 days takes roughly **`25–40` engineering hours per rotation** (`$3,750–$6,000` imputed value if done by William, or `$2,000–$3,500` paid to a vetted contract benchmark author).
   - At `50–100` orders/mo (`$10.3K–$21.6K` quarterly cash net), quarterly suite rotation is comfortably self-funded (`10%–25%` of quarterly cash profit). At `< 25` orders/mo, **rotate only every 6 months** (or retire/replace `5` tasks/quarter instead of all `20`) to protect founder bandwidth.
4. **Hard Margin Guardrails Before Launching `$49` Arena Challenge**:
   - Enforce **`150s` per-trial timeout** and **`45-minute` per-submission GPU ceiling** (`$7.62` max active GPU cap) so Worst-Case Meltdown (`$22.13` infra) is physically impossible!
   - Run `$49` Arena Challenge on **`C=4` batched slots** (cutting Stress GPU cost by `54%`, from `$11.63` → `$5.37`) OR price `C=1` serial Arena Challenge at **`$59–$69`**.
   - Never subsidize unlimited failed re-runs: **1 free automated retry** for customer container crashes; subsequent retries require a fresh ticket.

Next: Examine the scientific credibility, statistical significance, and 8-division framework in **[`AGENT_ARENA_EVALUATION_STANDARD.md`](./AGENT_ARENA_EVALUATION_STANDARD.md)**.
