<!-- [LAYER: UI] -->
<!-- [DOC-VERSION: v1.0.0] -->
# HEAV3NS — AGENT ARENA (`MA-002`)
## Phase 0 Commercial Demand & Operational Feasibility Validation Plan

**Commission:** COMMISSION 002 — `PROJECT PIERCE THE THRONE` (Phase 8 Deliverable)  
**Parent Strategy:** [`AGENT_ARENA_COMMERCIALIZATION_STRATEGY_v2.0.0.md`](./AGENT_ARENA_COMMERCIALIZATION_STRATEGY_v2.0.0.md)  
**Authorization Boundary:** Validation plan design only. *Zero GPU spend, zero Stripe payment links, zero outreach, and zero external evaluations initiated under this commission.*

---

## 01. Critical Reassessment of Provisional Phase 0 Constraints

MAJO directed Deputy Gemini to critically test whether the provisional Phase 0 constraints (`$150` GPU budget, `12 hours` founder involvement, `3 weeks`, `>= 8` independent challengers, `>= 10` paid pre-orders, no MVP before proof) are realistic or require surgical revision.

### Constraint-by-Constraint Stress Test (`[VERIFIED]` + `[REASONABLE ASSUMPTION]`)

| Provisional Constraint | Empirical Audit | Verdict | Recommended Adjustment (If Needed) |
| :--- | :--- | :---: | :--- |
| **Max GPU Budget: `$150`** | Running **`8–10` external challengers** (`60` trials each, `45s/trial` conservative stress) packed into **`3` scheduled batch wakes (`3–4` runs/wake)** costs **`$8.90–$10.40`/run** (`C=1` serial) or **`$5.10`/run** (`C=4`), totaling **`$55–$105`** — leaving `$45–$95` safety buffer for `2` warmups/retries (`[VERIFIED]` from [`AGENT_ARENA_UNIT_ECONOMICS.md`](./AGENT_ARENA_UNIT_ECONOMICS.md)). | **✅ REALISTIC** | **Keep `$150` hard cap.** Enforce a Modal billing alert at `$100` and hard stop at `$150`. |
| **Max Founder Involvement: `12 Hours`** | **⚠️ HIGHEST RISK OF BLOW-UP!** Without `arena-check` CLI built yet, manually debugging 8 strangers' broken Dockerfiles could consume `15–25 hours` by itself — violating `12 hrs` before Week 2 ends (`[REASONABLE ASSUMPTION]`). | **⚠️ TIGHT — ONLY VIABLE WITH STRICT RULES** | **Keep `12.0 hrs` cap by enforcing the "Zero-Debugging Concierge Rule"**: invite ONLY agents with existing standard CLI/OpenAI-endpoint adapters (e.g., `Aider`, `OpenHands`, `Goose`, `Codex CLI`, `Claude Code` OpenAI-compat, `Cline`, `SWE-agent`, indie Rust/Python CLIs) + provide ONE copy-paste `30`-line `Dockerfile` template. If a challenger fails a 3-minute smoke boot, politely skip them — NEVER spend >15 min debugging someone else's image! |
| **Duration: `3 Weeks`** | Enough time for Week 1 setup + outreach, Week 2 Founding Wave execution + public X-Ray showcase, and Week 3 pre-order push. Note: Enterprise teams often take `2–4` weeks to expense even `$99`, whereas indie/startup founders decide in `24–72` hours (`[REASONABLE ASSUMPTION]`). | **✅ REALISTIC** *(for startups/indies)* | **Keep `3` weeks** (`21` calendar days) to enforce urgency and prevent indefinite drifting. |
| **Completed Independent Challengers: `>= 8`** | To get **`8` completed** non-affiliated external agents in 21 days, funnel math (`~35%` response × `~65%` working container = `~23%` completion) requires contacting **`30–40` targeted harness teams** on Day 2–3 (`[REASONABLE ASSUMPTION]`). | **✅ ACHIEVABLE** *(if we include `4–5` public OSS harnesses we can run directly from pinned official releases + `3–4` founder-submitted external teams!)* | **Clarify Independence Rule**: Count **at least `5` external founder-submitted agents** (requiring real human onboarding proof!) + up to **`3` canonical independent open-source harnesses** (`Aider`, `SWE-agent`, `Goose`, etc.) pinned from official public releases = `>= 8` non-HEAV3NS agents proving real ecosystem diversity AND operational compatibility! |
| **Paid External Pre-Orders: `>= 10`** | **Hardest & Most Important Gate!** Getting `10` distinct non-affiliated organizations to put a real credit card down (`$49`, `$59`, or `$99` refundable pre-order) *before* a portal exists is a genuinely high bar — which is **precisely why it prevents building an unwanted product!** (`[REASONABLE ASSUMPTION]`). | **✅ KEEP STRICT — SPLIT BY SKU!** | **Keep `>= 10` paid external pre-orders from `>= 8` distinct non-affiliated organizations** (so one friendly angel buying 10 tickets cannot fake market demand!). Track **Arena (`$49`)**, **X-Ray (`$99`)**, and **Replay (`$59`)** demand separately! |

---

## 02. Measuring Demand Separately Across All Three Services

A fatal mistake in Phase 0 would be lumping all pre-orders into one generic button and never learning *which* product customers actually value.

### Anti-Vanity Counting Rules (Strictly Enforced)

| Signal Type | Counts Toward Paid Demand Gate? | How It Is Recorded |
| :--- | :---: | :--- |
| **Actual Stripe Payment / Card-Authorized Pre-Order** *(fully refundable if Phase 1 is not authorized!)* | **YES (`1.0×`)** | Tagged by exact SKU (`ARENA_49`, `XRAY_99`, `REPLAY_59`) + organization domain |
| **Written Corporate PO / Signed Invoice Commitment** *(from verifiable B2B domain)* | **YES (`1.0×`, capped at `3` of `10`)** | Must specify SKU, price, and target evaluation month |
| Free Local Calibration downloads / CLI runs | **NO (`0×`)** | Tracked separately as top-of-funnel interest only |
| Waitlist emails / "Notify Me" signups | **NO (`0×`)** | Explicitly excluded from demand proof |
| X/Twitter likes, HN upvotes, GitHub stars, Discord "cool idea!" comments | **NO (`0×`)** | Explicitly excluded from demand proof |
| Friends, family, or HEAV3NS-affiliated projects | **NO (`0×`)** | Explicitly excluded from independent demand proof |

### Three-Door Calendar Shuttle Pre-Order Test Structure (Static Landing Page Only — Zero Backend Build!)

Publish ONE static showcase page (using existing `MEOW/ACC` static assets + links to the real `heav3ns-micro` & `bare-swe-loop` X-Ray reports + Founding Wave results) offering **hard-capped `Shuttle #01` calendar slots (`12` max seats, scheduled 16+ days after opening so Stripe's mandatory `7–14` day new-account first payout clears 100% into the dedicated Lab bank before a single paid GPU second runs!)** across **three separate refundable pre-order doors**:

1. **Door A — `AGENT ARENA` (`$49` · Shuttle `#01` Slot)**: *"Public Season 1 competitive evaluation, Division qualification, shareable Challenger Card, and Pierce the Throne eligibility — runs on scheduled Blackwell Shuttle `#01`."*
2. **Door B — `AGENT XRAY` (`$99` · Shuttle `#01` Slot)**: *"Private 60-trial engineering diagnostics report exposing prefix breaks, context duplication, token waste, and overfitting — private by default, optional `$0` public publish."*
3. **Door C — `AGENT XRAY + REPLAY BUNDLE` (`$149` Pre-Order = `$99` X-Ray on Shuttle `#01` + `$59` Replay on Shuttle `#02`, OR standalone `$59` Replay slot for Founding Wave participants!)**: *"Directly tests whether teams who just saw their Founding Wave X-Ray immediately pay `$59` to reserve a Shuttle `#02` slot to verify their Release B fixes!"*

> **Zero-Overdraft & Anti-Spike Protection in Phase 0 (`[VERIFIED]` Stripe/Modal Guardrail)**:
> - Set Stripe Payment Link inventory caps directly to **`12` total seats** for Inaugural `Shuttle #01` (preventing viral overselling even before building the Phase 1 D1 atomic lock!).
> - Do **NOT** execute any paid Shuttle `#01` run until Stripe's `payout.paid` clears into the dedicated HEAV3NS Lab account (`Day 14–16`), and enforce a hard **`$150` Modal Workspace Spend Limit** on a dedicated Lab virtual card.
> - Once Phase 1 is authorized, steady-state Stripe settlement drops to **`T+2` business days** (`[VERIFIED]`), allowing weekly **Thursday Shuttles (Monday cutoff → Wednesday settlement → Thursday automated launch)** via the self-serve `arena` CLI/API!

> **Why Offering Standalone `$59` AGENT REPLAY to the 8 Founding Wave Teams Is Pure Genius (`[REASONABLE ASSUMPTION]`)**: The `8` Founding Wave teams receive their initial baseline evaluation & X-Ray **free** (generating credible public data + proving our operational workflow). Immediately inside their Founding Wave X-Ray report — right underneath the 2–3 real bugs we just caught in their agent — sits a single line: *"Shipped a fix? Reserve a **`$59` AGENT REPLAY** to verify your Release B delta."* If **`>= 3` of `8` Founding Wave teams** immediately pull out a card for `$59` Replay, **repeat-purchase product-market fit is empirically proven!**

### Diagnostic Interpretation of Phase 0 Demand Mix

| Observed Paid Mix (Assuming `>= 10` Total Paid Pre-Orders) | Strategic Conclusion for Phase 1 MVP |
| :--- | :--- |
| **`>= 6` X-Ray (`$99`) + Replay (`$59`), `< 3` Arena (`$49`)** | **Diagnostics-First Laboratory**: Drop `$49` standalone Arena from MVP completely! Launch solely with `$99` X-Ray (with `$0` optional public listing) + `$59` Replay. Higher ARPU (`$79–$99`), zero `$49` margin compression! |
| **`>= 6` Arena (`$49`), `< 3` X-Ray (`$99`)** | **Arcade-First Competition**: Customers want the public badge/rivalry more than deep diagnostics. Require `C=4` batching on `$49` (or test `$59` floor) and skip building expensive custom X-Ray narrative reports. |
| **Balanced (`>= 3` Arena, `>= 4` X-Ray, `>= 3` Replay)** | **Full 3-Experience Lab-Arcade**: Authorize the streamlined 3-SKU Phase 1 MVP on the unified 60-trial pipeline. |
| **`< 10` Paid Pre-Orders Total** | **NO-GO ON COMMERCIAL MVP**: Refund 100% of pre-orders cleanly, publish the Founding Wave findings as a prestigious open-source HEAV3NS research paper, and **preserve William's retirement with zero ongoing ops debt!** |

---

## 03. Strict 12.0-Hour Founder Time Budget (3-Week Execution Calendar)

Every minute of William's `12.0-hour` cap is accounted for upfront. **No custom portal code, no database migrations, no Stripe webhooks, no custom art commissions during Phase 0.**

| Week | Task Block | Exact Scope (Zero Creep) | Founder Time Budget | GPU Spend Budget |
| :---: | :--- | :--- | :---: | :---: |
| **Week 1** *(Days 1–7)* | **1. Static Showcase & 3 Payment Links** | Publish 1 static `/arena` teaser page + specimen X-Ray/Replay reports + 3 Stripe Payment Links (marked clearly *"Refundable Season 1 Pre-Order"*). | `2.5 hrs` | `$0` |
| **Week 1** *(Days 3–7)* | **2. Targeted Founding Wave Outreach** | Send concise, personal notes to `25–35` AI agent startup CTOs & OSS harness maintainers offering a **free verified 60-trial X-Ray** (`0` marketing fluff; attach our own `heav3ns-micro` bug-catch proof). | `2.5 hrs` | `$0` |
| **Week 2** *(Days 8–14)* | **3. Founding Wave Batched Execution (`>= 8` Agents)** | Intake standardized OCI/CLI harnesses (strict 15-min intake cap per team; skip broken images!). Execute all `8–10` agents in **`2–3` batched Modal wakes** via existing `v6` harness scripts. | `3.5 hrs` | **`$65–$115`** |
| **Week 2** *(Days 12–14)* | **4. Deliver Reports & Measure Operational Drag** | Run automated Markdown X-Ray exporter on each agent's JSON; email private reports + **`$59` Replay offer**; log **exact wall-clock minutes spent per agent** to test the `<= 5 min/order` feasibility! | `1.5 hrs` | `$0` |
| **Week 3** *(Days 15–21)* | **5. Public Showcase & Pre-Order Close** | Publish consenting Founding Wave results + 1 concise technical post (*"What We Found X-Raying 8 Real Coding Agents on Identical Blackwell GPUs"*); tally paid pre-orders across all 3 doors & hold formal Go/No-Go review. | `2.0 hrs` | `$0–$35` *(optional 1–2 replay runs)* |
| — | **PHASE 0 TOTALS** | **Full market + operational stress test** | **`12.0 hrs` MAX** | **`<= $150` MAX** |

---

## 04. Dual Phase 0 Exit Gates (Demand AND Operational Feasibility)

Phase 1 MVP engineering is authorized **ONLY IF ALL FIVE GATES PASS SIMULTANEOUSLY** on Day 21:

1. **Supply & Technical Credibility Gate**: **`>= 8` independent non-HEAV3NS agents** complete the 60-trial `v6` OS-sandboxed run with `0` HEAV3NS security breaches and `< 5%` infrastructure error rate.
2. **Paid Demand Gate**: **`>= 10` paid external pre-orders** from **`>= 8` distinct non-affiliated organizations** (zero vanity signups counted), yielding `>= $600` in real card-backed pre-order revenue.
3. **Diagnostic Pull Gate**: At least **`4` of the `10+` paid pre-orders** are for **`AGENT XRAY ($99)`** or **`AGENT REPLAY ($59)`** (confirming willingness to pay for diagnostics/regression rather than one-off novelty only).
4. **Operational Feasibility Gate (Protecting William)**: Exclude one-time Phase 0 setup; **observed marginal manual handling time on the last `4` Founding Wave agents averages `<= 12 minutes/agent`** (demonstrating that adding the automated `arena-check` CLI + webhook queue in Phase 1 will realistically bring steady-state handling down to **`<= 5.0 min/order`**).
5. **Compute Cost Gate**: Measured average direct Modal GPU cost across the `>= 8` real external agents averages **`<= $11.00 / 60-trial run`** (confirming external agents are not systematically hitting pathological `75s+` timeout meltdowns).

**If ANY gate fails**: Issue immediate 100% refunds on any collected pre-orders, close the commercial experiment cleanly with total sunk cost `<= $150` + `12 hrs`, and walk away with a killer open-source benchmark study and zero ongoing obligations!

Next: Read the consolidated final recommendation, ruthless Feature Cut List, and zero-deployment attestation in **[`AGENT_ARENA_EXECUTIVE_VERDICT.md`](./AGENT_ARENA_EXECUTIVE_VERDICT.md)**.
