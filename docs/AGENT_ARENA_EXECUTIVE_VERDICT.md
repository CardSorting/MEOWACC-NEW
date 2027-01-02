<!-- [LAYER: UI] -->
<!-- [DOC-VERSION: v1.0.0] -->
# HEAV3NS — AGENT ARENA (`MA-002`)
## Commission 002 Executive Verdict, Feature Cut List & Risk Register

**Commission:** COMMISSION 002 — `PROJECT PIERCE THE THRONE` (Phase 9 Final Deliverable)  
**Prepared for:** MAJO (Office of the Ceremonial CEO) & William (Founder, HEAV3NS)  
**Prepared by:** Deputy Gemini  
**Companion Master Strategy:** [`AGENT_ARENA_COMMERCIALIZATION_STRATEGY_v2.0.0.md`](./AGENT_ARENA_COMMERCIALIZATION_STRATEGY_v2.0.0.md)  
**Authorization Boundary:** Research and planning only. *Zero infrastructure deployed, zero expenditure initiated, zero payments accepted.*

---

## 01. Final Executive Recommendation

### **VERDICT: CONDITIONAL GO — Authorize Phase 0 Demand & Ops Validation ONLY (`<= $150` GPU, `<= 12 hrs`, `3 Weeks`); DO NOT Commission Phase 1 Engineering Until Paid Pre-Order & Founder-Time Gates Clear.**

MAJO's reframing of AGENT ARENA — from *"a `$100` leaderboard ticket"* (`v1.0.0`) to **"an independent AI agent performance testing laboratory (`AGENT XRAY` + `AGENT REPLAY`) presented as a competitive arcade (`AGENT ARENA` + `MA-001 MEOWACC`)"** (`v2.0.0`) — **materially strengthens commercial viability on every axis**:

1. **Solves the Real Buyer Objection (`[VERIFIED]` capability + `[REASONABLE ASSUMPTION]` demand)**: Teams hesitate to pay `$100` to risk public embarrassment on a young leaderboard. They *readily* justify `$99` privately to pinpoint `$1,800–$9,500/month` in KV prefix thrashing, context duplication, and silent failure waste — proven empirically when our own `v6` proxy caught **two real bugs inside `heav3ns-micro v1.1.54`** (`4` failover `HTTP 403`s + `3/60` prefix-drift trials) and our real `v2→v3` history caught a **`-11.1 pp` accuracy regression (`pass^3` cut in half!)** masked by faster latency ([`AGENT_XRAY_SAMPLE_REPORT.md`](./AGENT_XRAY_SAMPLE_REPORT.md), [`AGENT_REPLAY_SAMPLE_REPORT.md`](./AGENT_REPLAY_SAMPLE_REPORT.md)).
2. **Exceptional Cash Unit Economics — With One Decisive Caveat (`[VERIFIED]` math in [`AGENT_ARENA_UNIT_ECONOMICS.md`](./AGENT_ARENA_UNIT_ECONOMICS.md))**:
   - **Cash break-even is just `5–7` paid evaluations/month** (`$300–$450/mo` fixed Cloudflare/bookkeeping/insurance OpEx; `$0/mo` idle Modal GPU).
   - At **`50–100` paid evaluations/month** (Base blended ARPU `$89.50`, `<= 5.2 min/order`), AGENT ARENA generates **`$3,436–$7,209/month` cash net (`76.8%–80.5%` net cash margin)** while consuming only **`8.6–13.0 hours/month`** (`~2–3 hrs/week`!) — yielding **`$584/hr`** for William's time and leaving `92%+` of his calendar free for art, HCI research, and creative direction.
   - **THE DECISIVE CAVEAT (Founder Labor Is `5×` More Sensitive Than GPU Cost!)**: If manual handling creeps to **`30 min/order`**, economic profit at `100` orders/mo turns **NEGATIVE (`-$291/mo`)** and `$49` Arena Challenge loses **`-$57.45/order`** after labor in Meltdown! **Automation discipline (`<= 5.0 min/order`) is non-negotiable.**
3. **Zero-Overdraft Calendar Shuttles & Self-Serve CLI/API (`[VERIFIED]` Stripe/Modal Architecture)**: All three core SKUs (`$49` Arena, `$99` X-Ray, `$59` Replay) execute the **exact same 60-trial `v6` Modal backend** inside **hard-capped Weekly Calendar Shuttles (`12` slots/week; Monday cutoff → Stripe `T+2` Wednesday settlement → Thursday automated launch; inaugural Shuttle `#01` scheduled Day `16` to clear Stripe's mandatory `7–14` day new-account hold)**. Packing `12` runs into one wake slashes cold-start waste by `91%` (`$2.72 → $0.23/run`), guarantees **`6.6×–16.2×` settled cash coverage (`$844.33` cleared in bank before `$52–$127` GPU spend)**, prevents viral 1,000-order overdrafts via atomic D1 slot limits + Modal's `$150` hard Spend Limit, and stays 100% self-serve via the lightweight `arena` CLI/API — zero subscriptions, zero pager, instant vacation mode.
4. **Scientific & Cultural Moat (`[VERIFIED]` + `[SPECULATIVE]`)**: Pairing `44`-proof kernel isolation, honest statistical tie reporting (`MDE ~8.1 pp`), and open-sourced retired suites with the unapologetically charming **`MA-001 MEOWACC` / *Pierce the Throne*** arcade identity creates a position neither `$100k+` corporate labs (`Scale SEAL`) nor free DIY academic repos (`SWE-bench` / `Harbor`) can easily imitate.

---

## 02. Ruthless Feature Cut List (Protecting William's Retirement!)

Per Commission 002's final directive (*"Recommend removing any feature that substantially increases operational responsibility without demonstrating corresponding customer value. The founder has completed his engineering campaign. Do not accidentally commission another one."*), Deputy Gemini recommends **explicitly cutting or deferring** the following **10 scope traps**:

| # | Feature / Scope Temptation | Why It Looks Appealing | Operational Trap / Hidden Cost | **Verdict** |
| :-: | :--- | :--- | :--- | :---: |
| **1** | **`$249` 60-Task Research Suite & BYOK Frontier Proxy in Launch MVP** | High `$249` ARPU (`$195` net after labor) | Authoring `40` new gold-verified EvalPlus tasks + BYOK multi-provider key vault = **`60–100+` hours of fresh engineering** *before* demand is proven! | **CUT FROM PHASE 1** *(Defer to Phase 2 funded strictly by Phase 1 profits)* |
| **2** | **Subscriptions, Monthly Credits & Enterprise PO/MSA Billing** | "Predictable MRR" dogma | Creates churn-support overhead, unused-credit disputes, custom legal redlines, and continuous availability obligations. | **CUT PERMANENTLY AT LAUNCH** *(Pay-per-evaluation via Stripe Checkout only)* |
| **3** | **Real-Time / On-Demand GPU Execution (`< 30 min` SLA)** | Instant gratification for customers | Forces `1/wake` cold starts (`+$2.04/order` wasted) OR `24/7` warm GPU burn (`$7,315/mo`!) AND puts William on pager duty. | **CUT PERMANENTLY** *(Strict async `24–48h` scheduled batch windows only!)* |
| **4** | **Custom Customer Dockerfile Debugging & Private Slack Support** | "High-touch customer love" | Single 45-min debug session wipes out profit of `1.4` X-Ray sales and shatters the `<= 5 min/order` ceiling. | **CUT PERMANENTLY** *(Mandatory local `arena-check` CLI + 1 automated crash retry; zero custom debugging)* |
| **5** | **Custom Animated Videos / Bespoke Hand-Drawn Art Per Challenger** | Maximum arcade flair | Turns every `$49` order into hours of creative labor, destroying scalability. | **CUT PER-ORDER** *(100% deterministic SVG Challenger Cards; custom art ONLY for Season Champions at William's whim)* |
| **6** | **All 8 Divisions on Day 1 Without Proxy Tool Parsing** | Complete division table | `heav3ns-micro` emitted `tool_calls = 0` in v6 (`[VERIFIED]` gap); launching *Recovery* & *Endurance* with missing tool metrics undermines lab credibility. | **DEFER DIVISIONS 5 & 6** until the `~16–22 hr` proxy-level `role: "tool"` + chunk-duplication upgrade ships in Phase 1 |
| **7** | **Running `$49` Arena Challenge on Unbatched `C=1` Serial GPUs** | Purest `C=1` latency on `$49` tier | Under `45s/trial` Stress + `12m` ops, `$49` `C=1` yields just **`$1.11` (`2.3%`)** net after labor (`[VERIFIED]`). | **CUT `C=1` ON `$49`** *(Run `$49` Arena at `C=4` continuous batching -> `$24.87` net after `5m` labor, OR raise `C=1` Arena price to `$59–$69`!)* |
| **8** | **Quarterly 20-Task Full Suite Replacement at `< 50` Orders/Mo** | Rapid anti-contamination rotation | `25–40 hrs` of task authoring every 90 days eats all profits at low volume (`10–25` orders/mo). | **CUT FULL 90-DAY ROTATION AT LOW VOLUME** *(Retire/replace `5` tasks/quarter or rotate full `20` every 6 months until `>= 50` orders/mo funds a contract author)* |
| **9** | **Recurring Weekly Research Newsletter / Mandatory Editorial Calendar** | Content marketing flywheel | Turns William's creative joy into an unwanted weekly publishing treadmill. | **CUT SCHEDULED CADENCE** *(Publish `0–2` pieces/quarter strictly when interesting data & creative inspiration align)* |
| **10** | **Customer-Uploaded Custom Private Datasets (Phase 1)** | Enterprise customization | Breaks standardized grading security (`44`-proof sandbox) and invites bespoke QA/consulting requests. | **CUT FROM PHASE 1 & 2** *(Standardized sealed suites only)* |

---

## 03. Unresolved Risks & Required Pre-Launch Mitigations

Even with a clean Phase 0 pass, **six material risks** remain unresolved and must be actively managed:

| # | Unresolved Risk | Severity | Classification | Mitigation / Hard Stop |
| :-: | :--- | :---: | :---: | :--- |
| **1** | **Unproven External Willingness to Pay (`$49–$99`)** | **HIGH** | `[REASONABLE ASSUMPTION]` | **Solved strictly by Phase 0**: require `>= 10` real card-backed pre-orders from `>= 8` independent orgs before writing one line of Phase 1 portal code. |
| **2** | **Support & Onboarding Time Exceeding `5.0 min/order`** | **HIGH** | `[REASONABLE ASSUMPTION]` | Mandatory local `arena-check` preflight gate; explicit "No Dockerfile Debugging" checkout agreement; **automatic intake pause kill-switch** if trailing 30-day average exceeds `10.0 min/order`. |
| **3** | **Proxy Telemetry Gaps (`role: "tool"` & Context Duplication)** | **MEDIUM** | `[VERIFIED]` | Confirmed in `v6` JSON (`heav3ns-micro` reported `0` ATIF tool calls). Requires `~16–22 hrs` of proxy-level OpenAI message parsing in `metering-proxy.mjs` during Phase 1 so X-Ray works identically on 100% of black-box external agents. |
| **4** | **Resident Boss Conflict-of-Interest Skepticism** | **MEDIUM** | `[REASONABLE ASSUMPTION]` | Enforced via the 6-point COI Firewall ([`AGENT_ARENA_EVALUATION_STANDARD.md`](./AGENT_ARENA_EVALUATION_STANDARD.md) §5): frozen immutable boss digest, zero mid-season patching, public disclosure of `MEOWACC`'s own defects, and open-source retirement of finished Season suites. |
| **5** | **Legal & Contest Compliance for *Pierce the Throne* Refund Bounty** | **MEDIUM** | `[REASONABLE ASSUMPTION]` | Do NOT advertise cash prizes or fee-refund contests publicly until a flat-fee legal review (`~$300–$500`) confirms skill-contest / commercial rebate compliance and publishes official terms. |
| **6** | **Pathological External Containers (Security Escape or Runaway GPU Bill)** | **MEDIUM** | `[REASONABLE ASSUMPTION]` | Already heavily mitigated by `v6` `benchagent` (`uid=10001`), `network_mode: none`, `EACCES` kernel proofs, and `setrlimit` caps (`[VERIFIED]`); add hard **`150s`/trial** and **`45-min` total GPU wall-clock** kill switches plus image size cap (`<= 2 GiB`). |
| **7** | **Viral-Spike Working-Capital Overdraft (Pre-Paid Compute vs. Stripe Payout Delay)** | **LOW (ARCHITECTURALLY NEUTRALIZED)** | `[VERIFIED]` | Neutralized by **Hard-Capped Calendar Shuttles (`12` slots/shuttle via atomic D1 `WHERE reserved < capacity`)**, **`payout.paid` cash-cleared execution gate** (`Day 16` for Shuttle `#01`, weekly `Mon cutoff → Wed T+2 → Thu launch` steady-state), dedicated Lab checking + virtual debit card, and hard **`$150` Modal Workspace Spend Limit** (`6.6×–16.2×` cash coverage). |

---

## 04. Immediate Next Step Decision for MAJO & William

Commission 002 presents **three clean, low-regret choices** for William:

- **Option 1 (Recommended — Conditional Go)**: **Authorize Phase 0 ONLY** (`$150` max Modal budget, `12.0 hrs` strict founder time cap, `3` weeks, zero MVP code). Run `>= 8` independent agents via batched concierge runs, deliver automated X-Ray reports, and measure real card-backed pre-orders across Arena (`$49`), X-Ray (`$99`), and Replay (`$59`). Advance to Phase 1 **only** if all 5 Phase 0 gates pass.
- **Option 2 (Zero-Ops Prestige Path)**: **Decline commercialization entirely.** Open-source the `v6.0.0` OS-sandboxed harness + run a one-time `8`-agent public showcase study (`$100` one-off GPU spend), publish *"What We Learned X-Raying 8 Coding Agents on Blackwell"*, and keep William's calendar `100%` devoted to art, `MEOW/ACC`, and independent research with zero commercial customers.
- **Option 3 (Do Not Recommend)**: Build Phase 1 MVP portal/Stripe/60-task suite right now without Phase 0 paid pre-order proof. *(Violates founder-time protection and risks `3–5` weeks of unvalidated engineering).*

---

## 05. Formal Zero-Deployment & Governance Attestation

Under the explicit final directive of **COMMISSION 002 (`PROJECT PIERCE THE THRONE`)**, Deputy Gemini formally attests that during execution of this commission:
- **Zero** cloud infrastructure or Modal containers were deployed or woken.
- **Zero** dollars of GPU, Stripe, domain, legal, or third-party expenditure were initiated.
- **Zero** payments or pre-orders were accepted or configured.
- **Zero** private research or internal customer data was published externally.
- **Zero** external challenger submissions were executed.
- **Zero** production services or application code changes were implemented.
- **[`AGENT_ARENA_COMMERCIALIZATION_STRATEGY_v1.0.0.md`](./AGENT_ARENA_COMMERCIALIZATION_STRATEGY_v1.0.0.md)** was preserved completely intact alongside this `v2.0.0` dossier.

---

*End of Commission 002 Dossier. Awaiting MAJO & William's authorization decision on Option 1 (Phase 0) vs. Option 2 (Open-Source Research Only).*
