---
name: MEOW/ACC
description: Two-layer visual system uniting a playful Nekomimi publishing studio frame with product-owned release worlds, led by MA-001 HEAV3NS-CODE.
colors:
  studio-pink: "#ff2d8d"
  studio-pink-deep: "#ef156c"
  studio-pink-ink: "#cc0a50"
  studio-pink-soft: "#ff9ad0"
  studio-pink-border: "#ffc7e6"
  studio-blush: "#fff0f7"
  studio-blush-deep: "#ffe3f2"
  studio-plum: "#33091f"
  studio-plum-muted: "#6e2449"
  studio-mint: "#c9f5e4"
  studio-lavender: "#e4dcff"
  release-ultra: "#2849bc"
  release-ultra-bright: "#3a5ee0"
  release-peri: "#a9b9ff"
  release-ink: "#05060a"
  release-ink-elevated: "#0c0e16"
  release-ivory: "#f7faff"
  release-mist: "#aab3c8"
  signal-green: "#30d158"
  signal-amber: "#ffb340"
typography:
  display:
    fontFamily: "\"Archivo\", system-ui, sans-serif"
    fontSize: "clamp(44px, 6.4vw, 96px)"
    fontWeight: 800
    lineHeight: 0.95
    letterSpacing: "-0.04em"
  studio-display:
    fontFamily: "\"Fredoka\", \"Nunito\", ui-rounded, sans-serif"
    fontSize: "clamp(50px, 7.2vw, 96px)"
    fontWeight: 700
    lineHeight: 0.98
    letterSpacing: "-0.025em"
  headline:
    fontFamily: "\"Fredoka\", \"Nunito\", ui-rounded, sans-serif"
    fontSize: "clamp(36px, 4.6vw, 60px)"
    fontWeight: 700
    lineHeight: 1.0
    letterSpacing: "-0.02em"
  title:
    fontFamily: "\"Archivo\", system-ui, sans-serif"
    fontSize: "clamp(28px, 3.2vw, 40px)"
    fontWeight: 800
    lineHeight: 1.05
    letterSpacing: "-0.03em"
  body:
    fontFamily: "\"Nunito\", ui-rounded, system-ui, sans-serif"
    fontSize: "17px"
    fontWeight: 400
    lineHeight: 1.55
    letterSpacing: "0em"
  label:
    fontFamily: "\"Red Hat Mono\", ui-monospace, Menlo, monospace"
    fontSize: "13.5px"
    fontWeight: 500
    lineHeight: 1.6
    letterSpacing: "0em"
rounded:
  panel: "24px"
  card: "16px"
  button: "14px"
  control: "10px"
  pill: "999px"
spacing:
  sm: "12px"
  md: "24px"
  lg: "40px"
  page-pad: "clamp(20px, 4vw, 56px)"
  section-y: "clamp(96px, 12vw, 150px)"
components:
  button-pink:
    backgroundColor: "{colors.studio-pink}"
    textColor: "#ffffff"
    rounded: "{rounded.button}"
    padding: "0 22px"
    height: "48px"
  button-pink-hover:
    backgroundColor: "{colors.studio-pink-deep}"
  button-ultra:
    backgroundColor: "{colors.release-ultra-bright}"
    textColor: "#ffffff"
    rounded: "{rounded.button}"
    padding: "0 22px"
    height: "48px"
  button-ivory:
    backgroundColor: "{colors.release-ivory}"
    textColor: "{colors.release-ink}"
    rounded: "{rounded.button}"
    padding: "0 22px"
    height: "48px"
  button-ghost-ink:
    backgroundColor: "transparent"
    textColor: "{colors.release-ivory}"
    rounded: "{rounded.button}"
    padding: "0 22px"
    height: "48px"
  button-ghost-plum:
    backgroundColor: "transparent"
    textColor: "{colors.studio-plum}"
    rounded: "{rounded.button}"
    padding: "0 22px"
    height: "48px"
  studio-header-blush:
    backgroundColor: "rgba(255, 240, 247, 0.82)"
    textColor: "{colors.studio-plum}"
    padding: "12px clamp(20px, 4vw, 56px)"
  studio-header-pink:
    backgroundColor: "rgba(255, 45, 141, 0.94)"
    textColor: "#ffffff"
    padding: "12px clamp(20px, 4vw, 56px)"
  catalog-row:
    backgroundColor: "{colors.studio-blush}"
    textColor: "{colors.studio-plum}"
    rounded: "{rounded.panel}"
    padding: "20px 26px"
  install-card:
    backgroundColor: "#10121a"
    textColor: "{colors.release-ivory}"
    rounded: "{rounded.panel}"
    padding: "clamp(24px, 3.5vw, 40px)"
---

# Design System: MEOW/ACC

## Overview

**Creative North Star: "The Studio Wall and the Screening Room"**

MEOW/ACC operates as a deliberate two-layer visual system. The outer studio frame inherits its playful warmth from the studio's Nekomimi poster-editor roots: a dotted blush wall (`#fff0f7`), hot pink accents (`#ff2d8d`), deep plum ink (`#33091f`), rounded Fredoka display lettering, 24px floating panels, and a cat-ear mark. It feels tactile, approachable, and unmistakably studio-made—like a physical release wall where artifacts are pinned with catalog numbers (`MA-001`).

Inside that frame, every published release owns its own presentation world. On the studio index (`/`), a release arrives as a tilted colour-field poster wearing cat ears and a round sticker. On its dedicated release page (`/code` for `MA-001 · HEAV3NS-CODE`), the pink studio frame steps back to a sticky hot-pink header, a bottom credit band, and a blush footer, handing the entire middle canvas over to an ink-black (`#05060a`) screening room lit by ultramarine (`#2849bc`), periwinkle (`#a9b9ff`), and crisp ivory (`#f7faff`), driven by kinetic Archivo 800 typography, real macOS screenshots, and an exponential ease-out motion grammar with blur-in reveals.

**Key Characteristics:**
- **Two-Layer Sovereignty:** The playful blush-and-pink studio frame wraps every route, while each release owns its internal palette, typography, and motion language.
- **Evidence-First Presentation:** Real macOS window screenshots, verifiable SHA-256 checksums, and copyable terminal commands replace decorative mockups or marketing fluff.
- **Kinetic & Tactile Rhythm:** Studio surfaces use buoyant rounded geometry and dashed rails; the HEAV3NS-CODE release world uses pinned scroll theater, colour-field cuts, and tight-tracked kinetic display type.
- **Accessible Motion Hygiene:** Every animated reveal, cold open, and scroll-driven layer honors `prefers-reduced-motion: reduce` by resolving immediately to its final legible state.

## Colors

The palette divides cleanly into two families—warm Nekomimi studio tokens and cool, high-contrast HEAV3NS-CODE release tokens—bridged by functional status signals.

### Primary
- **Studio Pink** (`#ff2d8d`): Primary studio action color, sticker fill, active stepper pill, release header tone, and credit strip ground.
- **Studio Pink Deep** (`#ef156c`): Hover state for pink buttons, secondary ear fill on `MeowMark`, and interactive emphasis.
- **Studio Pink Ink** (`#cc0a50`): Accessible dark-pink text for catalog numbers (`MA-###`), footer headings, dashed mandate borders, and high-contrast label links on pink surfaces.

### Secondary
- **Release Ultramarine** (`#2849bc`): Signature field color of `MA-001 HEAV3NS-CODE`, used for the release poster body on the studio wall, full-bleed colour-field cuts, ambient radial window backlights, and checkpoint progress fills.
- **Release Ultramarine Bright** (`#3a5ee0`): Primary CTA fill (`btn--ultra`), active theater step indicator, and interactive focus accents inside the dark release world.
- **Release Periwinkle** (`#a9b9ff`): Accent display highlight (`kin__accent`), metadata labels, inline links on ink surfaces, and keyboard focus outlines inside `.release-code`.

### Tertiary
- **Signal Green** (`#30d158`): Live availability dot on release posters and "Response ready" Pod state.
- **Signal Amber** (`#ffb340`): Caution / attention signal paired with `#ff9f0a` for "Paused for review" Pod state.
- **Studio Mint** (`#c9f5e4`) & **Studio Lavender** (`#e4dcff`): Soft pastel status pill (`Out now` with `#0b6b3a` text) and secondary studio highlight surfaces.

### Neutral
- **Studio Blush** (`#fff0f7`) & **Studio Blush Deep** (`#ffe3f2`): Primary studio ground (with `rgba(255, 45, 141, 0.16)` polka-dot grid in `.home-hero`) and footer / provenance panel surfaces.
- **Studio Plum** (`#33091f`) & **Studio Plum Muted** (`#6e2449`): Primary body ink and secondary descriptive text on blush studio grounds.
- **Release Ink** (`#05060a`) & **Release Ink Elevated** (`#0c0e16`): Full-bleed dark canvas for HEAV3NS-CODE sections, transitioning smoothly between pure ink and elevated ink.
- **Release Ivory** (`#f7faff`) & **Release Mist** (`#aab3c8`): Crisp high-contrast foreground text, ivory colour-field cut ground, and muted metadata text on dark ink surfaces.

### Named Rules
**The Two-World Boundary Rule.** Studio pink (`#ff2d8d`) and blush (`#fff0f7`) belong strictly to the studio frame (header, index, catalog, credit band, footer) and the release stamp pill; never bleed pink UI chrome into the release's internal product sections.
**The Field Ownership Rule.** Each release owns a `--field` custom property (ultramarine `#2849bc` for `MA-001`) that drives its index poster, cat ears, and full-bleed release cuts.

## Typography

**Display Font (Studio):** `Fredoka` (fallback: `Nunito`, `ui-rounded`, `sans-serif`) — variable weight 300–700.
**Display Font (Release):** `Archivo` (fallback: `system-ui`, `sans-serif`) — variable weight 100–900, locked to 800 for kinetic statements.
**Body Font:** `Nunito` (fallback: `ui-rounded`, `system-ui`, `sans-serif`) — variable weight 200–1000.
**Label/Mono Font:** `Red Hat Mono` (fallback: `ui-monospace`, `Menlo`, `monospace`) — variable weight 100–900.

**Character:** Rounded, friendly Fredoka and Nunito give the MEOW/ACC studio frame a handmade kawaii editorial warmth, while tightly tracked, heavy-weight Archivo brings crisp, architectural impact to the HEAV3NS-CODE release canvas. Red Hat Mono is reserved strictly for technical truth.

### Hierarchy
- **Display (Release Kinetic)** (`800`, `clamp(44px, 6.4vw, 96px)`, `0.95` line-height, `-0.04em` tracking): Full-bleed section statements (`.kin`), colour-field cuts (`.cut__title` up to `clamp(60px, 10vw, 96px)`), and the hero title.
- **Display (Studio)** (`700`, `clamp(50px, 7.2vw, 96px)`, `0.98` line-height, `-0.025em` tracking): Studio index hero headline (`We publish what the lab builds.`).
- **Headline (Studio)** (`700`, `clamp(36px, 4.6vw, 60px)`, `1.0` line-height, `-0.02em` tracking): Studio section titles (`.studio-h2`).
- **Title** (`800`, `clamp(28px, 3.2vw, 40px)`, `1.05` line-height, `-0.03em` tracking): Install card heading, film section heading, and release poster title.
- **Body** (`400–600`, `17px` base / `19px` lede, `1.55–1.6` line-height): Studio narrative and release explanations, constrained to `34ch–64ch` measure (`max-width`) with `text-wrap: pretty`.
- **Label / Mono** (`500`, `12px–15px`, `1.6` line-height): Catalog numbers (`MA-001`), terminal commands, SHA-256 checksums, Pod activity lines, and checkpoint timestamps.

### Named Rules
**The Mono Truth Rule.** `Red Hat Mono` is used exclusively for catalog IDs (`MA-###`), CLI commands, file diffs, timestamps, and SHA-256 checksums—never for marketing prose or decorative labels.
**The Tight-Tracking Kinetic Rule.** Release display headlines set `Archivo` at weight `800` with negative letter-spacing (`-0.035em` to `-0.04em`) and tight line-height (`0.92–0.95`) so multi-line statements read as a single graphic block.

## Layout

Both layers share a centered page container (`--page-max: 1320px`) with fluid horizontal gutters (`--page-pad: clamp(20px, 4vw, 56px)`) and generous vertical section breathing room (`clamp(72px, 9vw, 128px)` on the studio index; `clamp(96px, 12vw, 160px)` in the release world).

- **Studio Index Grid:** A 12-column CSS grid (`.home-hero__inner`, `24px` column gap) pairs a 4-column lede (`1 / 5`) with an 8-column tilted release poster (`5 / 13`). Below `960px`, it collapses cleanly to a single column with the poster stacked above the lede.
- **Pinned Product Theater:** `.theater` spans `460vh` of scroll height with a `100svh` sticky `.theater__pin` viewport, keeping the step rail, swapping captions, and `1586 / 992` aspect-ratio macOS window frame locked in view.
- **Colour-Field Cuts & Grids:** Full-bleed `.cut` bands occupy `92svh` minimum height. Pods use a 3-column grid (`980px` → 2 columns, `640px` → 1 column); Inspect uses an asymmetric `5fr 7fr` split (`980px` → 1 column).
- **Responsive Breakpoints:** `980px` (Inspect & Pods), `960px` (Home hero), `900px` (Stepper vertical rail), `760px` (Footer, Catalog rows, Theater, Checkpoints), `720px` (Header compact nav), `640px` (Pods single column & Install card), `600px` (Hero mobile scale).

## Elevation & Depth

Depth is expressed differently across the two layers: the studio layer uses soft, tinted ambient shadows and frosted header blur (`backdrop-filter: saturate(1.4) blur(14px)`), while the ink-dark release layer uses crisp `1px` hairline borders (`rgba(255, 255, 255, 0.07–0.14)`), deep black drop shadows, and ultramarine radial light pools behind floating macOS windows.

### Shadow Vocabulary
- **Poster Wall Lift** (`0 2px 0 rgba(255, 255, 255, 0.12) inset, 0 40px 80px -30px rgba(40, 73, 188, 0.75), 0 18px 30px -18px rgba(51, 9, 31, 0.35)`): Anchors the tilted ultramarine release poster onto the blush studio wall.
- **Window Screen Glow** (`0 0 0 1px rgba(255, 255, 255, 0.1), 0 60px 140px -40px rgba(0, 0, 0, 0.9), 0 0 120px -30px rgba(40, 73, 188, 0.6)`): Separates real macOS screenshots from the `#05060a` ground with an ultramarine halo.
- **Sticker Pop** (`0 0 0 5px #fff, 0 16px 30px -10px rgba(204, 10, 80, 0.55)`): Die-cut white border ring around the cat-ear release sticker.
- **Pink CTA Glow** (`0 10px 24px -10px rgba(255, 45, 141, 0.7)`): Tactile lift beneath primary studio buttons.

### Named Rules
**The Light-Behind-Chrome Rule.** Real macOS application windows sit over radial ultramarine light (`rgba(40, 73, 188, 0.62)`) and carry a `1px` translucent white inner ring so dark window edges never vanish into the `#05060a` ground.
**The Exponential Cut Rule.** Motion uses `--ease-out` (`cubic-bezier(0.16, 1, 0.3, 1)`) paired with `blur(8px–12px)` resolve-ins and `--ease-cut` (`cubic-bezier(0.7, 0, 0.2, 1)`) for hard rhythmic transitions—no bouncy spring overshoot on release chrome.

## Shapes

The studio frame is defined by generous, friendly curvature: `24px` (`--radius-panel`) for major floating panels (`.poster__body`, `.catalog__row`, `.provenance`, `.install`), `16px` (`--radius-card`) for media frames and Pod cards, `14px` for standard buttons, `10px` for segmented controls, and `999px` full-pill capsules for navigation CTAs, status badges, and stepper pills.

Signature geometric silhouettes tie the studio identity together:
- **Cat-Ear Silhouettes:** `MeowMark` pairs a `28×32` (`rx="11"`) rounded square with two angled triangular ears; `.poster__ear` uses a curved SVG `clip-path: path("M2 80 L34 10 C38 1 50 0 56 8 L94 80 Z")` rotated `±12deg`; `.sticker__ear` uses asymmetric `6px 30px 6px 30px` radii.
- **Dashed Connector Rails:** The 3-step publishing stepper connects numbered pills with a `4px dashed` `#ff9ad0` rail, echoed by the `1px dashed` mandate divider in the studio footer.

## Components

### Buttons
Tactile, pill-cornered (`14px` radius, `48px` min-height, `0 22px` horizontal padding, `800` weight) action triggers that compress slightly on press (`scale(0.98)`).
- **Shape:** Rounded rectangle (`14px` standard, `16px` for `btn--xl`, `10px` for `btn--sm`).
- **Primary (Studio):** `.btn--pink` (`#ff2d8d` fill, `#fff` text, pink drop shadow); hovers to `#ef156c` with `-1px` Y-lift.
- **Primary (Release):** `.btn--ultra` (`#3a5ee0` fill, `#fff` text) and `.btn--ivory` (`#f7faff` fill, `#05060a` text).
- **Ghost:** `.btn--ghost-ink` (`1.5px solid rgba(247, 250, 255, 0.28)`) on dark grounds; `.btn--ghost-plum` (`2px solid #33091f`) on blush grounds.

### Chips & Status Pills
- **Style:** Full capsule (`999px` radius) with `8px` colored status dots or numbered circles.
- **State:** Catalog status (`Out now` on `#c9f5e4` mint with `#0b6b3a` ink), Pod state pills (`color-mix(in srgb, var(--c) 15%, transparent)`), and Inspect capability chips (`rgba(255, 255, 255, 0.07)`).

### Cards / Containers
- **Corner Style:** `24px` (`--radius-panel`) for `.catalog__row`, `.provenance`, `.poster__body`, and `.install`; `16px` for `.pod`, `.cp__sheet`, and `.theater__frame`.
- **Background:** `#fff0f7` (catalog rows), `#ffe3f2` (provenance), `#15161c` (Pods), `#10121a` (install module).
- **Shadow Strategy:** Studio cards rely on `2px solid #ffc7e6` borders at rest and lift on hover; dark release cards rely on `1px solid rgba(255, 255, 255, 0.07–0.1)` borders and deep ambient shadows.
- **Internal Padding:** `20px 26px` (catalog row), `24px 26px 22px` (Pod card), `clamp(24px, 3.5vw, 40px)` (install panel).

### Navigation
Sticky full-width header (`backdrop-filter: saturate(1.4) blur(14px)`) with two explicit tones: `blush` (`rgba(255, 240, 247, 0.82)`) for studio pages and `pink` (`rgba(255, 45, 141, 0.94)`) for release pages. On `pink`, `MeowMark` inverts to a white tile with pink ink and a white pill CTA. Below `720px`, secondary nav links collapse to keep only the brand mark and primary pill CTA visible.

### Signature Components
- **Studio Mark & Cat-Ear Release Poster:** `MeowMark` (34px header / 44px footer) + tilted (`-1.6deg`) `.poster` with `clip-path` cat ears and a `132px` rotated (`8deg`) die-cut sticker.
- **Segmented Controls & Copy Line:** `.seg` (`rgba(255, 255, 255, 0.06)` track, `14px` radius) switching architecture (`arm64`/`x86_64`) and install method (`Download`/`Terminal`/`Verify`) with an active `#f7faff` ivory pill, paired with `.copyline` (`#07080d` monospace well + copy button).
- **Pinned Product Theater & Checkpoint Scrubber:** Scroll-locked `100svh` screenshot stage with an interactive `.allow-hit` pulse target, followed by an accessible `<input type="range">` timeline scrubber (`.cp__rig`) with alternating top/bottom labels and a restore confirmation sheet.

## Do's and Don'ts

### Do:
- **Do** keep the studio frame (`StudioHeader`, `release-code__credit`, `StudioFooter`) in the blush/pink Nekomimi voice on every route, even when the release body switches to its own visual world.
- **Do** use `Red Hat Mono` strictly for catalog numbers (`MA-###`), commands, file paths, diffs, and SHA-256 checksums.
- **Do** frame real macOS screenshots with `1px` translucent white rings and soft ultramarine radial glow on `#05060a` ink surfaces.
- **Do** wrap all scroll-triggered reveals, cold-open sequences, and CSS animations in `@media (prefers-reduced-motion: reduce)` fallbacks that show final states immediately.

### Don't:
- **Don't** mix Fredoka display type into the HEAV3NS-CODE release sections, or Archivo 800 kinetic display into the studio index sections.
- **Don't** fabricate metrics, user counts, testimonials, or pricing tables; let real builds, checksums, and screenshots carry the proof.
- **Don't** replace real `1586 × 992` application screenshots with abstract wireframe illustrations or generic card grids.
- **Don't** bleed hot pink (`#ff2d8d`) into internal release-world controls (buttons, segmented tabs, or Pod cards) inside `.release-code`.
