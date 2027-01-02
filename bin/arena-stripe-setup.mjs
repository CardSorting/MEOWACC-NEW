#!/usr/bin/env node
// [LAYER: INFRASTRUCTURE]
// Idempotent Stripe Webhook Provisioner & Live Auditor for MA-003 AGENT ARENA
// (modeled on MEOW96 `bin/stripe-setup.mjs` — zero secret printing, zero clobbering of
// existing `/api/billing/webhooks/stripe` endpoint or `STRIPE_WEBHOOK_SECRET`).
//
// Usage:
//   node bin/arena-stripe-setup.mjs --audit
//   node bin/arena-stripe-setup.mjs --provision [--sync-wrangler]

import fs from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";

const ARENA_WEBHOOK_URL = "https://meowacc.com/api/arena/v1/webhooks/stripe";
const ARENA_WEBHOOK_EVENTS = [
  "checkout.session.completed",
  "checkout.session.expired",
  "checkout.session.async_payment_succeeded",
  "checkout.session.async_payment_failed",
  "payment_intent.payment_failed",
  "payment_intent.canceled",
  "payout.paid",
  "payout.failed",
  "payout.canceled",
  "charge.refunded",
  "charge.dispute.created",
  "charge.dispute.closed",
  "radar.early_fraud_warning.created",
];

function loadDotEnv(envPath) {
  const out = {};
  if (!fs.existsSync(envPath)) return out;
  for (const line of fs.readFileSync(envPath, "utf8").split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;
    const eq = trimmed.indexOf("=");
    if (eq <= 0) continue;
    const k = trimmed.slice(0, eq).trim();
    const v = trimmed.slice(eq + 1).trim().replace(/^['"]|['"]$/g, "");
    out[k] = v;
  }
  return out;
}

function upsertEnvKey(envPath, key, value) {
  const raw = fs.existsSync(envPath) ? fs.readFileSync(envPath, "utf8") : "";
  const lines = raw.length > 0 ? raw.split(/\r?\n/) : [];
  let updated = false;
  const next = lines.map((line) => {
    if (line.trim().startsWith(`${key}=`)) {
      updated = true;
      return `${key}=${value}`;
    }
    return line;
  });
  if (!updated) {
    if (next.length > 0 && next[next.length - 1] !== "") next.push("");
    next.push(`${key}=${value}`);
  }
  fs.writeFileSync(envPath, `${next.join("\n").replace(/\n+$/, "")}\n`, { mode: 0o600 });
}

async function stripeCall(secretKey, method, apiPath, formEntries = null) {
  const headers = { authorization: `Bearer ${secretKey}` };
  let body;
  if (formEntries) {
    const params = new URLSearchParams();
    for (const [k, v] of formEntries) params.append(k, v);
    headers["content-type"] = "application/x-www-form-urlencoded";
    body = params.toString();
  }
  const resp = await fetch(`https://api.stripe.com${apiPath}`, {
    method,
    redirect: "manual",
    signal: AbortSignal.timeout(15_000),
    headers,
    body,
  });
  const json = await resp.json().catch(() => ({}));
  return { status: resp.status, ok: resp.ok, json };
}

function syncSecretToWrangler(secretName, secretValue) {
  const res = spawnSync("npx", ["wrangler", "secret", "put", secretName], {
    cwd: path.resolve("cloudflare"),
    input: `${secretValue}\n`,
    encoding: "utf8",
    stdio: ["pipe", "pipe", "pipe"],
  });
  if (res.status !== 0) {
    throw new Error(`wrangler secret put ${secretName} failed (rc=${res.status}): ${res.stderr || res.stdout}`);
  }
}

async function main() {
  const args = new Set(process.argv.slice(2));
  const doProvision = args.has("--provision");
  const doSyncWrangler = args.has("--sync-wrangler");
  const envPath = path.resolve(".env");
  const dotEnv = loadDotEnv(envPath);
  const secretKey = (process.env.STRIPE_SECRET_KEY || dotEnv.STRIPE_SECRET_KEY || "").trim();
  if (!secretKey) {
    console.error("Missing STRIPE_SECRET_KEY in environment or .env");
    process.exit(1);
  }

  const list = await stripeCall(secretKey, "GET", "/v1/webhook_endpoints?limit=50");
  if (!list.ok) {
    console.error("Stripe GET /v1/webhook_endpoints failed:", list.status, list.json?.error?.message);
    process.exit(1);
  }
  const endpoints = Array.isArray(list.json?.data) ? list.json.data : [];
  const arenaEp = endpoints.find((e) => e.url === ARENA_WEBHOOK_URL);

  console.log(`Stripe account webhook endpoints found: ${endpoints.length}`);
  for (const ep of endpoints) {
    console.log(`  - ${ep.id} [${ep.status}] ${ep.url} (${(ep.enabled_events || []).length} events)`);
  }

  if (!doProvision) {
    if (!arenaEp) {
      console.log(`\nAUDIT: Missing Arena webhook endpoint (${ARENA_WEBHOOK_URL}). Run with --provision --sync-wrangler.`);
      process.exit(2);
    }
    const have = new Set(arenaEp.enabled_events || []);
    const missing = ARENA_WEBHOOK_EVENTS.filter((e) => !have.has(e) && !have.has("*"));
    if (missing.length > 0 || arenaEp.status !== "enabled") {
      console.log(`\nAUDIT: Endpoint ${arenaEp.id} status=${arenaEp.status}, missing ${missing.length} event(s):`, missing);
      process.exit(2);
    }
    console.log(`\nAUDIT OK: ${arenaEp.id} (${ARENA_WEBHOOK_URL}) is enabled with all ${ARENA_WEBHOOK_EVENTS.length}/${ARENA_WEBHOOK_EVENTS.length} Breakwater events.`);
    return;
  }

  if (arenaEp) {
    const entries = [
      ["description", "MEOW/ACC MA-003 Agent Arena — Zero-Overdraft Breakwater Settlement Webhook"],
      ["disabled", "false"],
      ...ARENA_WEBHOOK_EVENTS.map((ev) => ["enabled_events[]", ev]),
    ];
    const upd = await stripeCall(secretKey, "POST", `/v1/webhook_endpoints/${arenaEp.id}`, entries);
    if (!upd.ok) {
      console.error("Stripe update webhook failed:", upd.status, upd.json?.error?.message);
      process.exit(1);
    }
    console.log(`Updated existing Arena webhook ${arenaEp.id} -> ${ARENA_WEBHOOK_EVENTS.length} Breakwater events enabled.`);
    if (doSyncWrangler && dotEnv.ARENA_STRIPE_WEBHOOK_SECRET) {
      syncSecretToWrangler("ARENA_STRIPE_WEBHOOK_SECRET", dotEnv.ARENA_STRIPE_WEBHOOK_SECRET);
      console.log("Synced existing ARENA_STRIPE_WEBHOOK_SECRET from .env to Cloudflare Worker (value redacted).");
    }
    return;
  }

  const createEntries = [
    ["url", ARENA_WEBHOOK_URL],
    ["description", "MEOW/ACC MA-003 Agent Arena — Zero-Overdraft Breakwater Settlement Webhook"],
    ...ARENA_WEBHOOK_EVENTS.map((ev) => ["enabled_events[]", ev]),
  ];
  const created = await stripeCall(secretKey, "POST", "/v1/webhook_endpoints", createEntries);
  if (!created.ok) {
    console.error("Stripe create webhook failed:", created.status, created.json?.error?.message);
    process.exit(1);
  }
  const newId = created.json?.id;
  const newSecret = typeof created.json?.secret === "string" ? created.json.secret : "";
  console.log(`Created live Stripe webhook endpoint ${newId} -> ${ARENA_WEBHOOK_URL} (${ARENA_WEBHOOK_EVENTS.length} events).`);
  if (!newSecret.startsWith("whsec_")) {
    console.error("Stripe did not return a whsec_ signing secret on creation.");
    process.exit(1);
  }

  // Persist strictly to mode-0600 local .env and Cloudflare Worker secret (ZERO stdout echo!)
  upsertEnvKey(envPath, "ARENA_STRIPE_WEBHOOK_SECRET", newSecret);
  console.log("Persisted ARENA_STRIPE_WEBHOOK_SECRET to .env (mode 0600, value redacted).");
  if (doSyncWrangler) {
    syncSecretToWrangler("ARENA_STRIPE_WEBHOOK_SECRET", newSecret);
    console.log("Synced ARENA_STRIPE_WEBHOOK_SECRET to Cloudflare Worker meowacc-studio (value redacted).");
  }
}

main().catch((err) => {
  console.error("arena-stripe-setup error:", err.message || err);
  process.exit(1);
});
