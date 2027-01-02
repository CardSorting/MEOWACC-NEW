// [LAYER: UI]
// Exhaustive SQLite-backed end-to-end verification of MA-003 AGENT ARENA + MEOW96 Project Breakwater:
//   - Real `0014_agent_arena_shuttles.sql` + `0015_arena_stripe_breakwater.sql` execution
//   - Atomic D1 capacity guard + Idempotency-Key double-click deduplication
//   - Persist-raw-before-process Stripe webhook deduplication + amount/currency parity guard
//   - Zero-overdraft payout.paid settlement + auto-rollover of unsettled tickets
//   - Unmatched external payment & late-settlement-after-stop escalation
//   - 1-strike chargeback dispute freeze + public rank revocation + email quarantine
//   - Tamper-evident SHA-256 hash-chained settlement ledger verification
//   - Trusted Stripe URL & transport guard + self-serve CLI preflight receipt

import test from "node:test";
import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { DatabaseSync } from "node:sqlite";

import worker from "../src/worker.ts";
import { sweepArenaShuttlesOnCron, verifyStripeWebhookSignature } from "../src/worker_arena.ts";
import { assertSafeStripeBaseUrl, isTrustedStripeCheckoutUrl } from "../src/worker_arena_catalog.ts";

const WEBHOOK_SECRET = "whsec_test_arena_shuttle_secret_9876543210";
const INTERNAL_SECRET = "meowacc-arena-internal-secret-9876543210";
const VALID_PREFLIGHT = "a".repeat(64);
const VALID_IMAGE = "ghcr.io/acme/coder@sha256:" + "b".repeat(64);

function createSqliteD1() {
  const sqlite = new DatabaseSync(":memory:");
  for (const mig of ["0014_agent_arena_shuttles.sql", "0015_arena_stripe_breakwater.sql"]) {
    sqlite.exec(fs.readFileSync(path.resolve("cloudflare/migrations", mig), "utf8"));
  }
  const normalize = (query) => query.replace(/\?(\d+)/g, "?$1");
  return {
    raw: sqlite,
    prepare(query) {
      const prepared = sqlite.prepare(normalize(query));
      let bound = [];
      const stmt = {
        bind(...values) {
          bound = values.map((v) => (v === undefined ? null : v));
          return stmt;
        },
        async first() {
          return prepared.get(...bound) ?? null;
        },
        async all() {
          return { results: prepared.all(...bound) };
        },
        async run() {
          const res = prepared.run(...bound);
          return { success: true, meta: { changes: Number(res.changes ?? 0) } };
        },
      };
      return stmt;
    },
  };
}

function createMockR2() {
  const store = new Map();
  return {
    async head(key) {
      const bytes = store.get(key);
      if (!bytes) return null;
      return { key, size: bytes.byteLength, httpEtag: `"mock-${bytes.byteLength}"` };
    },
    async get(key, opts) {
      const bytes = store.get(key);
      if (!bytes) return null;
      const start = opts?.range?.offset ?? 0;
      const end = opts?.range?.length ? Math.min(bytes.byteLength, start + opts.range.length) : bytes.byteLength;
      const slice = bytes.subarray(start, end);
      return {
        key,
        size: bytes.byteLength,
        httpEtag: `"mock-${bytes.byteLength}"`,
        async arrayBuffer() {
          return slice.buffer.slice(slice.byteOffset, slice.byteOffset + slice.byteLength);
        },
      };
    },
    async put(key, value) {
      const bytes =
        value instanceof Uint8Array ? new Uint8Array(value) : new Uint8Array(Buffer.from(String(value), "utf8"));
      store.set(key, bytes);
    },
    async delete(key) {
      store.delete(key);
    },
    async list() {
      return { objects: [] };
    },
  };
}

function signStripePayload(rawBody, secret = WEBHOOK_SECRET, tsSecs = Math.floor(Date.now() / 1000)) {
  const mac = crypto.createHmac("sha256", secret).update(`${tsSecs}.${rawBody}`).digest("hex");
  return `t=${tsSecs},v1=${mac}`;
}

function makeEnv(db, artifacts = createMockR2()) {
  return {
    DB: db,
    ARTIFACTS: artifacts,
    MEOWACC_PUBLIC_ORIGIN: "https://meowacc.com",
    MEOWACC_INTERNAL_SECRET: INTERNAL_SECRET,
    STRIPE_WEBHOOK_SECRET: WEBHOOK_SECRET,
    ASSETS: { fetch: async () => new Response("asset", { status: 200 }) },
  };
}

async function postWebhook(env, eventObj) {
  const raw = JSON.stringify(eventObj);
  return worker.fetch(
    new Request("https://meowacc.com/api/arena/v1/webhooks/stripe", {
      method: "POST",
      headers: { "content-type": "application/json", "stripe-signature": signStripePayload(raw) },
      body: raw,
    }),
    env
  );
}

test("0014+0015 migrations seed 3 open 12-slot Calendar Shuttles and enforce safe Stripe URLs", async () => {
  const db = createSqliteD1();
  const env = makeEnv(db);

  const slotsJson = await (await worker.fetch(new Request("https://meowacc.com/api/arena/v1/slots"), env)).json();
  assert.equal(slotsJson.shuttles.length, 3);
  assert.equal(slotsJson.shuttles[0].remaining_slots, 12);

  assert.equal(assertSafeStripeBaseUrl("https://api.stripe.com/"), "https://api.stripe.com");
  assert.equal(assertSafeStripeBaseUrl("http://127.0.0.1:4242"), "http://127.0.0.1:4242");
  assert.equal(assertSafeStripeBaseUrl("http://api.stripe.com"), null);
  assert.equal(isTrustedStripeCheckoutUrl("https://checkout.stripe.com/c/pay/cs_live_123"), true);
  assert.equal(isTrustedStripeCheckoutUrl("https://evil-checkout.stripe.com.attacker.io/pay"), false);
  assert.equal(isTrustedStripeCheckoutUrl("http://checkout.stripe.com/c/pay/cs_live_123"), false);
});

test("Idempotency-Key deduplication prevents double-click slot burn AND atomic cap blocks 13th booking", async () => {
  const db = createSqliteD1();
  const env = makeEnv(db);

  // Double-submit with identical Idempotency-Key MUST consume only 1 slot
  const makeReq = (i, idem) =>
    new Request("https://meowacc.com/api/arena/v1/reserve", {
      method: "POST",
      headers: { "content-type": "application/json", ...(idem ? { "idempotency-key": idem } : {}) },
      body: JSON.stringify({
        shuttle_id: "SHUTTLE-01",
        tier: i % 2 === 0 ? "arena" : "xray",
        agent_name: `Challenger-${i}`,
        agent_version: "1.0.0",
        image_ref: VALID_IMAGE,
        preflight_digest: VALID_PREFLIGHT,
        contact_email: `dev${i}@example.com`,
      }),
    });

  const first = await worker.fetch(makeReq(1, "idem-key-unique-0001"), env);
  assert.equal(first.status, 201);
  const firstBody = await first.json();

  const dup = await worker.fetch(makeReq(1, "idem-key-unique-0001"), env);
  assert.equal(dup.status, 200);
  const dupBody = await dup.json();
  assert.equal(dupBody.idempotent, true);
  assert.equal(dupBody.reservation_id, firstBody.reservation_id);

  // Fill remaining 11 slots
  for (let i = 2; i <= 12; i += 1) {
    const resp = await worker.fetch(makeReq(i, `idem-key-unique-${String(i).padStart(4, "0")}`), env);
    assert.equal(resp.status, 201);
  }

  // 13th booking MUST fail with 409 pointing to SHUTTLE-02
  const overflow = await worker.fetch(makeReq(13, "idem-key-unique-0013"), env);
  assert.equal(overflow.status, 409);
  const ovBody = await overflow.json();
  assert.equal(ovBody.error, "shuttle_full_or_closed");
  assert.equal(ovBody.next_open_shuttle.shuttle_id, "SHUTTLE-02");
});

test("MEOW96 Breakwater Stripe lifecycle: webhook dedup, amount parity, payout settlement, auto-rollover, 1-strike dispute freeze & hash-chained ledger verify", async () => {
  const db = createSqliteD1();
  const r2 = createMockR2();
  const env = makeEnv(db, r2);

  const reserveOne = async (name, email, idem, shuttleId = "SHUTTLE-01") => {
    const resp = await worker.fetch(
      new Request("https://meowacc.com/api/arena/v1/reserve", {
        method: "POST",
        headers: { "content-type": "application/json", "idempotency-key": idem },
        body: JSON.stringify({
          shuttle_id: shuttleId,
          tier: "xray",
          agent_name: name,
          agent_version: "2.0.0",
          image_ref: VALID_IMAGE,
          preflight_digest: VALID_PREFLIGHT,
          contact_email: email,
        }),
      }),
      env
    );
    assert.equal(resp.status, 201);
    return resp.json();
  };

  const t1 = await reserveOne("SettledAgent", "settled@example.com", "idem_settled_1");
  const t2 = await reserveOne("DelayedBankAgent", "delayed@example.com", "idem_delayed_2");

  // 1. Forged signature & stale timestamp rejected fail-closed
  const badSig = await worker.fetch(
    new Request("https://meowacc.com/api/arena/v1/webhooks/stripe", {
      method: "POST",
      headers: { "content-type": "application/json", "stripe-signature": "t=123,v1=deadbeef" },
      body: JSON.stringify({ id: "evt_bad", type: "checkout.session.completed", data: { object: {} } }),
    }),
    env
  );
  assert.equal(badSig.status, 401);
  assert.equal(
    await verifyStripeWebhookSignature("{}", signStripePayload("{}", WEBHOOK_SECRET, Math.floor(Date.now() / 1000) - 600), WEBHOOK_SECRET),
    false
  );

  // 2. Spoofed amount mismatch ($1.00 instead of $99.00) MUST halt capture & record critical incident
  const mismatchResp = await postWebhook(env, {
    id: "evt_mismatch_1",
    type: "checkout.session.completed",
    data: {
      object: {
        id: "cs_bad_amt",
        payment_intent: "pi_bad_amt",
        amount_total: 100,
        currency: "usd",
        payment_status: "paid",
        metadata: { reservation_id: t1.reservation_id },
      },
    },
  });
  assert.equal(mismatchResp.status, 200);
  assert.equal((await mismatchResp.json()).halted, true);

  // 3. Unmatched external payment recorded (never silently lost)
  const unmResp = await postWebhook(env, {
    id: "evt_unmatched_1",
    type: "checkout.session.completed",
    data: {
      object: {
        id: "cs_orphan",
        payment_intent: "pi_orphan",
        amount_total: 9900,
        currency: "usd",
        payment_status: "paid",
        metadata: { reservation_id: "res_doesnotexist999" },
      },
    },
  });
  assert.equal((await unmResp.json()).unmatched, true);

  // 4. Valid checkout.session.completed for t1 & t2 + replay dedup check
  for (const [idx, ticket] of [t1, t2].entries()) {
    const evt = {
      id: `evt_chk_${idx}`,
      type: "checkout.session.completed",
      data: {
        object: {
          id: `cs_live_${idx}`,
          payment_intent: `pi_live_${idx}`,
          amount_total: 9900,
          currency: "usd",
          payment_status: "paid",
          metadata: { reservation_id: ticket.reservation_id, shuttle_id: "SHUTTLE-01" },
        },
      },
    };
    const r = await postWebhook(env, evt);
    assert.equal((await r.json()).state, "BOOKED_PENDING_SETTLEMENT");

    // Exact event replay MUST be ignored idempotently via persist-before-process PK dedup!
    const replay = await postWebhook(env, evt);
    assert.equal((await replay.json()).duplicate, true);
  }

  // 5. Stripe payout.paid clears ONLY t1 -> cron launches SHUTTLE-01 & auto-rolls unsettled t2 -> SHUTTLE-02
  const po = await postWebhook(env, {
    id: "evt_payout_1",
    type: "payout.paid",
    data: {
      object: {
        id: "po_live_001",
        amount: 9583,
        currency: "usd",
        arrival_date: Math.floor(Date.now() / 1000),
        metadata: { reservation_ids: t1.reservation_id },
      },
    },
  });
  assert.equal((await po.json()).cleared_reservations, 1);

  const shuttleRow = db.raw.prepare("SELECT launch_at_ms FROM arena_shuttles WHERE shuttle_id = 'SHUTTLE-01'").get();
  const sweep = await sweepArenaShuttlesOnCron(env, Number(shuttleRow.launch_at_ms) + 1000);
  assert.equal(sweep.ticketsRolled, 1);
  assert.equal(sweep.shuttlesCleared, 1);

  // 6. Complete t1 & publish publicly, then fire charge.dispute.created -> 1-strike freeze + public rank revocation + quarantine!
  await worker.fetch(
    new Request("https://meowacc.com/api/arena/v1/admin/complete", {
      method: "POST",
      headers: { "content-type": "application/json", "x-meowacc-internal-secret": INTERNAL_SECRET },
      body: JSON.stringify({
        reservation_id: t1.reservation_id,
        summary: { macro_accuracy_pct: 95.0 },
        report: { passed: 57, trials: 60 },
      }),
    }),
    env
  );
  await worker.fetch(
    new Request(`https://meowacc.com/api/arena/v1/reservations/${t1.reservation_id}/publish`, {
      method: "POST",
      headers: { authorization: `Bearer ${t1.status_token}` },
    }),
    env
  );
  const ovPub = await (await worker.fetch(new Request("https://meowacc.com/api/arena/v1/overview"), env)).json();
  assert.equal(ovPub.public_challengers.length, 1);

  // Fire charge.dispute.created against t1's payment_intent
  const dispResp = await postWebhook(env, {
    id: "evt_dispute_1",
    type: "charge.dispute.created",
    data: {
      object: {
        id: "dp_fraud_001",
        payment_intent: "pi_live_0",
        charge: "ch_live_0",
        amount: 9900,
        reason: "fraudulent",
        status: "needs_response",
        evidence_details: { due_by: Math.floor(Date.now() / 1000) + 7 * 86400 },
      },
    },
  });
  assert.equal((await dispResp.json()).frozen, true);

  // Public leaderboard rank MUST be revoked immediately!
  const ovRevoked = await (await worker.fetch(new Request("https://meowacc.com/api/arena/v1/overview"), env)).json();
  assert.equal(ovRevoked.public_challengers.length, 0);

  // 1-Strike Quarantine MUST block future bookings from settled@example.com with 403!
  const blockedRetry = await worker.fetch(
    new Request("https://meowacc.com/api/arena/v1/reserve", {
      method: "POST",
      headers: { "content-type": "application/json", "idempotency-key": "idem_after_dispute" },
      body: JSON.stringify({
        shuttle_id: "SHUTTLE-02",
        tier: "xray",
        agent_name: "FraudRetry",
        agent_version: "1.0.0",
        image_ref: VALID_IMAGE,
        preflight_digest: VALID_PREFLIGHT,
        contact_email: "settled@example.com",
      }),
    }),
    env
  );
  assert.equal(blockedRetry.status, 403);
  assert.equal((await blockedRetry.json()).error, "account_quarantined");

  // 7. Emergency Global Stop blocks new bookings (503) while webhooks STILL escalate late settlements!
  const t3 = await reserveOne("LateAgent", "late@example.com", "idem_late_3", "SHUTTLE-02");
  await worker.fetch(
    new Request("https://meowacc.com/api/arena/v1/admin/policy", {
      method: "POST",
      headers: { "content-type": "application/json", "x-meowacc-internal-secret": INTERNAL_SECRET },
      body: JSON.stringify({ live_checkout_enabled: false, global_suspended: true, pause_reason: "incident_drill" }),
    }),
    env
  );
  const pausedAttempt = await worker.fetch(
    new Request("https://meowacc.com/api/arena/v1/reserve", {
      method: "POST",
      headers: { "content-type": "application/json", "idempotency-key": "idem_paused_4" },
      body: JSON.stringify({
        shuttle_id: "SHUTTLE-02",
        tier: "arena",
        agent_name: "BlockedDuringPause",
        agent_version: "1.0.0",
        image_ref: VALID_IMAGE,
        preflight_digest: VALID_PREFLIGHT,
        contact_email: "clean@example.com",
      }),
    }),
    env
  );
  assert.equal(pausedAttempt.status, 503);

  const lateWh = await postWebhook(env, {
    id: "evt_late_stop",
    type: "checkout.session.completed",
    data: {
      object: {
        id: "cs_late",
        payment_intent: "pi_late",
        amount_total: 9900,
        currency: "usd",
        payment_status: "paid",
        metadata: { reservation_id: t3.reservation_id },
      },
    },
  });
  assert.equal((await lateWh.json()).state, "LATE_SETTLEMENT_HOLD");

  // 8. Cryptographic hash-chained ledger verifies cleanly & catches tampering!
  const verifyOk = await (
    await worker.fetch(
      new Request("https://meowacc.com/api/arena/v1/admin/ledger/verify", {
        headers: { "x-meowacc-internal-secret": INTERNAL_SECRET },
      }),
      env
    )
  ).json();
  assert.equal(verifyOk.valid, true);
  assert.ok(verifyOk.entries >= 5, `expected >= 5 journal entries, got ${verifyOk.entries}`);

  // Tamper with row #1 -> cryptographic chain MUST detect tampering!
  db.raw.prepare("UPDATE arena_journal_entries SET amount_cents = 1 WHERE seq = 1").run();
  const verifyTampered = await (
    await worker.fetch(
      new Request("https://meowacc.com/api/arena/v1/admin/ledger/verify", {
        headers: { "x-meowacc-internal-secret": INTERNAL_SECRET },
      }),
      env
    )
  ).json();
  assert.equal(verifyTampered.valid, false);
  assert.equal(verifyTampered.broken_at_seq, 1);
});

test("Dedicated ARENA_STRIPE_WEBHOOK_SECRET isolates Arena webhooks from billing STRIPE_WEBHOOK_SECRET and handles radar.early_fraud_warning.created", async () => {
  const db = createSqliteD1();
  const arenaOnlySecret = "whsec_arena_dedicated_isolated_secret_1234567890";
  const env = { ...makeEnv(db), ARENA_STRIPE_WEBHOOK_SECRET: arenaOnlySecret };

  // Reserve & capture 1 ticket
  const res = await (
    await worker.fetch(
      new Request("https://meowacc.com/api/arena/v1/reserve", {
        method: "POST",
        headers: { "content-type": "application/json", "idempotency-key": "idem_radar_1" },
        body: JSON.stringify({
          shuttle_id: "SHUTTLE-01",
          tier: "xray",
          agent_name: "RadarTest",
          agent_version: "1.0.0",
          image_ref: VALID_IMAGE,
          preflight_digest: VALID_PREFLIGHT,
          contact_email: "radar@example.com",
        }),
      }),
      env
    )
  ).json();

  // Signed with OLD billing secret MUST fail closed (401) when ARENA_STRIPE_WEBHOOK_SECRET is configured!
  const badBody = JSON.stringify({ id: "evt_cross_secret", type: "checkout.session.completed", data: { object: {} } });
  const crossResp = await worker.fetch(
    new Request("https://meowacc.com/api/arena/v1/webhooks/stripe", {
      method: "POST",
      headers: { "content-type": "application/json", "stripe-signature": signStripePayload(badBody, WEBHOOK_SECRET) },
      body: badBody,
    }),
    env
  );
  assert.equal(crossResp.status, 401);

  // Capture with dedicated ARENA_STRIPE_WEBHOOK_SECRET succeeds
  const capBody = JSON.stringify({
    id: "evt_radar_cap",
    type: "checkout.session.completed",
    data: {
      object: {
        id: "cs_rad_1",
        payment_intent: "pi_rad_1",
        amount_total: 9900,
        currency: "usd",
        payment_status: "paid",
        metadata: { reservation_id: res.reservation_id },
      },
    },
  });
  const capResp = await worker.fetch(
    new Request("https://meowacc.com/api/arena/v1/webhooks/stripe", {
      method: "POST",
      headers: { "content-type": "application/json", "stripe-signature": signStripePayload(capBody, arenaOnlySecret) },
      body: capBody,
    }),
    env
  );
  assert.equal((await capResp.json()).state, "BOOKED_PENDING_SETTLEMENT");

  // Stripe Radar early fraud warning freezes ticket + quarantines email BEFORE formal dispute!
  const efwBody = JSON.stringify({
    id: "evt_efw_1",
    type: "radar.early_fraud_warning.created",
    data: { object: { id: "issfr_001", payment_intent: "pi_rad_1", charge: "ch_rad_1", fraud_type: "made_with_stolen_card" } },
  });
  const efwResp = await worker.fetch(
    new Request("https://meowacc.com/api/arena/v1/webhooks/stripe", {
      method: "POST",
      headers: { "content-type": "application/json", "stripe-signature": signStripePayload(efwBody, arenaOnlySecret) },
      body: efwBody,
    }),
    env
  );
  assert.equal((await efwResp.json()).frozen, true);
  const st = await (
    await worker.fetch(
      new Request(`https://meowacc.com/api/arena/v1/reservations/${res.reservation_id}`, {
        headers: { authorization: `Bearer ${res.status_token}` },
      }),
      env
    )
  ).json();
  assert.equal(st.state, "DISPUTED_FROZEN");
});

test("Self-serve CLI bin/meow-arena.mjs check generates deterministic 64-hex preflight_digest", () => {
  const res = spawnSync(
    process.execPath,
    [path.resolve("bin/meow-arena.mjs"), "check", "--image", VALID_IMAGE, "--no-write"],
    { encoding: "utf8" }
  );
  assert.equal(res.status, 0, res.stderr);
  assert.match(res.stdout, /Local calibration PASSED/);
  assert.match(res.stdout, /preflight_digest:\s+[a-f0-9]{64}/);
});

test("R2 demo video endpoint supports HEAD, 206 Partial Content byte ranges, and 416 rejection", async () => {
  const db = createSqliteD1();
  const r2 = createMockR2();
  const sampleBytes = new Uint8Array(Array.from({ length: 64 }, (_, i) => i));
  await r2.put("arena/demos/MEOWACC_HyperFlare_Capability_Launch_v1.0.0.mp4", sampleBytes);
  const env = makeEnv(db, r2);

  const headResp = await worker.fetch(
    new Request("https://meowacc.com/api/arena/v1/media/launch-demo.mp4", { method: "HEAD" }),
    env
  );
  assert.equal(headResp.status, 200);
  assert.equal(headResp.headers.get("content-type"), "video/mp4");
  assert.equal(headResp.headers.get("accept-ranges"), "bytes");
  assert.equal(headResp.headers.get("content-length"), "64");

  const rangeResp = await worker.fetch(
    new Request("https://meowacc.com/api/arena/v1/media/launch-demo.mp4", {
      headers: { range: "bytes=0-15" },
    }),
    env
  );
  assert.equal(rangeResp.status, 206);
  assert.equal(rangeResp.headers.get("content-range"), "bytes 0-15/64");
  assert.equal((await rangeResp.arrayBuffer()).byteLength, 16);

  const badRange = await worker.fetch(
    new Request("https://meowacc.com/api/arena/v1/media/launch-demo.mp4", {
      headers: { range: "bytes=999-1024" },
    }),
    env
  );
  assert.equal(badRange.status, 416);
  assert.equal(badRange.headers.get("content-range"), "bytes */64");
});
