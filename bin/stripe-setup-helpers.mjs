// [LAYER: UI]
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

export function loadEnvDefaults(targetEnv, explicitPath) {
  const filePath = explicitPath ? path.resolve(explicitPath) : path.resolve(".env");
  if (!fs.existsSync(filePath)) return targetEnv;
  const raw = fs.readFileSync(filePath, "utf8");
  for (const rawLine of raw.split(/\r?\n/)) {
    const trimmed = rawLine.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;
    const withoutExport = trimmed.startsWith("export ") ? trimmed.slice(7).trimStart() : trimmed;
    const eqIdx = withoutExport.indexOf("=");
    if (eqIdx <= 0) continue;
    const key = withoutExport.slice(0, eqIdx).trim();
    if (!key || targetEnv[key]) continue;
    let val = withoutExport.slice(eqIdx + 1).trim();
    if (
      (val.startsWith('"') && val.endsWith('"') && val.length >= 2) ||
      (val.startsWith("'") && val.endsWith("'") && val.length >= 2)
    ) {
      val = val.slice(1, -1);
    }
    if (val) targetEnv[key] = val;
  }
  return targetEnv;
}

export function redactSecret(val) {
  const s = String(val ?? "").trim();
  if (!s) return "unset";
  const prefix = s.includes("_") ? s.split("_").slice(0, 2).join("_") : s.slice(0, 4);
  return `${prefix}_***REDACTED***(${s.length} chars)`;
}

export function encodeFormEntries(entries) {
  const sp = new URLSearchParams();
  for (const [k, v] of entries) {
    if (v !== undefined && v !== null) {
      sp.append(k, String(v));
    }
  }
  return sp.toString();
}

export async function stripeRequest(apiBase, secretKey, method, pathStr, formEntries = null) {
  const headers = { Authorization: `Bearer ${secretKey}` };
  const init = { method, headers };
  if (formEntries) {
    headers["Content-Type"] = "application/x-www-form-urlencoded";
    init.body = encodeFormEntries(formEntries);
  }
  const resp = await fetch(`${apiBase.replace(/\/+$/, "")}${pathStr}`, init);
  const text = await resp.text();
  let parsed = {};
  try {
    parsed = JSON.parse(text);
  } catch {
    parsed = { raw: text };
  }
  if (!resp.ok) {
    const msg = parsed?.error?.message || `HTTP ${resp.status}`;
    const err = new Error(`Stripe API ${method} ${pathStr} failed: ${msg}`);
    err.status = resp.status;
    throw err;
  }
  return parsed;
}

export function validateKeyParity(secretKey, publishableKey) {
  if (!secretKey) throw new Error("STRIPE_SECRET_KEY is required");
  const skLive = secretKey.startsWith("sk_live_") || secretKey.startsWith("rk_live_");
  if (publishableKey) {
    const pkLive = publishableKey.startsWith("pk_live_");
    if (skLive !== pkLive) {
      throw new Error(
        `Stripe key mode mismatch: secret key is ${skLive ? "live" : "test"} while publishable key is ${pkLive ? "live" : "test"}`,
      );
    }
  }
  return { mode: skLive ? "live" : "test" };
}

export function upsertEnvFile(filePath, updates) {
  const abs = path.resolve(filePath);
  const existing = fs.existsSync(abs) ? fs.readFileSync(abs, "utf8") : "";
  const lines = existing ? existing.split(/\r?\n/) : [];
  const remaining = new Map(Object.entries(updates));
  const writtenKeys = new Set();
  let out = lines.map((line) => {
    const active = /^\s*(?:export\s+)?([A-Z0-9_]+)\s*=/.exec(line);
    if (!active) return line;
    const key = active[1];
    if (!remaining.has(key)) {
      return writtenKeys.has(key) ? `# ${line} # deduplicated by stripe-setup` : line;
    }
    const val = remaining.get(key);
    remaining.delete(key);
    writtenKeys.add(key);
    return `${key}=${val}`;
  });
  out = out.map((line) => {
    const commented = /^\s*#\s*(?:export\s+)?([A-Z0-9_]+)\s*=/.exec(line);
    if (!commented) return line;
    const key = commented[1];
    if (!remaining.has(key)) return line;
    const val = remaining.get(key);
    remaining.delete(key);
    writtenKeys.add(key);
    return `${key}=${val}`;
  });
  for (const [key, val] of remaining.entries()) {
    out.push(`${key}=${val}`);
  }
  fs.writeFileSync(abs, `${out.join("\n").replace(/\n+$/, "")}\n`, { encoding: "utf8", mode: 0o600 });
  try {
    fs.chmodSync(abs, 0o600);
  } catch {
    // Ignore on platforms where chmod is unsupported
  }
}

export function inspectStripeCliStatus() {
  const ver = spawnSync("stripe", ["--version"], { encoding: "utf8" });
  if (ver.status !== 0) {
    return { installed: false, version: null, accountId: null, displayName: null };
  }
  const cfg = spawnSync("stripe", ["config", "--list"], { encoding: "utf8" });
  const text = `${cfg.stdout || ""}\n${cfg.stderr || ""}`;
  const acctMatch = /account_id\s*=\s*'([^']+)'/.exec(text);
  const nameMatch = /display_name\s*=\s*'([^']+)'/.exec(text);
  return {
    installed: true,
    version: (ver.stdout || "").trim(),
    accountId: acctMatch ? acctMatch[1] : null,
    displayName: nameMatch ? nameMatch[1] : null,
  };
}

export function resolveEnvPrice(env, primaryKey, aliasKey) {
  return (env[primaryKey] || (aliasKey ? env[aliasKey] : "") || "").trim();
}

export function formatTiersReport(tiersCatalog, env, jsonMode) {
  const tiers = tiersCatalog.map((t) => ({
    ...t,
    stripePricesConfigured: Object.fromEntries(
      t.priceEnvKeys.map(({ primary, alias }) => [
        primary,
        Boolean(resolveEnvPrice(env, primary, alias)),
      ]),
    ),
  }));
  const portalConfigured = Boolean(
    (env.STRIPE_BILLING_PORTAL_CONFIG_ID || env.MEOWACC_STRIPE_BILLING_PORTAL_CONFIG_ID || "").trim(),
  );
  if (jsonMode) {
    return {
      exitCode: 0,
      output: JSON.stringify({ ok: true, tiers, billingPortalConfigured: portalConfigured }, null, 2),
      tiers,
    };
  }
  const lines = ["MEOW/ACC Workspace & HEAV3NS-CODE Subscription Tiers:"];
  for (const t of tiers) {
    const priceStr =
      t.monthlyPriceCents === 0
        ? "$0/mo"
        : `$${t.monthlyPriceCents / 100}/mo ($${t.annualTotalCents / 100}/yr)`;
    const pricesState = t.priceEnvKeys.length
      ? t.priceEnvKeys
          .map(({ primary }) => `${primary}=${t.stripePricesConfigured[primary] ? "SET" : "MISSING"}`)
          .join(", ")
      : "free (no Stripe price needed)";
    lines.push(
      `  - ${t.name.padEnd(13)} (${t.tier.padEnd(10)}) | ${priceStr.padEnd(20)} | seats=${String(t.seatLimit).padEnd(3)} windows=${String(t.maxConcurrentWorkspaces).padEnd(2)} | swarm=${t.agentSwarmEnabled} criticalReview=${t.criticalReviewEnabled} | byokMarkup=0% | ${pricesState}`,
    );
  }
  const portalId =
    (env.STRIPE_BILLING_PORTAL_CONFIG_ID || env.MEOWACC_STRIPE_BILLING_PORTAL_CONFIG_ID || "").trim();
  lines.push(
    `  Billing Portal Config: ${portalConfigured ? portalId : "MISSING (run --provision)"}`,
  );
  return { exitCode: 0, output: lines.join("\n"), tiers };
}
