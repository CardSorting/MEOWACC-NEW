// [LAYER: UI]
import test from "node:test";
import assert from "node:assert/strict";

import {
  buildAxisDomain,
  buildHarnessChartDatums,
  computeParetoFrontier,
  HARNESS_TREND_SLUGS,
  HARNESS_TREND_SPECS,
  layoutPointLabels,
} from "../../frontend/src/rankings/paretoEngine.ts";

import {
  formatMetricValue,
  getCornerCueLabel,
  getTrendsDict,
  TRENDS_LOCALE_OPTIONS,
} from "../../frontend/src/rankings/trendsI18n.ts";

test("computeParetoFrontier solves upper-left (higher Y, lower X) frontier and filters dominated points", () => {
  const frontier = computeParetoFrontier(
    [
      { id: "cheap-ok", x: 0.01, y: 62 },
      { id: "cheap-dominated", x: 0.02, y: 55 },
      { id: "mid-frontier", x: 0.05, y: 78 },
      { id: "mid-dominated", x: 0.08, y: 74 },
      { id: "top-frontier", x: 0.4, y: 92 },
      { id: "expensive-worse", x: 0.9, y: 88 },
      { id: "nan-guard", x: Number.NaN, y: 99 },
    ],
    "lower",
    "higher"
  );

  assert.deepEqual(frontier, ["cheap-ok", "mid-frontier", "top-frontier"]);
});

test("computeParetoFrontier handles all 4 optimality corners and co-located tie-breaking", () => {
  // Higher Y, Higher X (upper-right frontier)
  const ur = computeParetoFrontier(
    [
      { id: "low", x: 10, y: 50 },
      { id: "mid", x: 50, y: 80 },
      { id: "dom", x: 40, y: 75 },
      { id: "best-x", x: 90, y: 70 },
    ],
    "higher",
    "higher"
  );
  assert.deepEqual(ur, ["mid", "best-x"]);

  // Lower Y, Lower X (lower-left frontier)
  const ll = computeParetoFrontier(
    [
      { id: "fast-low-waste", x: 500, y: 4 },
      { id: "slower-worse", x: 1000, y: 12 },
      { id: "slower-cleaner", x: 1200, y: 2 },
    ],
    "lower",
    "lower"
  );
  assert.deepEqual(ll, ["fast-low-waste", "slower-cleaner"]);

  // Tie-breaking at identical X must pick strictly better Y
  const tie = computeParetoFrontier(
    [
      { id: "worse-at-same-x", x: 0.1, y: 60 },
      { id: "better-at-same-x", x: 0.1, y: 85 },
    ],
    "lower",
    "higher"
  );
  assert.deepEqual(tie, ["better-at-same-x"]);
});

test("buildAxisDomain hardens log & linear scales against zero, negative, NaN, and degenerate inputs", () => {
  const logDom = buildAxisDomain([0, -5, Number.NaN, 0.01, 0.09, 0.85], "log");
  assert.ok(logDom.min > 0 && logDom.max > logDom.min);
  assert.ok(logDom.ticks.length >= 2);
  assert.equal(logDom.project(0), 0);
  assert.equal(logDom.project(Number.NaN), 0);
  assert.ok(logDom.project(0.01) < logDom.project(0.09));
  assert.ok(logDom.project(0.09) < logDom.project(0.85));

  // Single-value linear domain must never divide by zero
  const single = buildAxisDomain([72], "linear", { clampMin: 0, clampMax: 100 });
  assert.ok(single.max > single.min);
  assert.ok(Number.isFinite(single.project(72)));
});

test("layoutPointLabels avoids overlaps and stays within plot bounds with leader-line fallback", () => {
  const bounds = { left: 60, right: 940, top: 30, bottom: 410 };
  const clustered = [
    { id: "a", text: "MEOWACC", x: 300, y: 200, r: 10, priority: 900 },
    { id: "b", text: "Claude Code", x: 304, y: 202, r: 9, priority: 800 },
    { id: "c", text: "Cursor IDE", x: 302, y: 206, r: 8, priority: 700 },
    { id: "d", text: "Codex CLI", x: 306, y: 198, r: 8, priority: 600 },
  ];

  const placed = layoutPointLabels(clustered, bounds, 12);
  const visible = placed.filter((p) => p.visible);
  assert.ok(visible.length >= 3, "clustered high-priority points should resolve via multi-ring placement");
  for (const l of visible) {
    assert.ok(l.x >= bounds.left && l.x <= bounds.right);
    assert.ok(l.y >= bounds.top && l.y <= bounds.bottom);
  }
});

test("buildHarnessChartDatums extracts both harnesses and harness x model pairs cleanly", () => {
  const sampleHarnesses = [
    {
      id: "meowacc",
      display_name: "MEOWACC",
      monogram: "MA",
      color_hex: "#ff2d8d",
      category: "Native Runtime",
      category_slug: "native_runtime",
      sync_transport: "native",
      config_path: "~/.heav3ns",
      summary: "Native macOS workspace",
      observed_live: true,
      rank_harness: 1,
      turns: 120,
      completed_turns: 112,
      verified_ship_rate: 0.93,
      verified_token_cap: 18_500_000,
      verified_cap_share_pct: 62,
      raw_token_volume: 21_000_000,
      raw_token_share_pct: 60,
      fresh_prompt_tokens: 4_000_000,
      cached_prompt_tokens: 15_000_000,
      completion_tokens: 1_500_000,
      reasoning_tokens: 500_000,
      avg_kv_cache_hit_rate: 0.79,
      median_p50_ms: 4200,
      p95_ms: 9100,
      verified_lines_changed: 8400,
      tokens_per_turn: 175_000,
      velocity_score: 91.2,
      failure_waste_tax_pct: 6.7,
      metered_usd_total: 14.4,
      unique_models_count: 4,
      unique_providers_count: 3,
      top_models: [],
      top_providers: ["anthropic"],
      provider_model_matrix: [
        {
          key: "anthropic::claude-opus-4-6",
          provider: "anthropic",
          provider_display_name: "Anthropic",
          provider_monogram: "AN",
          provider_color: "#d97706",
          model_slug: "claude-opus-4-6",
          model_display_name: "Claude Opus 4.6",
          model_ticker: "CLD-O46",
          turns: 80,
          completed_turns: 76,
          verified_ship_rate: 0.95,
          raw_token_volume: 14_000_000,
          raw_token_share_pct: 66.7,
          verified_token_cap: 12_800_000,
          avg_kv_cache_hit_rate: 0.82,
          median_p50_ms: 3900,
          verified_lines_changed: 6100,
        },
      ],
    },
  ];

  const harnessRows = buildHarnessChartDatums(sampleHarnesses, "harnesses");
  assert.equal(harnessRows.length, 1);
  assert.ok(Math.abs((harnessRows[0].metrics.cost_per_turn_usd ?? 0) - 0.12) < 1e-6);

  const pairRows = buildHarnessChartDatums(sampleHarnesses, "pairs");
  assert.equal(pairRows.length, 1);
  assert.equal(pairRows[0].secondaryHref, "/models/claude-opus-4-6");
  assert.ok((pairRows[0].metrics.verified_ship_rate_pct ?? 0) > 90);
});

test("trendsI18n covers all 6 locales, 7 trend specs, corner cues, and Intl metric formatting", () => {
  assert.equal(HARNESS_TREND_SLUGS.length, 7);
  assert.ok(HARNESS_TREND_SLUGS.includes("plumbing"));
  assert.ok(HARNESS_TREND_SLUGS.includes("throughput"));
  for (const { code } of TRENDS_LOCALE_OPTIONS) {
    const dict = getTrendsDict(code);
    for (const slug of HARNESS_TREND_SLUGS) {
      assert.ok(HARNESS_TREND_SPECS[slug], `missing trend spec ${slug}`);
      assert.ok(dict.trends[slug].title.length > 0, `missing title for ${code}/${slug}`);
      assert.ok(dict.trends[slug].pedagogyLead.length > 0);
    }
    assert.ok(getCornerCueLabel(dict, "lower", "higher").length > 0);
    assert.ok(formatMetricValue(0.125, "usd", code).length > 0);
    assert.ok(formatMetricValue(84.5, "percent", code).includes("%"));
    assert.ok(formatMetricValue(4300, "ms", code).endsWith("s"));
    assert.ok(formatMetricValue(48.5, "rate", code).endsWith("/hr"));
    assert.ok(formatMetricValue(30, "multiplier", code).endsWith("×"));
    assert.equal(formatMetricValue(Number.NaN, "usd", code), "—");
  }
});
