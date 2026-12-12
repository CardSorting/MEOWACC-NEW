<!-- [LAYER: UI] -->
# MEOW/ACC Brokered-Data Monetization Strategy (Terminal Lock-In Model)

## 1. Strategic Thesis: Bloomberg Terminal Lock-In, Never Bulk Data Dumps

Raw token leaderboards publish surface volume for free because they monetize attention or inference brokerage.

**MEOW/ACC Verified Velocity Rankings** sit on scarce, runtime-verified engineering execution telemetry—end-to-end turn latency waterfalls (`p50`/`p95`/`p99`), verified diff ship rates, prompt-cache discipline, parallel tool efficiency, true cost per shipped run, and ergonomic friction with zero source code or prompts ever collected.

In institutional finance, **Bloomberg Terminal** sustains 95%+ annual renewal rates for one decisive reason: **it does not allow bulk CSV/JSON exports that let clients siphon the dataset into a spreadsheet and cancel.** Value stays anchored inside the living terminal—where real-time tape, scenario modeling, org budget simulation, watchlists, and drift alerts compound every week.

MEOW/ACC applies that exact institutional architecture across three layers:

1. **The Public Tape (Free — Authority + Pedagogy + Contributor Flywheel)**
2. **Pro Desk Terminal (Paid Individual / Staff / FinOps Seat — Intraday Tape, Attribution, Org Cost & Routing Simulator, Saved Watchlists)**
3. **Org & Institutional Desk (Enterprise Platform / CTO / Research Teams — Live SSE Feed, Private-Fleet vs. Global-Index Benchmarking, Automated SLA Drift Alerts, Dedicated Seat Bundles)**

---

## 2. Why Bulk CSV / JSON Exports Are Explicitly Prohibited

- **Prevents One-Time Scrape & Churn**: If an analyst can export the entire rankings table as CSV on day 1, MEOW/ACC loses recurring retention and risks unauthorized redistribution of proprietary benchmark telemetry.
- **Shifts Value From Static Rows to Living Decisions**: Engineering leaders do not actually want a stale CSV—they want to answer live weekly questions inside the terminal:
  - *Which models are trending up in verified velocity while falling in true cost per shipped run?*
  - *How much of our monthly API bill is actually a **Failure Waste Tax** (tokens burned on rolled-back turns and cache-miss retries)?*
  - *If we shift 40% of routine turns to a fast local model and 60% to our top verified frontier leader, how many dollars and engineering hours do we reclaim per month?*
  - *Did a silent provider regression just break our org's prompt cache or p95 tail SLA?*
- **Service Lock-In Anchors**:
  1. **Saved Org Routing Portfolios** (team size, daily turn volume, baseline model, blended routing mix, and live recalculation whenever weekly velocity or pricing shifts).
  2. **Pinned Model Watchlists & Regression Thresholds** (automatic visual/webhook flags when a watched model crosses a latency, cache, or cost-efficiency threshold).
  3. **Continuous Intraday & Weekly Chronicle** (`24h`/`7d` windows + live SSE updates that expire in utility the moment a team leaves the terminal).

---

## 3. The PitchBook-Inspired "Give-to-Get" Data Flywheel

- **Opt-In Contributor Credit**: Developers running **MA-001 · HEAV3NS-CODE** who opt into zero-code, zero-prompt structural telemetry automatically earn **Pro Desk Terminal** access while actively contributing verified turns.
- **Strict Zero-Code Boundary**: Every telemetry frame passes a structural-only privacy firewall (rejecting paths, secrets, emails, prompts, and dishonest cost labels with HTTP `422`), making contributor opt-in safe for enterprise security reviews.

---

## 4. Tier Entitlement Matrix (Enforced Server-Side)

| Capability | Public Tape (Free) | Pro Desk Terminal | Org & Institutional Desk |
|---|---|---|---|
| **Pedagogy & Hero Stories** (3-scenario Waterfall Race, Mental Models, Workday Comparator) | Full access | Full access | Full access |
| **Illusion Flip** (`Verified Velocity` vs. `Raw Token Volume`) | Full access | Full access | Full access |
| **Time Horizon** | Settled (`30d`, `All`) | **Intraday (`24h`, `7d`)** + settled | Custom horizons + live SSE |
| **Leaderboard & Drawer Depth** | Rank, Token Delta, Velocity Score, Ship %, p50, Prompt Cache %, Take-Home | **+ 5-Pillar Attribution, `p95/p99` Tail Risk, Tokens/Line, Friction/100** | Full unredacted terminal depth |
| **Cost vs. Velocity Frontier & Org Efficiency** | Quadrant view & trending direction | **+ Exact Cost/Run, True Cost/Shipped Run, Failure Waste Tax %, Blended Org Routing Simulator** | **+ Multi-Team Budget Scenarios & Private-Fleet Benchmarking** |
| **Drift Watch & Saved Watchlists** | Fleet chart + 1 public brief | **All regression alerts, period movers & saved terminal watchlists** | **Webhook / Slack / PagerDuty SLA drift alerts** |
| **Bulk CSV / JSON Export** | **Not permitted (Terminal-only)** | **Not permitted (Terminal-only)** | **Not permitted — live terminal & managed decision feeds only** |

---

## 5. Server-Side Enforcement & Non-Disclosure Guarantees

- **Zero Bulk Export Endpoint**: `/api/telemetry/export` is intentionally absent; `EntitlementInfo` declares `bulk_export_allowed: false` and `data_delivery_policy: "terminal_only"`.
- **Server-Side Redaction**: `GET /api/telemetry/rankings`, `GET /api/telemetry/trends`, and `GET /api/telemetry/economics` resolve `DataTier::PublicTape` vs. `DataTier::ProDesk` via constant-time key checks (`X-MEOWACC-Desk-Key` / `Authorization: Bearer`) and strip Pro fields before JSON serialization so sensitive institutional analytics never cross the wire to unauthenticated callers.
- **Commercial Rollout (Internal Planning — Not Hardcoded on Public UI)**: Keep public UI copy free of speculative dollar prices (`PRODUCT.md`). Launch with Give-to-Get contributor desk keys, then activate individual Pro Desk seats and annual Org Desk seat bundles once live telemetry volume matures.
