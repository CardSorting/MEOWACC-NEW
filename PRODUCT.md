# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Next.js 16 + React 19 with static export (`output: 'export'`), deployed as static assets on Cloudflare Workers. This matches the parent HEAV3NS site (`/Users/bozoegg/Desktop/HEAV3NS`).

## Users

People discovering and installing MEOW/ACC releases: developers, makers, and HEAV3NS followers. They arrive to find out what a release is, see it working, and install it with confidence.

## Product Purpose

MEOW/ACC is the publishing studio of HEAV3NS, the experimental media lab. HEAV3NS builds and studies artifacts; MEOW/ACC takes the ones ready to meet the world and publishes them as products. The web app is the studio's publishing platform: a studio index of releases, plus a full product presentation layer for each release. Success means a visitor understands the release, sees it working, and installs a verified build.

The first release on the platform is **HEAV3NS-CODE**, the native macOS workspace for directing LUMI.

## Positioning

A studio that publishes the lab's own machinery. Releases ship with their evidence: real screenshots, verified checksums, and signed, notarized builds—focusing on elevating experiences rather than distributing source code. The presentation layer is per-product, so each release gets its own launch-grade page while sharing the studio frame.

## Operating Context

- Parent org: HEAV3NS (heav3ns.com). MEOW/ACC has its own identity and names HEAV3NS as provenance ("a HEAV3NS studio").
- HEAV3NS-CODE distribution (from `HEAV3NS/docs/heav3ns-code-distribution-strategy.md` and `src/components/code/useLatestRelease.ts`): Developer ID signed, notarized, stapled DMG/ZIP for Apple Silicon and Intel; requires macOS 14+; immutable GitHub release URLs with SHA-256; verified one-line installer; Sparkle updates; canonical aliases `heav3ns.com/download/dmg` and `/download/zip`; live manifest at `releases.heav3ns.com/latest.json`.
- The launch reel (`HEAV3NS-MICRO/dist/launch-reel/HEAV3NS-CODE-launch-reel.mp4`) sets the narrative flow and motion language for the HEAV3NS-CODE presentation.

## Capabilities and Constraints

- HEAV3NS-CODE: human–agent conversation leads the workspace; Walkthrough/Changes/Code task context; inline approval requests (Allow Once / Deny); automatic before/after Git checkpoints with reviewed restore and safety copy; Pods across projects; Inspect / Check Code; Run panel with browser preview; ChatGPT sign-in optional, bring your own provider; execution, credentials and permissions owned by the HEAV3NS-MICRO Rust runtime.
- No backend. Release data comes from the static fallback plus the public live manifest.
- Undecided: MEOW/ACC domain, future release slate, pricing. Do not invent them.

## Brand Commitments

- Name written `MEOW/ACC`. Parent descriptor: "HEAV3NS is an experimental media lab."
- HEAV3NS Mandate language stays intact where used: "BILLIONS. MUST. COMPUTE." / "WE ARE ALL BENEATH THE HEAV3NS. KEEP BUILDING."
- Don't call HEAV3NS an AI company or SaaS. LUMI is the agent inside HEAV3NS-CODE, not a separate company.
- HEAV3NS-CODE identity: cloud-and-code icon, ultramarine `#2849bc` and ivory `#f7faff`.
- MEOW/ACC roots (user-confirmed): the studio started from the playful Nekomimi Magic Editor (`/Users/bozoegg/Downloads/meowmeowposter-main`), a kawaii poster-making app. Its blush ground `#fff0f7`, hot pink `#ff2d8d`, rounded Fredoka display with Nunito body, soft floating rounded panels, step-indicator flow and poster/slide numbering are the studio's inherited voice. The studio frame is playful; each product's presentation layer keeps its own world.

## Evidence on Hand

- Real app screenshots: `HEAV3NS/public/images/code/01-workspace.png` to `07-welcome.png`, app icon, banner.
- Release v16.4.4 (build 1644, released 2026-12-06) arm64 DMG/ZIP URLs and SHA-256 values, plus the installer command.
- Launch reel MP4 with soundtrack.
- No testimonials, user counts, press or customer logos. Don't fabricate them.

## Product Principles

- Let the release show itself: real screens, real commands, real checksums.
- Each product owns its presentation layer; the studio frame stays quiet.
- Install with confidence: verification is part of the product, not fine print.
- Provenance is visible: every release traces back to HEAV3NS.
