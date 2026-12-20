#!/usr/bin/env node
/** [LAYER: UI] */
import { spawnSync } from "node:child_process";
import path from "node:path";
import { pathToFileURL } from "node:url";
import {
  formatTiersReport,
  inspectStripeCliStatus,
  loadEnvDefaults,
  redactSecret,
  resolveEnvPrice,
  stripeRequest,
  upsertEnvFile,
  validateKeyParity,
} from "./stripe-setup-helpers.mjs";

const DEFAULT_STRIPE_API_BASE = "https://api.stripe.com";

export const PLATFORM_WEBHOOK_EVENTS = [
  "checkout.session.completed",
  "checkout.session.async_payment_succeeded",
  "checkout.session.async_payment_failed",
  "customer.subscription.created",
  "customer.subscription.updated",
  "customer.subscription.deleted",
  "customer.subscription.paused",
  "customer.subscription.resumed",
  "invoice.paid",
  "invoice.payment_succeeded",
  "invoice.payment_failed",
];

export const SUBSCRIPTION_TIERS = [
  {
    tier: "solo",
    code: "solo",
    name: "Classic",
    monthlyPriceCents: 0,
    annualTotalCents: 0,
    byokMarkupBps: 0,
    selfServe: true,
    seatLimit: 1,
    maxConcurrentWorkspaces: 2,
    agentSwarmEnabled: false,
    criticalReviewEnabled: false,
    priceEnvKeys: [],
  },
  {
    tier: "native",
    code: "native",
    name: "Native",
    monthlyPriceCents: 1000,
    annualTotalCents: 9600,
    byokMarkupBps: 0,
    selfServe: true,
    seatLimit: 1,
    maxConcurrentWorkspaces: 4,
    agentSwarmEnabled: true,
    criticalReviewEnabled: false,
    priceEnvKeys: [
      { primary: "STRIPE_PRICE_NATIVE_MONTHLY", alias: "MEOWACC_STRIPE_PRICE_NATIVE_MONTHLY" },
      { primary: "STRIPE_PRICE_NATIVE_ANNUAL", alias: "MEOWACC_STRIPE_PRICE_NATIVE_ANNUAL" },
    ],
  },
  {
    tier: "studio",
    code: "studio",
    name: "Small Studio",
    monthlyPriceCents: 4900,
    annualTotalCents: 46800,
    byokMarkupBps: 0,
    selfServe: true,
    seatLimit: 15,
    maxConcurrentWorkspaces: 6,
    agentSwarmEnabled: true,
    criticalReviewEnabled: false,
    priceEnvKeys: [
      { primary: "STRIPE_PRICE_STUDIO_MONTHLY", alias: "MEOWACC_STRIPE_PRICE_STUDIO_MONTHLY" },
      { primary: "STRIPE_PRICE_STUDIO_ANNUAL", alias: "MEOWACC_STRIPE_PRICE_STUDIO_ANNUAL" },
    ],
  },
  {
    tier: "enterprise",
    code: "enterprise",
    name: "Enterprise",
    monthlyPriceCents: 29900,
    annualTotalCents: 298800,
    byokMarkupBps: 0,
    selfServe: true,
    seatLimit: 250,
    maxConcurrentWorkspaces: 32,
    agentSwarmEnabled: true,
    criticalReviewEnabled: true,
    priceEnvKeys: [
      {
        primary: "STRIPE_PRICE_ENTERPRISE_MONTHLY",
        alias: "MEOWACC_STRIPE_PRICE_ENTERPRISE_MONTHLY",
      },
      {
        primary: "STRIPE_PRICE_ENTERPRISE_ANNUAL",
        alias: "MEOWACC_STRIPE_PRICE_ENTERPRISE_ANNUAL",
      },
    ],
  },
];

export const PLAN_CATALOG = [
  {
    code: "native",
    name: "MEOW/ACC Native Mac Cockpit",
    description:
      "Signed, notarized Swift/AppKit macOS cockpit (MEOWACC / HEAV3NS-CODE) — 4 Mac Pods, Agent Swarm, Auto-Review, Computer Use, and 0% BYOK markup.",
    selfServe: true,
    prices: [
      {
        envKey: "STRIPE_PRICE_NATIVE_MONTHLY",
        aliasKey: "MEOWACC_STRIPE_PRICE_NATIVE_MONTHLY",
        interval: "month",
        intervalTag: "monthly",
        unitAmount: 1000,
      },
      {
        envKey: "STRIPE_PRICE_NATIVE_ANNUAL",
        aliasKey: "MEOWACC_STRIPE_PRICE_NATIVE_ANNUAL",
        interval: "year",
        intervalTag: "annual",
        unitAmount: 9600,
      },
    ],
  },
  {
    code: "studio",
    name: "MEOW/ACC Small Studio",
    description:
      "Flat team pricing for up to 15 seats & 6 concurrent HEAV3NS-CODE workspaces — 0% BYOK markup, Agent Swarm, Pro Desk rankings, and FinOps guardrails.",
    selfServe: true,
    prices: [
      {
        envKey: "STRIPE_PRICE_STUDIO_MONTHLY",
        aliasKey: "MEOWACC_STRIPE_PRICE_STUDIO_MONTHLY",
        interval: "month",
        intervalTag: "monthly",
        unitAmount: 4900,
      },
      {
        envKey: "STRIPE_PRICE_STUDIO_ANNUAL",
        aliasKey: "MEOWACC_STRIPE_PRICE_STUDIO_ANNUAL",
        interval: "year",
        intervalTag: "annual",
        unitAmount: 46800,
      },
    ],
  },
  {
    code: "enterprise",
    name: "MEOW/ACC Enterprise",
    description:
      "Flat org-wide license for up to 250 seats & 32 concurrent HEAV3NS-CODE workspaces — Full Access + Critical Review, Finance auditor seats, and SHA-256 GL packets.",
    selfServe: true,
    prices: [
      {
        envKey: "STRIPE_PRICE_ENTERPRISE_MONTHLY",
        aliasKey: "MEOWACC_STRIPE_PRICE_ENTERPRISE_MONTHLY",
        interval: "month",
        intervalTag: "monthly",
        unitAmount: 29900,
      },
      {
        envKey: "STRIPE_PRICE_ENTERPRISE_ANNUAL",
        aliasKey: "MEOWACC_STRIPE_PRICE_ENTERPRISE_ANNUAL",
        interval: "year",
        intervalTag: "annual",
        unitAmount: 298800,
      },
    ],
  },
];

export const PROMO_OFFERS = [
  {
    code: "MEOWFOUNDER",
    couponId: "meowacc_founder_25",
    name: "MEOW/ACC Founder 25% First Cycle",
    percentOff: 25,
    duration: "once",
    planCode: null,
  },
  {
    code: "NATIVE20",
    couponId: "meowacc_native_20",
    name: "Native Mac 20% Launch Discount",
    percentOff: 20,
    duration: "once",
    planCode: "native",
  },
  {
    code: "STUDIO20",
    couponId: "meowacc_studio_20",
    name: "Small Studio 20% Launch Discount",
    percentOff: 20,
    duration: "once",
    planCode: "studio",
  },
  {
    code: "HEAV3NSVIP",
    couponId: "meowacc_heav3ns_vip_30",
    name: "HEAV3NS VIP 30% Partner Credit",
    percentOff: 30,
    duration: "once",
    planCode: null,
  },
];

export function parseArgs(argv) {
  const opts = {
    help: false,
    tiers: false,
    verify: false,
    provision: false,
    stripeCli: false,
    listen: false,
    dryRun: false,
    forwardUrl: "http://127.0.0.1:8080/api/billing/webhooks/stripe",
    baseUrl: "",
    writeEnv: "",
    envFile: "",
    wranglerCommands: false,
    apiBase: "",
    json: false,
  };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === "-h" || arg === "--help") opts.help = true;
    else if (arg === "--tiers") opts.tiers = true;
    else if (arg === "--verify") opts.verify = true;
    else if (arg === "--provision") opts.provision = true;
    else if (arg === "--stripe-cli") opts.stripeCli = true;
    else if (arg === "--listen") opts.listen = true;
    else if (arg === "--dry-run") opts.dryRun = true;
    else if (arg === "--wrangler-commands") opts.wranglerCommands = true;
    else if (arg === "--json") opts.json = true;
    else if (arg === "--forward-url" && argv[i + 1]) opts.forwardUrl = argv[++i];
    else if (arg.startsWith("--forward-url=")) opts.forwardUrl = arg.slice("--forward-url=".length);
    else if (arg === "--base-url" && argv[i + 1]) opts.baseUrl = argv[++i];
    else if (arg.startsWith("--base-url=")) opts.baseUrl = arg.slice("--base-url=".length);
    else if (arg === "--write-env" && argv[i + 1]) opts.writeEnv = argv[++i];
    else if (arg.startsWith("--write-env=")) opts.writeEnv = arg.slice("--write-env=".length);
    else if (arg === "--env-file" && argv[i + 1]) opts.envFile = argv[++i];
    else if (arg.startsWith("--env-file=")) opts.envFile = arg.slice("--env-file=".length);
    else if (arg === "--api-base" && argv[i + 1]) opts.apiBase = argv[++i];
    else if (arg.startsWith("--api-base=")) opts.apiBase = arg.slice("--api-base=".length);
    else throw new Error(`Unknown option: ${arg}`);
  }
  return opts;
}

function usageText() {
  return [
    "MEOW/ACC Live Stripe Setup, Tiers & Verification CLI (GALXAI Strategy)",
    "",
    "Usage:",
    "  node bin/stripe-setup.mjs --tiers [--env-file .env] [--json]",
    "  node bin/stripe-setup.mjs --verify [--env-file .env] [--api-base <url>] [--json]",
    "  node bin/stripe-setup.mjs --provision --base-url <https://meowacc.com> [--write-env .env] [--wrangler-commands] [--api-base <url>]",
    "  node bin/stripe-setup.mjs --listen [--forward-url <url>] [--dry-run]",
    "  node bin/stripe-setup.mjs --stripe-cli [--env-file .env]",
    "",
    "Environment variables (auto-loaded from .env when running via CLI):",
    "  STRIPE_SECRET_KEY                  sk_live_... or sk_test_... (required for --verify/--provision)",
    "  STRIPE_PUBLISHABLE_KEY             pk_live_... or pk_test_... (checked for live/test parity)",
    "  STRIPE_PRICE_STUDIO_MONTHLY        Checked during --verify ($49/mo)",
    "  STRIPE_PRICE_STUDIO_ANNUAL         Checked during --verify ($468/yr)",
    "  STRIPE_PRICE_ENTERPRISE_MONTHLY    Checked during --verify ($299/mo)",
    "  STRIPE_PRICE_ENTERPRISE_ANNUAL     Checked during --verify ($2,988/yr)",
    "  STRIPE_BILLING_PORTAL_CONFIG_ID    Checked during --verify",
    "  STRIPE_WEBHOOK_SECRET              Checked during --verify (whsec_...)",
  ].join("\n");
}

function tiersReport(env, jsonMode) {
  return formatTiersReport(SUBSCRIPTION_TIERS, env, jsonMode);
}

async function runVerify(apiBase, secretKey, publishableKey, mode, env, jsonMode) {
  const account = await stripeRequest(apiBase, secretKey, "GET", "/v1/account");
  const webhooks = await stripeRequest(apiBase, secretKey, "GET", "/v1/webhook_endpoints?limit=100");
  const issues = [];
  let pricesResp;
  let pricesFetchError = null;
  try {
    pricesResp = await stripeRequest(apiBase, secretKey, "GET", "/v1/prices?limit=100");
  } catch (err) {
    pricesFetchError = err?.message || String(err);
    pricesResp = { data: [] };
    issues.push(`Failed to list Stripe prices: ${pricesFetchError}`);
  }
  const portalsResp = await stripeRequest(
    apiBase,
    secretKey,
    "GET",
    "/v1/billing_portal/configurations?limit=20",
  ).catch((err) => (err?.status === 404 ? { data: null } : { data: [] }));

  const livePricesById = new Map(
    (Array.isArray(pricesResp.data) ? pricesResp.data : []).map((p) => [p.id, p]),
  );
  const prices = {};
  const priceValidation = {};

  for (const plan of PLAN_CATALOG) {
    for (const p of plan.prices) {
      const configuredId = resolveEnvPrice(env, p.envKey, p.aliasKey);
      prices[p.envKey] = Boolean(configuredId);
      if (!configuredId) {
        if (plan.selfServe) issues.push(`Missing self-serve price ${p.envKey}`);
        priceValidation[p.envKey] = { configured: false };
        continue;
      }
      let remote = livePricesById.get(configuredId);
      if (!remote && !pricesFetchError) {
        remote = await stripeRequest(
          apiBase,
          secretKey,
          "GET",
          `/v1/prices/${encodeURIComponent(configuredId)}`,
        ).catch(() => null);
        if (remote?.id) livePricesById.set(remote.id, remote);
      }
      if (!remote) {
        priceValidation[p.envKey] = {
          configured: true,
          id: configuredId,
          verifiedInStripe: false,
        };
        if (!pricesFetchError) {
          issues.push(`Price ${p.envKey}=${configuredId} not found in Stripe`);
        }
      } else {
        const match =
          remote.active !== false &&
          remote.unit_amount === p.unitAmount &&
          remote.recurring?.interval === p.interval;
        priceValidation[p.envKey] = {
          configured: true,
          id: configuredId,
          verifiedInStripe: match,
          unit_amount: remote.unit_amount,
          interval: remote.recurring?.interval,
        };
        if (!match) {
          issues.push(
            `Price ${p.envKey}=${configuredId} mismatch (got ${remote.unit_amount}/${remote.recurring?.interval}, expected ${p.unitAmount}/${p.interval})`,
          );
        }
      }
    }
  }

  const webhookList = Array.isArray(webhooks.data) ? webhooks.data : [];
  const webhookSecretConfigured = Boolean(
    (env.STRIPE_WEBHOOK_SECRET || env.MEOWACC_STRIPE_WEBHOOK_SECRET || "").trim(),
  );
  if (!publishableKey) {
    issues.push("Missing STRIPE_PUBLISHABLE_KEY");
  }
  if (!webhookSecretConfigured) {
    issues.push("Missing STRIPE_WEBHOOK_SECRET");
  }
  if (webhookList.length === 0) {
    issues.push("No Stripe webhook endpoints configured (run --provision)");
  } else {
    const publicBase = (env.MEOWACC_PUBLIC_ORIGIN || env.MEOWACC_PUBLIC_URL || "")
      .trim()
      .replace(/\/+$/, "");
    if (publicBase) {
      const expectedUrl = `${publicBase}/api/billing/webhooks/stripe`;
      if (!webhookList.some((item) => item?.url === expectedUrl)) {
        issues.push(`Missing Stripe webhook endpoint for ${expectedUrl}`);
      }
    }
  }

  const portalList = Array.isArray(portalsResp.data) ? portalsResp.data : null;
  const configuredPortalId = (
    env.STRIPE_BILLING_PORTAL_CONFIG_ID ||
    env.MEOWACC_STRIPE_BILLING_PORTAL_CONFIG_ID ||
    ""
  ).trim();
  const portalCfg = portalList
    ? configuredPortalId
      ? portalList.find((c) => c.id === configuredPortalId)
      : portalList.find((c) => c?.metadata?.meowacc_managed === "true") ||
        portalList.find((c) => c.is_default)
    : null;
  const portalSubscriptionUpdateEnabled = Boolean(
    portalCfg?.features?.subscription_update?.enabled,
  );
  if (portalList && !portalSubscriptionUpdateEnabled) {
    issues.push("Billing Portal configuration lacks subscription_update enabled (run --provision)");
  }

  const summary = {
    ok: issues.length === 0,
    mode,
    account_id: account.id,
    charges_enabled: Boolean(account.charges_enabled),
    publishable_key_configured: Boolean(publishableKey),
    webhook_secret_configured: webhookSecretConfigured,
    prices,
    price_validation: priceValidation,
    billing_portal_config_id: portalCfg?.id || configuredPortalId || null,
    billing_portal_subscription_update_enabled: portalSubscriptionUpdateEnabled,
    webhook_endpoints_count: webhookList.length,
    issues,
  };

  const out = jsonMode
    ? JSON.stringify(summary, null, 2)
    : [
        `Stripe account verified: ${account.id} (mode=${mode}, charges_enabled=${summary.charges_enabled})`,
        `Publishable key configured: ${summary.publishable_key_configured}`,
        `Webhook secret configured: ${summary.webhook_secret_configured}`,
        `Billing Portal Config: ${summary.billing_portal_config_id || "none"} (subscription_update=${portalSubscriptionUpdateEnabled})`,
        `Configured Prices: ${Object.entries(prices)
          .map(([k, v]) => `${k}=${v ? "yes" : "no"}`)
          .join(", ")}`,
        `Existing Stripe webhook endpoints: ${summary.webhook_endpoints_count}`,
        ...(issues.length ? [`Issues: ${issues.join("; ")}`] : []),
      ].join("\n");
  return { exitCode: issues.length === 0 ? 0 : 1, output: out, summary };
}

async function provisionBillingPortal(apiBase, secretKey, selfServeTargets) {
  const existingPortals = await stripeRequest(
    apiBase,
    secretKey,
    "GET",
    "/v1/billing_portal/configurations?limit=20",
  ).catch((err) => {
    if (err?.status === 404) return null;
    throw err;
  });
  if (!existingPortals) return null;

  const portalList = Array.isArray(existingPortals.data) ? existingPortals.data : [];
  const managed = portalList.find((c) => c?.metadata?.meowacc_managed === "true");
  const params = [
    ["business_profile[headline]", "Manage your MEOW/ACC Workspace Subscription"],
    ["features[subscription_update][enabled]", "true"],
    ["features[subscription_update][default_allowed_updates][]", "price"],
    ["features[subscription_update][proration_behavior]", "create_prorations"],
    ["features[subscription_cancel][enabled]", "true"],
    ["features[subscription_cancel][mode]", "at_period_end"],
    ["features[payment_method_update][enabled]", "true"],
    ["features[invoice_history][enabled]", "true"],
    ["features[customer_update][enabled]", "true"],
    ["features[customer_update][allowed_updates][]", "email"],
    ["features[customer_update][allowed_updates][]", "tax_id"],
    ["metadata[meowacc_managed]", "true"],
  ];
  selfServeTargets.forEach((item, idx) => {
    params.push([`features[subscription_update][products][${idx}][product]`, item.productId]);
    for (const pid of item.priceIds) {
      params.push([`features[subscription_update][products][${idx}][prices][]`, pid]);
    }
  });

  if (managed) {
    return stripeRequest(
      apiBase,
      secretKey,
      "POST",
      `/v1/billing_portal/configurations/${managed.id}`,
      params,
    );
  }
  return stripeRequest(apiBase, secretKey, "POST", "/v1/billing_portal/configurations", params);
}

async function provisionPromoCodes(apiBase, secretKey, productIdsByPlanCode) {
  const existingPromosResp = await stripeRequest(
    apiBase,
    secretKey,
    "GET",
    "/v1/promotion_codes?limit=100",
  ).catch(() => null);
  if (!existingPromosResp) return [];
  const existingPromos = Array.isArray(existingPromosResp.data) ? existingPromosResp.data : [];
  const provisioned = [];

  for (const offer of PROMO_OFFERS) {
    const found = existingPromos.find(
      (pc) => pc?.active !== false && String(pc?.code || "").toUpperCase() === offer.code,
    );
    if (found) {
      provisioned.push({ code: offer.code, id: found.id, created: false });
      continue;
    }
    const couponParams = [
      ["id", offer.couponId],
      ["name", offer.name],
      ["percent_off", offer.percentOff],
      ["duration", offer.duration],
      ["metadata[meowacc_promo_code]", offer.code],
    ];
    if (offer.planCode && productIdsByPlanCode.has(offer.planCode)) {
      couponParams.push(["applies_to[products][]", productIdsByPlanCode.get(offer.planCode)]);
    }
    const coupon = await stripeRequest(apiBase, secretKey, "POST", "/v1/coupons", couponParams).catch(
      () => ({ id: offer.couponId }),
    );
    const created = await stripeRequest(apiBase, secretKey, "POST", "/v1/promotion_codes", [
      ["coupon", coupon.id || offer.couponId],
      ["code", offer.code],
      ["active", "true"],
      ["metadata[meowacc_promo_code]", offer.code],
    ]).catch(() => null);
    if (created?.id) {
      provisioned.push({ code: offer.code, id: created.id, created: true });
    }
  }
  return provisioned;
}

export async function runStripeSetup(argv, env = null) {
  const opts = parseArgs(argv);
  const effectiveEnv = { ...(env ?? process.env) };
  if (opts.envFile || env === null) {
    loadEnvDefaults(effectiveEnv, opts.envFile);
  }

  if (opts.tiers && !opts.verify && !opts.provision) {
    return tiersReport(effectiveEnv, opts.json);
  }

  if (opts.stripeCli || opts.listen) {
    const cli = inspectStripeCliStatus();
    const cmdStr = `stripe listen --forward-to ${opts.forwardUrl}`;
    const sk = (effectiveEnv.STRIPE_SECRET_KEY || effectiveEnv.MEOWACC_STRIPE_SECRET_KEY || "").trim();
    const lines = [
      `stripe CLI installed: ${cli.installed}${cli.version ? ` (${cli.version})` : ""}`,
      `stripe CLI account:   ${cli.accountId || "not linked"} (${cli.displayName || "n/a"})`,
      `Forward command:      ${cmdStr}`,
    ];
    if (sk.startsWith("sk_live_") && cli.accountId && opts.stripeCli) {
      lines.push(
        "Note: verify `stripe config --list` account matches your STRIPE_SECRET_KEY account before replaying live webhooks.",
      );
    }
    if (opts.listen && !opts.dryRun) {
      if (!cli.installed) throw new Error("Stripe CLI ('stripe') is not installed in PATH");
      const res = spawnSync("stripe", ["listen", "--forward-to", opts.forwardUrl], {
        stdio: "inherit",
      });
      return { exitCode: res.status ?? 0, output: "" };
    }
    return {
      exitCode: 0,
      output: opts.json ? JSON.stringify({ ...cli, command: cmdStr }, null, 2) : lines.join("\n"),
    };
  }

  if (opts.help || (!opts.verify && !opts.provision)) {
    return { exitCode: 0, output: usageText() };
  }

  const secretKey = (
    effectiveEnv.STRIPE_SECRET_KEY ||
    effectiveEnv.MEOWACC_STRIPE_SECRET_KEY ||
    ""
  ).trim();
  const publishableKey = (
    effectiveEnv.STRIPE_PUBLISHABLE_KEY ||
    effectiveEnv.MEOWACC_STRIPE_PUBLISHABLE_KEY ||
    ""
  ).trim();
  const apiBase = (
    opts.apiBase ||
    effectiveEnv.STRIPE_API_BASE ||
    effectiveEnv.MEOWACC_STRIPE_API_BASE ||
    DEFAULT_STRIPE_API_BASE
  ).trim();
  const { mode } = validateKeyParity(secretKey, publishableKey);

  if (opts.verify) {
    return runVerify(apiBase, secretKey, publishableKey, mode, effectiveEnv, opts.json);
  }

  const baseUrl = opts.baseUrl.trim().replace(/\/+$/, "");
  if (!/^https?:\/\/[^/\s]+/i.test(baseUrl)) {
    throw new Error("--base-url must be a valid http:// or https:// origin (e.g. https://meowacc.com)");
  }

  const existingProducts = await stripeRequest(apiBase, secretKey, "GET", "/v1/products?limit=100");
  const existingPrices = await stripeRequest(apiBase, secretKey, "GET", "/v1/prices?limit=100");
  const existingWebhooks = await stripeRequest(
    apiBase,
    secretKey,
    "GET",
    "/v1/webhook_endpoints?limit=100",
  );

  const productList = Array.isArray(existingProducts.data) ? existingProducts.data : [];
  const priceList = Array.isArray(existingPrices.data) ? existingPrices.data : [];
  const webhookList = Array.isArray(existingWebhooks.data) ? existingWebhooks.data : [];

  const envUpdates = {};
  const selfServeTargets = [];
  const productIdsByPlanCode = new Map();

  for (const plan of PLAN_CATALOG) {
    let product = productList.find(
      (p) => p?.active !== false && p?.metadata?.meowacc_plan_code === plan.code,
    );
    if (!product) {
      product = await stripeRequest(apiBase, secretKey, "POST", "/v1/products", [
        ["name", plan.name],
        ["description", plan.description],
        ["metadata[meowacc_plan_code]", plan.code],
      ]);
      productList.push(product);
    }
    productIdsByPlanCode.set(plan.code, product.id);

    const planPriceIds = [];
    for (const pSpec of plan.prices) {
      let price = priceList.find(
        (pr) =>
          pr?.active !== false &&
          pr?.product === product.id &&
          pr?.unit_amount === pSpec.unitAmount &&
          pr?.currency === "usd" &&
          pr?.recurring?.interval === pSpec.interval,
      );
      if (!price) {
        price = await stripeRequest(apiBase, secretKey, "POST", "/v1/prices", [
          ["product", product.id],
          ["currency", "usd"],
          ["unit_amount", pSpec.unitAmount],
          ["recurring[interval]", pSpec.interval],
          ["metadata[meowacc_plan_code]", plan.code],
          ["metadata[meowacc_interval]", pSpec.intervalTag],
        ]);
        priceList.push(price);
      }
      envUpdates[pSpec.envKey] = price.id;
      planPriceIds.push(price.id);
    }
    if (plan.selfServe) {
      selfServeTargets.push({ productId: product.id, priceIds: planPriceIds });
    }
  }

  const portal = await provisionBillingPortal(apiBase, secretKey, selfServeTargets);
  if (portal?.id) {
    envUpdates.STRIPE_BILLING_PORTAL_CONFIG_ID = portal.id;
  }

  const promos = await provisionPromoCodes(apiBase, secretKey, productIdsByPlanCode);

  const webhookUrl = `${baseUrl}/api/billing/webhooks/stripe`;
  const existingWh = webhookList.find((item) => item?.url === webhookUrl);
  const whParams = [
    ["url", webhookUrl],
    ["description", "MEOW/ACC Workspace Subscriptions & HEAV3NS-CODE Entitlements"],
    ...PLATFORM_WEBHOOK_EVENTS.map((ev) => ["enabled_events[]", ev]),
  ];
  if (existingWh) {
    await stripeRequest(apiBase, secretKey, "POST", `/v1/webhook_endpoints/${existingWh.id}`, whParams);
    if (existingWh.secret) {
      envUpdates.STRIPE_WEBHOOK_SECRET = existingWh.secret;
    } else if (!(effectiveEnv.STRIPE_WEBHOOK_SECRET || effectiveEnv.MEOWACC_STRIPE_WEBHOOK_SECRET || "").trim()) {
      envUpdates.STRIPE_WEBHOOK_SECRET_WARNING = `Existing Stripe webhook ${existingWh.id} does not expose secret via API; retain or rotate STRIPE_WEBHOOK_SECRET manually`;
    }
  } else {
    const created = await stripeRequest(apiBase, secretKey, "POST", "/v1/webhook_endpoints", whParams);
    if (created.secret) envUpdates.STRIPE_WEBHOOK_SECRET = created.secret;
  }

  envUpdates.MEOWACC_REQUIRE_STRIPE_BILLING = "1";

  if (opts.writeEnv) {
    upsertEnvFile(opts.writeEnv, envUpdates);
  }

  const sanitizedUpdates = Object.fromEntries(
    Object.entries(envUpdates).map(([k, v]) => [
      k,
      String(v).startsWith("whsec_") ? redactSecret(v) : v,
    ]),
  );

  const lines = [
    `Provisioned MEOW/ACC Stripe products, prices, promo codes (${promos.length}), portal config, and webhook (mode=${mode}, base=${baseUrl}):`,
    ...Object.entries(sanitizedUpdates).map(([k, v]) => `${k}=${v}`),
  ];
  if (opts.wranglerCommands) {
    lines.push("", "# Cloudflare Worker secrets (cd cloudflare):");
    for (const k of [
      "STRIPE_SECRET_KEY",
      "STRIPE_PUBLISHABLE_KEY",
      "STRIPE_WEBHOOK_SECRET",
      "STRIPE_PRICE_STUDIO_MONTHLY",
      "STRIPE_PRICE_STUDIO_ANNUAL",
      "STRIPE_PRICE_ENTERPRISE_MONTHLY",
      "STRIPE_PRICE_ENTERPRISE_ANNUAL",
      "STRIPE_BILLING_PORTAL_CONFIG_ID",
      "MEOWACC_REQUIRE_STRIPE_BILLING",
      "MEOWACC_INTERNAL_SECRET",
    ]) {
      lines.push(`npx wrangler secret put ${k}`);
    }
  }

  const output = opts.json
    ? JSON.stringify({ ok: true, mode, promoCodes: promos, envUpdates: sanitizedUpdates }, null, 2)
    : lines.join("\n");
  return { exitCode: 0, output, envUpdates, mode, promoCodes: promos };
}

const isMain =
  process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === import.meta.url;

if (isMain) {
  runStripeSetup(process.argv.slice(2))
    .then((res) => {
      if (res.output) console.log(res.output);
      process.exit(res.exitCode);
    })
    .catch((err) => {
      console.error(err instanceof Error ? err.message : String(err));
      process.exit(1);
    });
}
