// [LAYER: UI]
import test from "node:test";
import assert from "node:assert/strict";
import http from "node:http";
import { runStripeSetup } from "../../bin/stripe-setup.mjs";

function createMockStripeServer() {
  const products = [];
  const prices = [];
  const portals = [];
  const webhooks = [];
  const coupons = [];
  const promoCodes = [];

  const server = http.createServer(async (req, res) => {
    const chunks = [];
    for await (const c of req) chunks.push(c);
    const bodyText = Buffer.concat(chunks).toString("utf8");
    const params = new URLSearchParams(bodyText);
    const url = new URL(req.url, "http://127.0.0.1");

    const send = (status, data) => {
      res.writeHead(status, { "content-type": "application/json" });
      res.end(JSON.stringify(data));
    };

    if (req.method === "GET" && url.pathname === "/v1/account") {
      return send(200, { id: "acct_meowacc_test", charges_enabled: true });
    }
    if (req.method === "GET" && url.pathname === "/v1/products") {
      return send(200, { data: products });
    }
    if (req.method === "POST" && url.pathname === "/v1/products") {
      const prod = {
        id: `prod_test_${products.length + 1}`,
        active: true,
        name: params.get("name"),
        description: params.get("description"),
        metadata: { meowacc_plan_code: params.get("metadata[meowacc_plan_code]") },
      };
      products.push(prod);
      return send(200, prod);
    }
    if (req.method === "GET" && url.pathname === "/v1/prices") {
      return send(200, { data: prices });
    }
    if (req.method === "POST" && url.pathname === "/v1/prices") {
      const price = {
        id: `price_test_${prices.length + 1}`,
        active: true,
        product: params.get("product"),
        currency: params.get("currency"),
        unit_amount: Number(params.get("unit_amount")),
        recurring: { interval: params.get("recurring[interval]") },
        metadata: {
          meowacc_plan_code: params.get("metadata[meowacc_plan_code]"),
          meowacc_interval: params.get("metadata[meowacc_interval]"),
        },
      };
      prices.push(price);
      return send(200, price);
    }
    if (req.method === "GET" && url.pathname === "/v1/billing_portal/configurations") {
      return send(200, { data: portals });
    }
    if (req.method === "POST" && url.pathname.startsWith("/v1/billing_portal/configurations")) {
      const existingId = url.pathname.split("/")[4];
      const cfg = {
        id: existingId || `bpc_test_${portals.length + 1}`,
        is_default: true,
        features: { subscription_update: { enabled: true } },
        metadata: { meowacc_managed: "true" },
      };
      const idx = portals.findIndex((p) => p.id === cfg.id);
      if (idx >= 0) portals[idx] = cfg;
      else portals.push(cfg);
      return send(200, cfg);
    }
    if (req.method === "GET" && url.pathname === "/v1/promotion_codes") {
      return send(200, { data: promoCodes });
    }
    if (req.method === "POST" && url.pathname === "/v1/coupons") {
      const c = { id: params.get("id") || `cpn_${coupons.length + 1}` };
      coupons.push(c);
      return send(200, c);
    }
    if (req.method === "POST" && url.pathname === "/v1/promotion_codes") {
      const pc = {
        id: `promo_${promoCodes.length + 1}`,
        active: true,
        code: params.get("code"),
        coupon: params.get("coupon"),
      };
      promoCodes.push(pc);
      return send(200, pc);
    }
    if (req.method === "GET" && url.pathname === "/v1/webhook_endpoints") {
      return send(200, { data: webhooks });
    }
    if (req.method === "POST" && url.pathname.startsWith("/v1/webhook_endpoints")) {
      const existingId = url.pathname.split("/")[3];
      if (existingId) {
        const found = webhooks.find((w) => w.id === existingId);
        return send(200, { ...found, url: params.get("url") });
      }
      const wh = {
        id: `we_test_${webhooks.length + 1}`,
        url: params.get("url"),
        secret: `whsec_test_${webhooks.length + 1}`,
        enabled_events: params.getAll("enabled_events[]"),
      };
      webhooks.push(wh);
      return send(200, wh);
    }
    return send(404, { error: { message: `Not found: ${req.method} ${url.pathname}` } });
  });

  return { server, products, prices, portals, webhooks, promoCodes };
}

test("stripe-setup --tiers reports canonical Classic/Native/Studio/Enterprise matrix", async () => {
  const res = await runStripeSetup(["--tiers", "--json"], {});
  assert.equal(res.exitCode, 0);
  const parsed = JSON.parse(res.output);
  assert.equal(parsed.ok, true);
  assert.equal(parsed.tiers.length, 4);
  assert.equal(parsed.tiers[0].tier, "solo");
  assert.equal(parsed.tiers[1].tier, "native");
  assert.equal(parsed.tiers[1].monthlyPriceCents, 1000);
  assert.equal(parsed.tiers[1].annualTotalCents, 9600);
  assert.equal(parsed.tiers[2].monthlyPriceCents, 4900);
  assert.equal(parsed.tiers[2].annualTotalCents, 46800);
  assert.equal(parsed.tiers[3].monthlyPriceCents, 29900);
  assert.equal(parsed.tiers[3].annualTotalCents, 298800);
});

test("stripe-setup rejects live/test key parity mismatch", async () => {
  await assert.rejects(
    () =>
      runStripeSetup(["--verify"], {
        STRIPE_SECRET_KEY: "sk_live_dummy_secret",
        STRIPE_PUBLISHABLE_KEY: "pk_test_mismatched_key",
      }),
    /mode mismatch/i,
  );
});

test("stripe-setup --provision is idempotent and --verify validates provisioned state", async () => {
  const mock = createMockStripeServer();
  await new Promise((resolve) => mock.server.listen(0, "127.0.0.1", resolve));
  const { port } = mock.server.address();
  const apiBase = `http://127.0.0.1:${port}`;

  try {
    const baseEnv = {
      STRIPE_SECRET_KEY: "sk_test_meowacc_123",
      STRIPE_PUBLISHABLE_KEY: "pk_test_meowacc_123",
      MEOWACC_PUBLIC_ORIGIN: "https://meowacc.com",
    };

    // Run 1: Provision 3 paid products (Native, Studio, Enterprise), 6 prices, 4 promos, portal config, and webhook
    const prov1 = await runStripeSetup(
      ["--provision", "--base-url", "https://meowacc.com", "--api-base", apiBase, "--wrangler-commands"],
      baseEnv,
    );
    assert.equal(prov1.exitCode, 0);
    assert.equal(mock.products.length, 3);
    assert.equal(mock.prices.length, 6);
    assert.equal(mock.portals.length, 1);
    assert.equal(mock.webhooks.length, 1);
    assert.equal(mock.promoCodes.length, 4);
    assert.equal(mock.webhooks[0].url, "https://meowacc.com/api/billing/webhooks/stripe");
    assert.match(prov1.output, /npx wrangler secret put STRIPE_BILLING_PORTAL_CONFIG_ID/);
    assert.match(prov1.output, /whsec_test_\*\*\*REDACTED\*\*\*/);

    // Run 2: Re-running provision must be idempotent (no duplicate products/prices/webhooks/promos)
    const prov2 = await runStripeSetup(
      ["--provision", "--base-url", "https://meowacc.com", "--api-base", apiBase],
      { ...baseEnv, ...prov1.envUpdates },
    );
    assert.equal(prov2.exitCode, 0);
    assert.equal(mock.products.length, 3);
    assert.equal(mock.prices.length, 6);
    assert.equal(mock.portals.length, 1);
    assert.equal(mock.webhooks.length, 1);
    assert.equal(mock.promoCodes.length, 4);

    // Verify succeeds with zero issues
    const ver = await runStripeSetup(["--verify", "--api-base", apiBase, "--json"], {
      ...baseEnv,
      ...prov1.envUpdates,
    });
    assert.equal(ver.exitCode, 0);
    const summary = JSON.parse(ver.output);
    assert.equal(summary.ok, true);
    assert.equal(summary.issues.length, 0);
    assert.equal(summary.billing_portal_subscription_update_enabled, true);
  } finally {
    mock.server.close();
  }
});
