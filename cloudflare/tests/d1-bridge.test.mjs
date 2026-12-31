// [LAYER: UI]
import test from "node:test";
import assert from "node:assert/strict";

import worker, { MeowaccContainer } from "../src/worker.ts";

const INTERNAL_SECRET = "meowacc-d1-bridge-test-secret-9876543210";
const ACCOUNT_ID = "33f8b2564698c222880cbad3e42decad";
const DATABASE_ID = "054af059-05e3-465d-bd66-c98344e1eae9";
const BRIDGE_URL = `https://meowacc.com/api/_internal/d1/accounts/${ACCOUNT_ID}/d1/database/${DATABASE_ID}/query`;

function createMockDb(onQuery) {
  return {
    prepare(sql) {
      let bound = [];
      const stmt = {
        bind(...values) {
          bound = values;
          return stmt;
        },
        async first() {
          const out = await onQuery(sql, bound);
          return out[0] ?? null;
        },
        async all() {
          const results = await onQuery(sql, bound);
          return { results };
        },
        async run() {
          await onQuery(sql, bound);
          return { success: true, meta: { changes: 1 } };
        },
      };
      return stmt;
    },
  };
}

function createMockArtifactsBucket() {
  const store = new Map();
  return {
    async get(key) {
      const bytes = store.get(key);
      if (!bytes) return null;
      return {
        key,
        size: bytes.byteLength,
        async arrayBuffer() {
          return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
        },
      };
    },
    async put(key, value) {
      const bytes =
        value instanceof Uint8Array
          ? new Uint8Array(value)
          : new Uint8Array(value instanceof ArrayBuffer ? value : Buffer.from(String(value)));
      store.set(key, bytes);
    },
    async delete(key) {
      store.delete(key);
    },
    async list(options = {}) {
      const prefix = options.prefix ?? "";
      const limit = options.limit ?? 1000;
      const objects = [];
      for (const [key, bytes] of store.entries()) {
        if (key.startsWith(prefix)) {
          objects.push({ key, size: bytes.byteLength });
        }
      }
      return { objects: objects.slice(0, limit) };
    },
  };
}

function makeEnv(overrides = {}) {
  return {
    ASSETS: {
      async fetch() {
        return new Response("not found", { status: 404 });
      },
    },
    DB: createMockDb(async () => []),
    ARTIFACTS: createMockArtifactsBucket(),
    CLOUDFLARE_ACCOUNT_ID: ACCOUNT_ID,
    CLOUDFLARE_D1_DATABASE_ID: DATABASE_ID,
    MEOWACC_INTERNAL_SECRET: INTERNAL_SECRET,
    MEOWACC_PUBLIC_URL: "https://meowacc.com",
    ...overrides,
  };
}

test("internal D1 bridge rejects browser Origin headers and unauthorized callers", async () => {
  const env = makeEnv();

  const originResp = await worker.fetch(
    new Request(BRIDGE_URL, {
      method: "POST",
      headers: {
        origin: "https://meowacc.com",
        authorization: `Bearer ${INTERNAL_SECRET}`,
        "content-type": "application/json",
      },
      body: JSON.stringify({ sql: "SELECT 1", params: [] }),
    }),
    env
  );
  assert.equal(originResp.status, 403);
  assert.equal(originResp.headers.get("access-control-allow-origin"), null);

  const unauthResp = await worker.fetch(
    new Request(BRIDGE_URL, {
      method: "POST",
      headers: {
        authorization: "Bearer wrong-secret-token-value",
        "content-type": "application/json",
      },
      body: JSON.stringify({ sql: "SELECT 1", params: [] }),
    }),
    env
  );
  assert.equal(unauthResp.status, 401);

  const wrongDbResp = await worker.fetch(
    new Request(
      `https://meowacc.com/api/_internal/d1/accounts/${ACCOUNT_ID}/d1/database/other-db/query`,
      {
        method: "POST",
        headers: {
          authorization: `Bearer ${INTERNAL_SECRET}`,
          "content-type": "application/json",
        },
        body: JSON.stringify({ sql: "SELECT 1", params: [] }),
      }
    ),
    env
  );
  assert.equal(wrongDbResp.status, 403);
});

test("internal D1 bridge executes parameterized SQL and returns Cloudflare D1 v4 envelope", async () => {
  const calls = [];
  const env = makeEnv({
    DB: createMockDb(async (sql, params) => {
      calls.push({ sql, params });
      return [{ account_id: "usr_1", email: "willcruzanswers@example.com" }];
    }),
  });

  const resp = await worker.fetch(
    new Request(BRIDGE_URL, {
      method: "POST",
      headers: {
        authorization: `Bearer ${INTERNAL_SECRET}`,
        "content-type": "application/json",
      },
      body: JSON.stringify({
        sql: "SELECT account_id, email FROM user_accounts WHERE email = ?1",
        params: ["willcruzanswers@example.com"],
      }),
    }),
    env
  );

  assert.equal(resp.status, 200);
  const body = await resp.json();
  assert.equal(body.success, true);
  assert.equal(body.result.length, 1);
  assert.equal(body.result[0].results[0].account_id, "usr_1");
  assert.equal(calls.length, 1);
  assert.deepEqual(calls[0].params, ["willcruzanswers@example.com"]);
});

test("MeowaccContainer auto-wires Worker D1 bridge when CLOUDFLARE_D1_API_TOKEN is absent", async () => {
  let startedEnv = null;
  const mockState = {
    container: {
      running: false,
      async start(opts) {
        startedEnv = opts.env;
        this.running = true;
      },
      getTcpPort() {
        return {
          async fetch() {
            return new Response(JSON.stringify({ status: "ok" }), { status: 200 });
          },
        };
      },
    },
  };

  const container = new MeowaccContainer(mockState, makeEnv());
  const resp = await container.fetch(new Request("https://meowacc.com/healthz"));
  assert.equal(resp.status, 200);
  assert.ok(startedEnv);
  assert.equal(startedEnv.CLOUDFLARE_API_BASE_URL, "https://meowacc.com/api/_internal/d1");
  assert.equal(startedEnv.CLOUDFLARE_D1_API_TOKEN, INTERNAL_SECRET);
  assert.equal(startedEnv.MEOWACC_R2_BRIDGE_URL, "https://meowacc.com/api/_internal/r2");
  assert.equal(startedEnv.MEOWACC_R2_BRIDGE_TOKEN, INTERNAL_SECRET);
});

test("MeowaccContainer preserves explicit CLOUDFLARE_D1_API_TOKEN without overriding base URL", async () => {
  let startedEnv = null;
  const mockState = {
    container: {
      running: false,
      async start(opts) {
        startedEnv = opts.env;
        this.running = true;
      },
      getTcpPort() {
        return {
          async fetch() {
            return new Response(JSON.stringify({ status: "ok" }), { status: 200 });
          },
        };
      },
    },
  };

  const container = new MeowaccContainer(
    mockState,
    makeEnv({ CLOUDFLARE_D1_API_TOKEN: "cf-explicit-d1-token-abcdef123456" })
  );
  const resp = await container.fetch(new Request("https://meowacc.com/healthz"));
  assert.equal(resp.status, 200);
  assert.ok(startedEnv);
  assert.equal(startedEnv.CLOUDFLARE_D1_API_TOKEN, "cf-explicit-d1-token-abcdef123456");
  assert.equal(startedEnv.CLOUDFLARE_API_BASE_URL, undefined);
});

test("internal R2 bridge enforces auth/origin/key safety and round-trips PUT/GET/list/DELETE", async () => {
  const env = makeEnv();
  const objUrl = "https://meowacc.com/api/_internal/r2/object/telemetry/shards/shard_0001.glxb";

  const originResp = await worker.fetch(
    new Request(objUrl, {
      method: "GET",
      headers: {
        origin: "https://meowacc.com",
        authorization: `Bearer ${INTERNAL_SECRET}`,
      },
    }),
    env
  );
  assert.equal(originResp.status, 403);

  const unauthResp = await worker.fetch(
    new Request(objUrl, {
      method: "GET",
      headers: { authorization: "Bearer invalid-secret" },
    }),
    env
  );
  assert.equal(unauthResp.status, 401);

  const traversalResp = await worker.fetch(
    new Request("https://meowacc.com/api/_internal/r2/object/..%2Fsecret.txt", {
      method: "GET",
      headers: { authorization: `Bearer ${INTERNAL_SECRET}` },
    }),
    env
  );
  assert.equal(traversalResp.status, 400);

  const payload = new Uint8Array([0x47, 0x4c, 0x58, 0x42, 0x03, 0x01, 0x42]);
  const putResp = await worker.fetch(
    new Request(objUrl, {
      method: "PUT",
      headers: {
        authorization: `Bearer ${INTERNAL_SECRET}`,
        "content-type": "application/octet-stream",
      },
      body: payload,
    }),
    env
  );
  assert.equal(putResp.status, 200);

  const getResp = await worker.fetch(
    new Request(objUrl, {
      method: "GET",
      headers: { authorization: `Bearer ${INTERNAL_SECRET}` },
    }),
    env
  );
  assert.equal(getResp.status, 200);
  assert.deepEqual(new Uint8Array(await getResp.arrayBuffer()), payload);

  const listResp = await worker.fetch(
    new Request("https://meowacc.com/api/_internal/r2/list?prefix=telemetry/", {
      method: "GET",
      headers: { authorization: `Bearer ${INTERNAL_SECRET}` },
    }),
    env
  );
  assert.equal(listResp.status, 200);
  const listed = await listResp.json();
  assert.equal(listed.keys.length, 1);
  assert.equal(listed.keys[0].key, "telemetry/shards/shard_0001.glxb");

  const delResp = await worker.fetch(
    new Request(objUrl, {
      method: "DELETE",
      headers: { authorization: `Bearer ${INTERNAL_SECRET}` },
    }),
    env
  );
  assert.equal(delResp.status, 200);

  const missingResp = await worker.fetch(
    new Request(objUrl, {
      method: "GET",
      headers: { authorization: `Bearer ${INTERNAL_SECRET}` },
    }),
    env
  );
  assert.equal(missingResp.status, 404);
});
