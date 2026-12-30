<!-- [LAYER: UI] -->
# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Next.js 16 + React 19 static export (`output: 'export'`) served via Cloudflare Workers Assets, backed by a Rust Axum container (`meowacc`) on Cloudflare Containers, Cloudflare D1 (WAL + `GLXB` v2 compressed `.jsonb` snapshots), R2 object storage, KV edge caching, and live zero-PII SSE streaming from `HEAV3NS-MICRO`.

## Users

1. **Engineers, AI platform leads, and FinOps teams** evaluating AI coding models and inference providers by real verified engineering output, unit ship cost, KV-cache supply reuse, and cross-provider latency/cost arbitrage — using MEOW/ACC the way crypto traders use CoinMarketCap.
2. **Developers discovering and installing HEAV3NS studio releases** (such as `MA-001 · HEAV3NS-CODE`, the native macOS workspace powered by `HEAV3NS-MICRO`) with verified checksums and real screens.

## Product Purpose

**MEOW/ACC is the CoinMarketCap of AI Model Tokenomics & Provider Exchanges**, built by the publishing studio of **HEAV3NS**.

Just as CoinMarketCap serves as the global observability hub for tokens and exchanges, MEOW/ACC provides authoritative, zero-PII market-cap observability over:
- **AI Models (Canonical Assets / Tokens — `/`, `/models/[slug]`):** Ranked by **Verified Token Cap (`vTOK`)** rather than raw token burn, exposing rank inversions, unit ship cost (`$/ship`), KV-cache supply reuse, velocity sentiment (`0–100`), real bucketed sparklines, and cross-provider arbitrage spreads.
- **AI Providers & Inference Venues (Exchanges — `/providers`, `/providers/[id]`):** All 65+ Factory providers (Direct Labs, Subscription Engines, Fast & Multi-Model Hubs, and Local `$0/tok` Runtimes) ranked by Exchange Trust & Velocity Score, verified token volume, KV-cache discipline, and median latency.
- **Embeddable SVG Badges & Widgets (`/widgets`):** Live embeddable SVG shields and horizontal ticker strips for READMEs and dashboards.
- **Authenticated Telemetry Analytics & Org FinOps (`/analytics/*`, `/ops/*`):** Session-gated deep runtime forensics, turn waterfalls, failure waste tax modeling, drift alerts, and Pro Desk workspaces.
- **HEAV3NS Publishing Catalog (`/releases`, `/code`):** Launch-grade release presentations with verified builds, starting with `MA-001 · HEAV3NS-CODE`.

## Positioning

The authoritative, zero-PII market observability hub for real coding-model tokenomics and AI provider exchanges — refusing synthetic benchmarks and raw-token-mill leaderboards by measuring what actually compiles, passes checks, and ships across `HEAV3NS-MICRO` turns.

## Operating Context

- Parent org: HEAV3NS (`heav3ns.com`). MEOW/ACC has its own identity and names HEAV3NS as provenance ("a HEAV3NS studio").
- Telemetry source: Real zero-PII `heav3ns.telemetry/v2` structural receipts and `GLXB` v2 sharded compressed `.jsonb` bundles from `HEAV3NS-MICRO` (blocking placeholder/mock artifacts at both shipper and receiver boundaries).
- HEAV3NS-CODE distribution: Developer ID signed, notarized, stapled DMG/ZIP for Apple Silicon and Intel; requires macOS 14+; immutable GitHub release URLs with SHA-256; verified one-line installer; Sparkle updates; live manifest at `releases.heav3ns.com/latest.json`.

## Capabilities and Constraints

- Public market surfaces (`/`, `/providers`, `/providers/[id]`, `/models/[slug]`, `/categories`, `/protocols`, `/meow10`, `/movers`, `/new`, `/screener`, `/signals`, `/heatmap`, `/charts`, `/converter`, `/watchlist`, `/compare`, `/snapshots`, `/widgets`, `/methodology`) are publicly accessible, SEO-indexed, and edge-cached without requiring login.
- Deep analytics (`/analytics/*`) and org finance (`/ops/*`) enforce strict fail-closed session authentication (`GET /api/auth/session` with `Cache-Control: no-store` + HttpOnly `meow_session` cookie).
- Zero-PII privacy firewall: no source code, prompts, file paths, or secrets ever enter telemetry; structural counts, timings, cache ratios, and outcomes only.
- Never fabricate live metrics, user counts, testimonials, or fake provider telemetry — clearly distinguish Observed Live Venues from Tracked Catalog Venues.

## Brand Commitments

- Name written `MEOW/ACC`. Parent descriptor: "HEAV3NS is an experimental media lab."
- HEAV3NS Mandate language stays intact where used: "BILLIONS. MUST. COMPUTE." / "WE ARE ALL BENEATH THE HEAV3NS. KEEP BUILDING."
- Don't call HEAV3NS an AI company or SaaS. LUMI is the agent inside HEAV3NS-CODE, not a separate company.
- HEAV3NS-CODE identity: cloud-and-code icon, ultramarine `#2849bc` and ivory `#f7faff`.
- MEOW/ACC two-world aesthetic: Studio Blush dotted ground (`#fff0f7`), plum ink (`#33091f`), hot pink (`#ff2d8d`), `Fredoka` display + `Nunito` body framing dark Ink Dissection Plates (`#05060a`/`#080b14`) with `Red Hat Mono` tabular telemetry numerals.

## Product Principles

- **Verified output over raw token burn:** Penalize retry loops and expose token-mill rank inversions honestly.
- **Canonical assets + cross-provider markets:** Consolidate multi-provider models and reveal real cost, speed, and cache arbitrage across exchanges.
- **Honest coverage transparency:** Never fake unobserved providers; show live observed venues clearly alongside the 65-provider catalog.
- **Zero-PII verifiable evidence:** Real receipts, SHA-256 digests, `GLXB` v2 integrity checks, and signed builds carry the proof.
