---
version: 1
slug: "frontend-app-rankings-page-tsx"
primary_target: "frontend/app/rankings/page.tsx"
related_targets: ["frontend/app/analytics/page.tsx","frontend/app/page.tsx"]
---

# Surface Brief: /rankings

- **Mode:** Operate (high-density tokenomics market terminal with instant scanability and sorting)
- **Audience:** Engineers, AI platform leads, and FinOps teams tracking coding-model tokenomics, cost-per-shipped-run, prompt-cache supply reuse, and rank inversions in real time.
- **Job:** Scan the entire live `HEAV3NS-MICRO` coding-model market at a glance using CoinMarketCap's familiar market-cap mental model — global tokenomics ticker ribbon, 4-plate overview strip (Verified Token Cap + sparkline, Ship Efficiency Sentiment Gauge, Local vs Cloud Dominance, Trending/Inversions), category & watchlist filter bar, and a sortable, customizable Tokenomics Market Cap table with inline supply dissection drawers — while bridging seamlessly to `/analytics/*` for deep runtime forensics.
- **Constraints:** Preserve MEOW/ACC's established two-world palette (`#fff0f7` Studio Blush ground + `#33091f` plum ink + `#ff2d8d` pink actions framing `#05060a` / `#0c0f18` Ink Dissection Plates with `#2849bc` ultramarine, `#a9b9ff` periwinkle, `#30d158` emerald, `#ffb340` amber, `#ff5c7c` crimson, `Fredoka` display, `Nunito` UI body, `Red Hat Mono` strictly for tabular numbers/tickers/hashes). Zero eyebrows/kickers above headings, zero unicode emoji icons, zero nested cards, zero fabricated telemetry.

## Direction contract

THESIS: "Model Tokenomics by Verified Cap." Refuses raw-token leaderboards that reward retry loops by recasting CoinMarketCap's universally legible market-cap table into an engineering tokenomics exchange where Verified Token Cap, Unit Ship Cost, KV-Cache Supply Reuse, Momentum %, and 7d Sparklines sit side-by-side—with one-click inversion to Raw Token Cap.

OWN-WORLD: MEOW/ACC Studio Blush Wall (`#fff0f7` dotted ground, `#33091f` plum ink, `#ff2d8d` primary accents, Fredoka display, Nunito body) framing dark-ink Market Plates (`#05060a` / `#0d111b`, `#2849bc` ultramarine selection, `#30d158` positive emerald, `#ff5c7c` negative crimson, `#ffb340` amber caution, `Red Hat Mono` tabular numerals).

STORY: Visitor reads the global tokenomics ticker ribbon immediately under the StudioHeader, scans four live market-overview plates (Verified Token Cap + sparkline, Ship Efficiency Sentiment semicircle gauge, Local $0 vs Frontier Cloud Dominance bar, and Trending/Fastest/Inversions movers), filters by category or Watchlist star, toggles Verified Token Cap vs Raw Token Cap to observe live rank inversions, customizes visible columns, and expands any model row inline to dissect its token supply mix (fresh prompt, cached reuse, completion, reasoning burn), 5-pillar velocity breakdown, failure waste tax, and 40-turn workday economics—or jumps into `/analytics/*` for deep telemetry forensics.

FIRST VIEWPORT: StudioHeader (`tone="blush"`) over a slim dark-ink Global Tokenomics Ticker Ribbon (tracked models, Verified Token Cap, Total Token Volume, top-2 provider dominance, KV cache hit rate, live rev pulse, link to `/analytics`), followed immediately by a compact blush title strip ("Today's AI Model Tokenomics by Verified Cap" + live valuation mode toggle + Refresh/Sync) and the 4-plate CoinMarketCap Market Overview strip above the category filter bar and the opening rows of the dark-ink Tokenomics Market Cap Table.

FORM: CoinMarketCap-style Tokenomics Exchange Plate on MEOW/ACC Studio Blush Wall (established visual world, code-led Operate surface). `seed: none (pinned)` — "Keep MEOW/ACC's existing Studio Blush + dark Ink Dissection Plate palette reshaped into CoinMarketCap's layout".

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance.
