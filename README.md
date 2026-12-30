<!-- [LAYER: UI] -->
# MEOW/ACC — the publishing studio of HEAV3NS

MEOW/ACC publishes what the [HEAV3NS](https://heav3ns.com) lab builds. This repository is the studio's web app: a catalog of releases, plus a full presentation layer for each release.

| Route | What it is |
|---|---|
| `/` | Studio index: the release poster wall, the catalog (MA-001…), how a release gets published, provenance |
| `/code` | **MA-001 · HEAV3NS-CODE**: the launch page, laid out as the launch film turned into a scroll, ending in a verified install |

## Run it

Requires Node.js 22.12+.

```sh
npm install
npm run dev        # http://localhost:3000
npm run build      # static export to ./out
npm run deploy:cf  # build + wrangler deploy (static assets on Cloudflare Workers)
```

Add `?intro=0` to `/code` to skip the cold open (it also plays only once per browser session).

## How it's organised

- `app/`: routes and stylesheets. `globals.css` holds the tokens and the studio frame; `home.css` is the studio wall; `code/code.css` is the HEAV3NS-CODE world.
- `src/components/studio/`: the MEOW/ACC frame (cat-ear mark, header, footer), shared by every release.
- `src/components/code/`: the HEAV3NS-CODE presentation layer (cold-open hero, pinned product theater, checkpoint scrubber, Pods, Inspect, colour-field cuts, native stack, film, install).
- `src/releases/`: the catalog (`catalog.ts`) and per-release facts. `heav3ns-code/release.ts` holds the verified v16.4.4 fallback and validates the live manifest at `releases.heav3ns.com/latest.json` (only immutable GitHub release URLs for the exact tag are accepted).
- `public/releases/heav3ns-code/`: real app screenshots, app icon, launch film and poster.

## Adding a release

1. Add an entry to `src/releases/catalog.ts` with the next catalog number and the release's colour field.
2. Create `app/<slug>/page.tsx` wrapped in `StudioHeader` / `StudioFooter`, with its own stylesheet and components under `src/components/<slug>/`.
3. Ship it with evidence: real screens, checksums and source links. No invented metrics.

## Design roots

The studio frame comes from MEOW/ACC's origin, the playful Nekomimi poster app: blush and hot pink, Fredoka and Nunito, soft floating panels and step indicators. Each release brings its own world. HEAV3NS-CODE uses the launch film's ink, ultramarine and ivory with Archivo kinetic type. See `PRODUCT.md` and `DESIGN.md`.
