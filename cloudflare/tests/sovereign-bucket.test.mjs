// [LAYER: UI]
import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";

import worker from "../src/worker.ts";

const ADMIN_SECRET = "meowacc-edge-admin-sovereign-secret-123456";

function createMockR2Bucket() {
  const store = new Map();
  return {
    async get(key) {
      const entry = store.get(key);
      if (!entry) return null;
      return {
        key,
        size: entry.bytes.byteLength,
        uploaded: entry.uploaded,
        customMetadata: entry.customMetadata,
        httpMetadata: entry.httpMetadata,
        async arrayBuffer() {
          return entry.bytes.buffer.slice(
            entry.bytes.byteOffset,
            entry.bytes.byteOffset + entry.bytes.byteLength
          );
        },
      };
    },
    async put(key, value, options = {}) {
      const bytes =
        value instanceof Uint8Array
          ? new Uint8Array(value)
          : new Uint8Array(typeof value === "string" ? Buffer.from(value) : value);
      store.set(key, {
        bytes,
        uploaded: new Date().toISOString(),
        customMetadata: options.customMetadata ?? {},
        httpMetadata: options.httpMetadata ?? {},
      });
    },
    async list(options = {}) {
      const prefix = options.prefix ?? "";
      const limit = options.limit ?? 100;
      const objects = [];
      for (const [key, entry] of store.entries()) {
        if (key.startsWith(prefix)) {
          objects.push({
            key,
            size: entry.bytes.byteLength,
            uploaded: entry.uploaded,
            customMetadata: entry.customMetadata,
          });
        }
      }
      return { objects: objects.slice(0, limit), truncated: objects.length > limit };
    },
    async delete(key) {
      store.delete(key);
    },
  };
}

test("wrangler.toml binds private SOVEREIGN_TELEMETRY_BUCKET and frontend has zero references", () => {
  const toml = fs.readFileSync(path.resolve("cloudflare/wrangler.toml"), "utf8");
  assert.match(toml, /binding\s*=\s*"SOVEREIGN_TELEMETRY_BUCKET"/);
  assert.match(toml, /bucket_name\s*=\s*"meowacc-sovereign-telemetry"/);

  // Recursively verify frontend/src and frontend/app contain ZERO references to the admin bucket!
  const walk = (dir) => {
    if (!fs.existsSync(dir)) return;
    for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, ent.name);
      if (ent.isDirectory()) {
        walk(full);
      } else if (/\.(ts|tsx|js|jsx|mjs|json)$/.test(ent.name)) {
        const content = fs.readFileSync(full, "utf8");
        assert.doesNotMatch(
          content,
          /sovereign-telemetry|SOVEREIGN_TELEMETRY_BUCKET|meowacc-sovereign-telemetry/,
          `Frontend file ${full} must NEVER reference admin sovereign telemetry bucket`
        );
      }
    }
  };
  walk(path.resolve("frontend/src"));
  walk(path.resolve("frontend/app"));
});

test("worker enforces backend/admin-only auth, blocks CORS/Origin, and syncs to R2 bucket", async () => {
  const bucket = createMockR2Bucket();
  const env = {
    ASSETS: { fetch: async () => new Response("not found", { status: 404 }) },
    SOVEREIGN_TELEMETRY_BUCKET: bucket,
    MEOWACC_INTERNAL_SECRET: ADMIN_SECRET,
    MEOWACC_CORS_ORIGINS: "https://meowacc.com",
  };

  // 1. Browser CORS preflight blocked with 403 and ZERO access-control-allow-origin
  const preflight = await worker.fetch(
    new Request("https://meowacc.com/api/admin/sovereign-telemetry/sync", {
      method: "OPTIONS",
      headers: { origin: "https://meowacc.com" },
    }),
    env
  );
  assert.equal(preflight.status, 403);
  assert.equal(preflight.headers.get("access-control-allow-origin"), null);

  // 2. Unauthenticated rejected (401)
  const unauth = await worker.fetch(
    new Request("https://meowacc.com/api/admin/sovereign-telemetry/objects"),
    env
  );
  assert.equal(unauth.status, 401);

  // 3. Valid admin sync into R2 bucket with SHA-256 verification
  const payload = Buffer.from(
    JSON.stringify({ episodeId: "ep-edge-1", target: "nano_edge_05b_3b", compX: 2.5 }) + "\n"
  );
  const sha = crypto.createHash("sha256").update(payload).digest("hex");

  const putResp = await worker.fetch(
    new Request("https://meowacc.com/api/admin/sovereign-telemetry/sync", {
      method: "POST",
      headers: {
        "x-meowacc-internal-secret": ADMIN_SECRET,
        "x-heav3ns-object-key": "host-01/sft_episodes.jsonl",
        "x-heav3ns-payload-sha256": sha,
        "x-heav3ns-target-class": "nano_edge_05b_3b",
        "x-heav3ns-compression-ratio": "2.50",
      },
      body: payload,
    }),
    env
  );
  assert.equal(putResp.status, 201);
  assert.equal(putResp.headers.get("access-control-allow-origin"), null);
  assert.equal(putResp.headers.get("x-meowacc-scope"), "admin-backend-only");
  const putJson = await putResp.json();
  assert.equal(putJson.deduplicated, false);
  assert.equal(putJson.sha256, sha);

  // 4. Duplicate sync deduplicates (200)
  const dupResp = await worker.fetch(
    new Request("https://meowacc.com/api/admin/sovereign-telemetry/sync", {
      method: "POST",
      headers: {
        "x-meowacc-internal-secret": ADMIN_SECRET,
        "x-heav3ns-object-key": "host-01/sft_episodes.jsonl",
        "x-heav3ns-payload-sha256": sha,
      },
      body: payload,
    }),
    env
  );
  assert.equal(dupResp.status, 200);
  assert.equal((await dupResp.json()).deduplicated, true);

  // 5. Admin list + download + delete work end-to-end
  const listResp = await worker.fetch(
    new Request("https://meowacc.com/api/admin/sovereign-telemetry/objects?prefix=host-01/", {
      headers: { "x-meowacc-internal-secret": ADMIN_SECRET },
    }),
    env
  );
  assert.equal(listResp.status, 200);
  const listJson = await listResp.json();
  assert.equal(listJson.totalObjects, 1);
  assert.equal(listJson.objects[0].metadata.targetClass, "nano_edge_05b_3b");

  const getResp = await worker.fetch(
    new Request("https://meowacc.com/api/admin/sovereign-telemetry/objects/host-01/sft_episodes.jsonl", {
      headers: { "x-meowacc-internal-secret": ADMIN_SECRET },
    }),
    env
  );
  assert.equal(getResp.status, 200);
  assert.equal(Buffer.from(await getResp.arrayBuffer()).toString("utf8"), payload.toString("utf8"));

  const delResp = await worker.fetch(
    new Request("https://meowacc.com/api/admin/sovereign-telemetry/objects/host-01/sft_episodes.jsonl", {
      method: "DELETE",
      headers: { "x-meowacc-internal-secret": ADMIN_SECRET },
    }),
    env
  );
  assert.equal(delResp.status, 200);
});
