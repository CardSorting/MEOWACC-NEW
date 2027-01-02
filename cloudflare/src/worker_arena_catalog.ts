// [LAYER: INFRASTRUCTURE]
// Static catalog specs, frozen Season 0 empirical records, Stripe Checkout & HMAC webhook
// verification, and formatting helpers for MA-003 AGENT ARENA.

import {
  bytesToHex,
  constantTimeEqualSecret,
  isPlaceholderSecret,
  sha256Bytes,
} from "./worker_bridge_auth.ts";
import type { D1DatabaseLike } from "./worker_d1_edge_read.ts";
import type { InternalR2BucketLike } from "./worker_r2_bridge.ts";

export const ARENA_API_PREFIX = "/api/arena/v1";
export const HOLD_TTL_MS = 30 * 60 * 1000; // 30 minutes (matches Stripe Checkout min expiry)
export const MAX_BODY_BYTES = 131_072; // 128 KiB
export const MAX_REPORT_BYTES = 2 * 1024 * 1024; // 2 MiB
const STRIPE_TOLERANCE_SECS = 300;

export type ArenaTier = "arena" | "replay" | "xray";

interface ArenaTierSpec {
  id: ArenaTier;
  name: string;
  price_usd: number;
  amount_cents: number;
  default_visibility: "public" | "private";
  trials: number;
  tagline: string;
  deliverables: readonly string[];
}

export interface ArenaEnvLike {
  DB?: D1DatabaseLike;
  ARTIFACTS?: InternalR2BucketLike;
  MEOWACC_PUBLIC_ORIGIN?: string;
  MEOWACC_INTERNAL_SECRET?: string;
  STRIPE_SECRET_KEY?: string;
  STRIPE_WEBHOOK_SECRET?: string;
  ARENA_STRIPE_WEBHOOK_SECRET?: string;
  ARENA_STRIPE_API_BASE?: string;
}

export interface ShuttleRow {
  shuttle_id: string;
  season_id: string;
  title: string;
  cadence_kind: string;
  suite_version: string;
  suite_sha256: string;
  model_id: string;
  hardware_profile: string;
  capacity: number;
  reserved_slots: number;
  booked_slots: number;
  cleared_slots: number;
  max_gpu_spend_cap_cents: number;
  settled_cash_cents: number;
  cutoff_at_ms: number;
  settlement_target_at_ms: number;
  launch_at_ms: number;
  status: string;
  created_at_ms: number;
  updated_at_ms: number;
}

export interface ReservationRow {
  reservation_id: string;
  shuttle_id: string;
  tier: ArenaTier;
  amount_cents: number;
  visibility: "public" | "private";
  agent_name: string;
  agent_version: string;
  image_ref: string;
  preflight_digest: string;
  baseline_run_id: string | null;
  contact_email: string;
  org_name: string | null;
  status_token_sha256: string;
  state: string;
  hold_expires_at_ms: number;
  idempotency_key: string | null;
  stripe_session_id: string | null;
  stripe_payment_intent_id: string | null;
  stripe_charge_id: string | null;
  stripe_payout_id: string | null;
  stripe_fee_cents: number;
  net_settled_cents: number;
  refunded_cents: number;
  dispute_id: string | null;
  report_r2_key: string | null;
  summary_json: string | null;
  published_public: number;
  created_at_ms: number;
  updated_at_ms: number;
}

export const ARENA_TIERS: Record<ArenaTier, ArenaTierSpec> = {
  arena: {
    id: "arena",
    name: "AGENT ARENA — Public Challenge",
    price_usd: 49,
    amount_cents: 4900,
    default_visibility: "public",
    trials: 60,
    tagline: "Public seasonal ranking, Division qualification, verifiable SVG Challenger Card & Pierce the Throne eligibility.",
    deliverables: [
      "60 OS-sandboxed trials (20 hidden tasks x 3 attempts) on fixed Blackwell hardware",
      "44-proof preflight & air-gapped anti-cheat verification receipt",
      "Public Arena Leaderboard entry, Division badges & downloadable SVG Challenger Card",
    ],
  },
  replay: {
    id: "replay",
    name: "AGENT REPLAY — Release Regression Diff",
    price_usd: 59,
    amount_cents: 5900,
    default_visibility: "private",
    trials: 60,
    tagline: "Private Release A vs. Release B regression evaluation on your pinned suite SHA-256 with paired Ship/Block gates.",
    deliverables: [
      "60 paired trials on the exact pinned suite_sha256 of your prior baseline run",
      "Paired bootstrap CIs, exact McNemar flip matrix & pass^3 stability delta",
      "Plumbing vs. Water Heater latency & KV-cache regression attribution (private by default)",
    ],
  },
  xray: {
    id: "xray",
    name: "AGENT XRAY — Private Forensic Diagnostics",
    price_usd: 99,
    amount_cents: 9900,
    default_visibility: "private",
    trials: 60,
    tagline: "Private engineering audit pinpointing prefix-cache breaks, token waste, tool errors & overfitting — optional $0 public publish.",
    deliverables: [
      "60 OS-sandboxed trials with wire-level SHA-256 prefix stability & Call-1 vs. Intra-Trial KV split",
      "EvalPlus visible-vs-hidden overfitting gap, length-cutoff taxonomy & prioritized remediation brief",
      "Strictly private by default — includes one-click $0 opt-in to publish onto the public Arena Leaderboard",
    ],
  },
};

export const SEASON_0_VERIFIED_RECORDS = {
  season_id: "season-0",
  run_id: "modal-harness-eval-v6-1798857217",
  modal_app_id: "ap-Iga4GiamcuspuVQEUUJY6H",
  suite_version: "arena-s0-v6.0.0",
  suite_sha256: "376e464e3964eda7eed3c179d726314881672d532d7228ccb164990a60629a1f",
  model_id: "DeepSeek-V4.1-Flash-1214",
  hardware_profile: "2x 600W RTX PRO 6000 Blackwell · HEAV3NS-FLOW x HyperFlare 0.8.1",
  preflight_proofs: "44/44",
  infra_errors: 0,
  paired_mde_80_pp: 8.09,
  gpu_prefix_reuse_pct: 95.01,
  spec_acceptance_pct: 63.52,
  resident_boss: {
    catalog_id: "MA-001",
    name: "MEOWACC",
    runtime: "heav3ns-micro v1.1.54 (Zero-Unsafe Rust)",
    binary_sha256: "a25b9b03024c6623c303450f5ea731e6b22aac975323d5f3fe7d8ff6a75a8d9e",
    affiliation: "HEAV3NS",
    role: "Founding Resident Boss (Frozen Season 0 Record)",
    signature_ability: "PIERCE THE HEAV3NS",
    passive_ability: "Prefix Reuse (82.8% cold a1 Call-1 cache · 95.01% GPU KV)",
    emergency_ability: "HOTFIX (disabled mid-season on frozen boss records)",
    known_weakness: "Post-announcement regressions · 4 caught --local-only HTTP 403 failover leaks · 3/60 prefix-drift trials",
    disposition: "Attempting retirement",
    metrics: {
      macro_accuracy_pct: 93.33,
      passed: 56,
      trials: 60,
      pass_pow_3_pct: 90.0,
      rerun_flip_pct: 3.3,
      visible_only_illusion_pp: 1.67,
      cost_per_trial_usd: 0.00548,
      cost_per_solve_usd: 0.00587,
      latency_mean_s: 15.88,
      latency_p50_s: 12.42,
      startup_p50_ms: 65.7,
      harness_overhead_s: 0.215,
      harness_overhead_pct: 1.35,
      prefix_stability_pct: 97.29,
      intra_kv_pct: 93.5,
      composite_70_30: 100.0,
      pareto_frontiers: "4/4",
    },
  },
  control_baseline: {
    name: "bare-swe-loop",
    runtime: "bare-swe-loop v4.1.0 (6-Tool Parallel Streaming Node.js)",
    metrics: {
      macro_accuracy_pct: 91.67,
      passed: 55,
      trials: 60,
      pass_pow_3_pct: 85.0,
      rerun_flip_pct: 6.7,
      visible_only_illusion_pp: 3.33,
      cost_per_trial_usd: 0.00687,
      cost_per_solve_usd: 0.00749,
      latency_mean_s: 20.5,
      latency_p50_s: 16.66,
      startup_p50_ms: 253.8,
      harness_overhead_s: 1.463,
      harness_overhead_pct: 7.14,
      prefix_stability_pct: 100.0,
      intra_kv_pct: 95.4,
      tool_error_rate_pct: 10.88,
      tool_recovery_rate_pct: 90.6,
      composite_70_30: 92.7,
      pareto_frontiers: "0/4 (Dominated)",
    },
  },
  statistical_verdict: {
    accuracy_rank: "Statistical tie (=1) — +1.67 pp, 95% CI [0.0, +5.0], boot p = 0.638, McNemar p = 1.0",
    cost_win: "Statistically significant — -20.2% cost/trial (p = 0.032, ratio 1.25x [1.02x, 1.54x])",
    latency_win: "Statistically significant — -22.5% wall latency (p = 0.010, ratio 1.29x [1.07x, 1.56x])",
  },
} as const;

export const ARENA_DIVISIONS = [
  { id: "precision", name: "Precision", championship: "The Perfect Execution", metric: "Hidden pass rate % & lowest EvalPlus illusion gap", gate: "100% coverage · 0 integrity flags · Tier-3 CI exclusion for sole crown" },
  { id: "velocity", name: "Velocity", championship: "Beyond the Horizon", metric: "Passing-trial p50 solve latency & pure plumbing overhead", gate: ">= 80% accuracy · C=1 uncontended parity" },
  { id: "economy", name: "Economy", championship: "The Golden Circuit", metric: "Verified cost per solved task ($/solve) & uncached tokens/solve", gate: ">= 80% accuracy · penalizes failed retries automatically" },
  { id: "memory", name: "Memory", championship: "Infinite Recall", metric: "Intra-trial KV reuse (Calls 2..N) x SHA-256 prefix stability", gate: ">= 80% accuracy · >= 2.0 mean calls/trial" },
  { id: "endurance", name: "Endurance", championship: "The Last Process", metric: "Multi-file long-horizon completion with 0 aborts/timeouts", gate: ">= 80% accuracy · 0 crashes or runaway kills" },
  { id: "recovery", name: "Recovery", championship: "Second Wind", metric: "Post-error pass recovery rate after tool errors or cutoffs", gate: ">= 80% accuracy · proxy tool-error instrumentation" },
  { id: "consistency", name: "Consistency", championship: "Absolute Resolve", metric: "pass^3 unanimous reliability & lowest rerun_flip variance", gate: ">= 80% accuracy · 3 counterbalanced attempts/task" },
  { id: "grand", name: "Grand Championship", championship: "Pierce the HEAV3NS", metric: "70/30 Composite Index + Pareto optimality across w=50..85%", gate: "pass^3 >= 70% · Tier-3 superiority required to dethrone MA-001" },
] as const;

export async function sha256Hex(text: string): Promise<string> {
  const bytes = await sha256Bytes(new TextEncoder().encode(text));
  return bytesToHex(bytes);
}

export function randomHex(byteLen: number): string {
  const buf = new Uint8Array(byteLen);
  crypto.getRandomValues(buf);
  return bytesToHex(buf);
}

export function jsonNoStore(payload: unknown, status = 200): Response {
  return Response.json(payload, {
    status,
    headers: { "cache-control": "no-store", "x-meowacc-schema": "meowacc.arena/v1" },
  });
}

export function jsonPublic(payload: unknown, maxAge = 10): Response {
  return Response.json(payload, {
    status: 200,
    headers: {
      "cache-control": `public, max-age=${maxAge}, must-revalidate`,
      "x-meowacc-schema": "meowacc.arena/v1",
    },
  });
}

export function formatShuttlePublic(row: ShuttleRow, nowMs: number) {
  const used = Number(row.reserved_slots || 0) + Number(row.booked_slots || 0);
  const remaining = Math.max(0, Number(row.capacity) - used);
  const cutoffOpen = nowMs < Number(row.cutoff_at_ms);
  const effectiveStatus =
    row.status === "open" && !cutoffOpen
      ? "sealed_awaiting_settlement"
      : row.status === "open" && remaining === 0
        ? "full"
        : row.status;
  return {
    shuttle_id: row.shuttle_id,
    season_id: row.season_id,
    title: row.title,
    cadence_kind: row.cadence_kind,
    suite_version: row.suite_version,
    suite_sha256: row.suite_sha256,
    model_id: row.model_id,
    hardware_profile: row.hardware_profile,
    capacity: Number(row.capacity),
    reserved_slots: Number(row.reserved_slots),
    booked_slots: Number(row.booked_slots),
    cleared_slots: Number(row.cleared_slots),
    remaining_slots: remaining,
    max_gpu_spend_cap_usd: Number((Number(row.max_gpu_spend_cap_cents) / 100).toFixed(2)),
    cutoff_at_ms: Number(row.cutoff_at_ms),
    cutoff_at_iso: new Date(Number(row.cutoff_at_ms)).toISOString(),
    settlement_target_at_ms: Number(row.settlement_target_at_ms),
    settlement_target_at_iso: new Date(Number(row.settlement_target_at_ms)).toISOString(),
    launch_at_ms: Number(row.launch_at_ms),
    launch_at_iso: new Date(Number(row.launch_at_ms)).toISOString(),
    status: effectiveStatus,
    bookable: effectiveStatus === "open" && remaining > 0 && cutoffOpen,
  };
}

export function isValidEmail(v: string): boolean {
  return /^[^\s@]{1,64}@[^\s@]{1,190}\.[^\s@]{2,32}$/.test(v);
}

export function isValidImageRef(v: string): boolean {
  if (v.length < 4 || v.length > 256 || /\s/.test(v)) return false;
  return /^[a-z0-9._/-]+(?::[a-zA-Z0-9._-]+)?(?:@sha256:[a-f0-9]{64})?$/.test(v);
}

export function isValidSha256Hex(v: string): boolean {
  return /^[a-f0-9]{64}$/i.test(v);
}

export async function readBoundedText(request: Request, maxBytes: number): Promise<string | null> {
  const cl = Number(request.headers.get("content-length") ?? "0");
  if (cl > maxBytes) return null;
  const text = await request.text();
  if (new TextEncoder().encode(text).byteLength > maxBytes) return null;
  return text;
}

export async function verifyStripeWebhookSignature(
  rawBody: string,
  sigHeader: string | null,
  webhookSecret: string,
  nowSecs = Math.floor(Date.now() / 1000)
): Promise<boolean> {
  if (!sigHeader || !webhookSecret || isPlaceholderSecret(webhookSecret)) return false;
  let timestamp = "";
  const signatures: string[] = [];
  for (const part of sigHeader.split(",")) {
    const idx = part.indexOf("=");
    if (idx <= 0) continue;
    const k = part.slice(0, idx).trim();
    const v = part.slice(idx + 1).trim();
    if (k === "t") timestamp = v;
    if (k === "v1") signatures.push(v.toLowerCase());
  }
  const tsNum = Number(timestamp);
  if (!Number.isFinite(tsNum) || signatures.length === 0) return false;
  if (Math.abs(nowSecs - tsNum) > STRIPE_TOLERANCE_SECS) return false;

  const key = await crypto.subtle.importKey(
    "raw",
    new TextEncoder().encode(webhookSecret),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"]
  );
  const macBuf = await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(`${timestamp}.${rawBody}`));
  const expectedHex = bytesToHex(new Uint8Array(macBuf));

  for (const sig of signatures) {
    if (sig.length === expectedHex.length && (await constantTimeEqualSecret(sig, expectedHex))) {
      return true;
    }
  }
  return false;
}

const ALLOWED_STRIPE_CHECKOUT_HOSTS = new Set([
  "checkout.stripe.com",
  "billing.stripe.com",
]);

export function assertSafeStripeBaseUrl(raw: string): string | null {
  const base = raw.trim().replace(/\/+$/, "");
  const lower = base.toLowerCase();
  const safe =
    lower.startsWith("https://") ||
    lower.startsWith("http://127.0.0.1") ||
    lower.startsWith("http://localhost") ||
    lower.startsWith("http://[::1]");
  return safe ? base : null;
}

export function isTrustedStripeCheckoutUrl(raw: string): boolean {
  try {
    const parsed = new URL(raw);
    return parsed.protocol === "https:" && ALLOWED_STRIPE_CHECKOUT_HOSTS.has(parsed.hostname.toLowerCase());
  } catch {
    return false;
  }
}

export async function createStripeCheckoutSession(
  env: ArenaEnvLike,
  params: {
    reservationId: string;
    idempotencyKey: string;
    shuttle: ShuttleRow;
    tier: ArenaTierSpec;
    agentName: string;
    agentVersion: string;
    imageRef: string;
    contactEmail: string;
    holdExpiresAtMs: number;
  }
): Promise<{ ok: true; sessionId: string; checkoutUrl: string; mode: "stripe_live" | "dry_run" } | { ok: false; error: string }> {
  const origin = (env.MEOWACC_PUBLIC_ORIGIN ?? "https://meowacc.com").replace(/\/+$/, "");
  if (!env.STRIPE_SECRET_KEY || isPlaceholderSecret(env.STRIPE_SECRET_KEY)) {
    return {
      ok: true,
      sessionId: `cs_dryrun_${params.reservationId}`,
      checkoutUrl: `${origin}/arena/shuttles?dryrun_reservation=${encodeURIComponent(params.reservationId)}`,
      mode: "dry_run",
    };
  }

  const apiBase = assertSafeStripeBaseUrl(env.ARENA_STRIPE_API_BASE ?? "https://api.stripe.com");
  if (!apiBase) {
    return { ok: false, error: "unsafe_stripe_api_base_url" };
  }
  const form = new URLSearchParams();
  form.set("mode", "payment");
  form.set("submit_type", "book");
  form.set("billing_address_collection", "required");
  form.set("allow_promotion_codes", "false");
  form.set("payment_method_types[0]", "card");
  form.set("payment_method_options[card][request_three_d_secure]", "automatic");
  form.set("customer_email", params.contactEmail);
  form.set("expires_at", String(Math.floor(params.holdExpiresAtMs / 1000)));
  form.set("success_url", `${origin}/arena/shuttles?booked=${encodeURIComponent(params.reservationId)}&shuttle=${encodeURIComponent(params.shuttle.shuttle_id)}`);
  form.set("cancel_url", `${origin}/arena/shuttles?cancelled=${encodeURIComponent(params.reservationId)}`);
  form.set("client_reference_id", params.reservationId);
  form.set("line_items[0][quantity]", "1");
  form.set("line_items[0][price_data][currency]", "usd");
  form.set("line_items[0][price_data][unit_amount]", String(params.tier.amount_cents));
  form.set("line_items[0][price_data][product_data][name]", `${params.tier.name} · ${params.shuttle.shuttle_id}`);
  form.set(
    "line_items[0][price_data][product_data][description]",
    `${params.agentName} ${params.agentVersion} · Scheduled Blackwell launch ${new Date(params.shuttle.launch_at_ms).toISOString().slice(0, 10)} (runs strictly after payout clears; zero custom Dockerfile debugging).`
  );
  form.set("metadata[product]", "meowacc_agent_arena");
  form.set("metadata[reservation_id]", params.reservationId);
  form.set("metadata[shuttle_id]", params.shuttle.shuttle_id);
  form.set("metadata[tier]", params.tier.id);
  form.set("metadata[image_ref]", params.imageRef.slice(0, 480));
  form.set("payment_intent_data[metadata][product]", "meowacc_agent_arena");
  form.set("payment_intent_data[metadata][reservation_id]", params.reservationId);
  form.set("payment_intent_data[metadata][shuttle_id]", params.shuttle.shuttle_id);

  try {
    const resp = await fetch(`${apiBase}/v1/checkout/sessions`, {
      method: "POST",
      redirect: "manual",
      signal: AbortSignal.timeout(10_000),
      headers: {
        authorization: `Bearer ${env.STRIPE_SECRET_KEY}`,
        "content-type": "application/x-www-form-urlencoded",
        "idempotency-key": `arena-checkout-${params.idempotencyKey.slice(0, 180)}`,
      },
      body: form.toString(),
    });
    if (resp.status >= 300 && resp.status < 400) {
      return { ok: false, error: `stripe_unexpected_redirect_${resp.status}` };
    }
    const raw = (await resp.json().catch(() => ({}))) as {
      id?: string;
      url?: string;
      error?: { message?: string };
    };
    if (!resp.ok || !raw.id || !raw.url) {
      return { ok: false, error: raw.error?.message ?? `stripe_checkout_http_${resp.status}` };
    }
    const isLoopbackMock = apiBase.startsWith("http://");
    if (!isLoopbackMock && !isTrustedStripeCheckoutUrl(raw.url)) {
      return { ok: false, error: "untrusted_stripe_checkout_url" };
    }
    return { ok: true, sessionId: raw.id, checkoutUrl: raw.url, mode: "stripe_live" };
  } catch (err) {
    return { ok: false, error: `stripe_network_error: ${String(err)}` };
  }
}

const ARENA_DEMO_VIDEO_R2_KEY = "arena/demos/MEOWACC_HyperFlare_Capability_Launch_v1.0.0.mp4";

function parseSingleByteRange(rawHeader: string, totalSize: number): { start: number; end: number } | "invalid" {
  const m = /^bytes=(\d*)-(\d*)$/i.exec(rawHeader.trim());
  if (!m || totalSize <= 0) return "invalid";
  const [, rawStart, rawEnd] = m;
  if (!rawStart && !rawEnd) return "invalid";
  if (!rawStart) {
    const suffix = Number(rawEnd);
    if (!Number.isFinite(suffix) || suffix <= 0) return "invalid";
    const len = Math.min(totalSize, suffix);
    return { start: totalSize - len, end: totalSize - 1 };
  }
  const start = Number(rawStart);
  const end = rawEnd ? Math.min(totalSize - 1, Number(rawEnd)) : totalSize - 1;
  if (!Number.isFinite(start) || !Number.isFinite(end) || start < 0 || start >= totalSize || end < start) {
    return "invalid";
  }
  return { start, end };
}

export async function serveArenaDemoVideoFromR2(request: Request, env: ArenaEnvLike): Promise<Response> {
  if (!env.ARTIFACTS) {
    return jsonNoStore({ error: "r2_not_configured" }, 503);
  }
  const method = request.method.toUpperCase();
  const baseHeaders: Record<string, string> = {
    "content-type": "video/mp4",
    "accept-ranges": "bytes",
    "cache-control": "public, max-age=86400",
    "cross-origin-resource-policy": "same-origin",
    "x-meowacc-media-source": "cloudflare-r2",
  };

  if (method === "HEAD") {
    const meta =
      typeof env.ARTIFACTS.head === "function"
        ? await env.ARTIFACTS.head(ARENA_DEMO_VIDEO_R2_KEY)
        : ((await env.ARTIFACTS.get(ARENA_DEMO_VIDEO_R2_KEY)) as { size?: number; httpEtag?: string; etag?: string } | null);
    if (!meta || typeof meta.size !== "number") {
      return jsonNoStore({ error: "demo_video_not_found" }, 404);
    }
    const headers = new Headers(baseHeaders);
    headers.set("content-length", String(meta.size));
    const etag = meta.httpEtag ?? meta.etag;
    if (etag) headers.set("etag", etag);
    return new Response(null, { status: 200, headers });
  }

  const rangeHeader = request.headers.get("range");
  if (rangeHeader) {
    const meta =
      typeof env.ARTIFACTS.head === "function"
        ? await env.ARTIFACTS.head(ARENA_DEMO_VIDEO_R2_KEY)
        : ((await env.ARTIFACTS.get(ARENA_DEMO_VIDEO_R2_KEY)) as { size?: number; httpEtag?: string; etag?: string } | null);
    if (!meta || typeof meta.size !== "number") {
      return jsonNoStore({ error: "demo_video_not_found" }, 404);
    }
    const parsed = parseSingleByteRange(rangeHeader, meta.size);
    if (parsed === "invalid") {
      const headers = new Headers(baseHeaders);
      headers.set("content-range", `bytes */${meta.size}`);
      return new Response(null, { status: 416, headers });
    }
    const length = parsed.end - parsed.start + 1;
    const sliced = (await env.ARTIFACTS.get(ARENA_DEMO_VIDEO_R2_KEY, {
      range: { offset: parsed.start, length },
    })) as { body?: ReadableStream<Uint8Array> | null; arrayBuffer?: () => Promise<ArrayBuffer>; httpEtag?: string; etag?: string } | null;
    if (!sliced) {
      return jsonNoStore({ error: "demo_video_not_found" }, 404);
    }
    const headers = new Headers(baseHeaders);
    headers.set("content-range", `bytes ${parsed.start}-${parsed.end}/${meta.size}`);
    headers.set("content-length", String(length));
    const etag = sliced.httpEtag ?? sliced.etag ?? meta.httpEtag ?? meta.etag;
    if (etag) headers.set("etag", etag);
    const payload = sliced.body ?? (sliced.arrayBuffer ? await sliced.arrayBuffer() : null);
    return new Response(payload, { status: 206, headers });
  }

  const fullObj = (await env.ARTIFACTS.get(ARENA_DEMO_VIDEO_R2_KEY)) as {
    size?: number;
    body?: ReadableStream<Uint8Array> | null;
    arrayBuffer?: () => Promise<ArrayBuffer>;
    httpEtag?: string;
    etag?: string;
  } | null;
  if (!fullObj) {
    return jsonNoStore({ error: "demo_video_not_found" }, 404);
  }
  const headers = new Headers(baseHeaders);
  if (typeof fullObj.size === "number") headers.set("content-length", String(fullObj.size));
  const etag = fullObj.httpEtag ?? fullObj.etag;
  if (etag) headers.set("etag", etag);
  const payload = fullObj.body ?? (fullObj.arrayBuffer ? await fullObj.arrayBuffer() : null);
  return new Response(payload, { status: 200, headers });
}
