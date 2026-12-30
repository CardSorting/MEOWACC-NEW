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
<!-- [LAYER: UI] -->

# Design System: MEOW/ACC

<!-- impeccable:design-map -->
Name: MEOW/ACC
Colors: primary: studio-pink #ff2d8d; secondary: release-ultra #2849bc; tertiary: signal-green #30d158; neutral: studio-blush #fff0f7; primary: studio-pink-deep #ef156c (+7 more in the sidecar)
Fonts: Archivo (display, title); Fredoka (studio-display, headline); Nunito (body); Red Hat Mono (label)
Spacing: sm 12px, md 24px, lg 40px, page-pad clamp(20px, 4vw, 56px), section-y clamp(96px, 12vw, 150px)
Radius: panel 24px, card 16px, button 14px, control 10px, pill 999px
North Star: "The Studio Wall and the Screening Room"
Rules:
- The Two-World Boundary Rule. Studio pink (`#ff2d8d`) and blush (`#fff0f7`) belong strictly to the studio frame (header, index, catalog, credit band, footer) and the release stamp pill; never bleed pink UI chrome into the release's internal product sections.
- The Field Ownership Rule. Each release owns a `--field` custom property (ultramarine `#2849bc` for `MA-001`) that drives its index poster, cat ears, and full-bleed release cuts.
- The Mono Truth Rule. `Red Hat Mono` is used exclusively for catalog IDs (`MA-###`), CLI commands, file diffs, timestamps, and SHA-256 checksums—never for marketing prose or decorative labels.
- (+3 more)
Elevation:
- Poster Wall Lift: 0 2px 0 rgba(255, 255, 255, 0.12) inset, 0 40px 80px -30px rgba(40, 73, 188, 0.75), 0 18px 30px -18px rgba(51, 9, 31, 0.35)
- Window Screen Glow: 0 0 0 1px rgba(255, 255, 255, 0.1), 0 60px 140px -40px rgba(0, 0, 0, 0.9), 0 0 120px -30px rgba(40, 73, 188, 0.6)
- Sticker Pop: 0 0 0 5px #fff, 0 16px 30px -10px rgba(204, 10, 80, 0.55)
- Pink CTA Glow: 0 10px 24px -10px rgba(255, 45, 141, 0.7)
Don't:
- Don't mix Fredoka display type into the HEAV3NS-CODE release sections, or Archivo 800 kinetic display into the studio index sections.
- Don't fabricate metrics, user counts, testimonials, or pricing tables; let real builds, checksums, and screenshots carry the proof.
- Don't replace real `1586 × 992` application screenshots with abstract wireframe illustrations or generic card grids.
- Don't bleed hot pink (`#ff2d8d`) into internal release-world controls (buttons, segmented tabs, or Pod cards) inside `.release-code`.
Full: .impeccable/design-full.md (read a section when you need its detail)
