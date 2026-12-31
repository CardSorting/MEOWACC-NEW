// [LAYER: UI]
import test from "node:test";
import assert from "node:assert/strict";

// Basic structural and helper smoke test for the Cloudflare Worker module.
import fs from "node:fs";
import path from "node:path";

test("wrangler.toml binds ASSETS to ../frontend/out and defines D1/R2/Container", () => {
  const toml = fs.readFileSync(path.resolve("cloudflare/wrangler.toml"), "utf8");
  assert.match(toml, /directory\s*=\s*"\.\.\/frontend\/out"/);
  assert.match(toml, /run_worker_first\s*=\s*\[[^\]]*"\/api\/\*"[^\]]*\]/);
  assert.match(toml, /\[\[d1_databases\]\]/);
  assert.match(toml, /\[\[r2_buckets\]\]/);
  assert.match(toml, /\[\[containers\]\]/);
  assert.match(toml, /image\s*=\s*"\.\.\/Dockerfile"/);
});

test("D1 migration 0001_init.sql seeds MA-001 heav3ns-code", () => {
  const sql = fs.readFileSync(path.resolve("cloudflare/migrations/0001_init.sql"), "utf8");
  assert.match(sql, /CREATE TABLE IF NOT EXISTS catalog_releases/);
  assert.match(sql, /'heav3ns-code'/);
  assert.match(sql, /'MA-001'/);
});

test("D1 migration 0002_telemetry_kernel.sql defines GLXB v3 shard catalog & rollups", () => {
  const sql = fs.readFileSync(path.resolve("cloudflare/migrations/0002_telemetry_kernel.sql"), "utf8");
  assert.match(sql, /CREATE TABLE IF NOT EXISTS telemetry_shards/);
  assert.match(sql, /min_timestamp_ms/);
  assert.match(sql, /max_timestamp_ms/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS telemetry_model_rollups/);
});

test("D1 migration 0003_org_accounts_seats.sql defines org accounts, team seats, and quarterly statements", () => {
  const sql = fs.readFileSync(path.resolve("cloudflare/migrations/0003_org_accounts_seats.sql"), "utf8");
  assert.match(sql, /CREATE TABLE IF NOT EXISTS org_accounts/);
  assert.match(sql, /desk_key_sha256/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS org_team_seats/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS org_quarterly_statements/);
});

test("D1 migration 0004_auth_sessions_settings.sql defines user accounts, sessions, and scoped tokens", () => {
  const sql = fs.readFileSync(path.resolve("cloudflare/migrations/0004_auth_sessions_settings.sql"), "utf8");
  assert.match(sql, /CREATE TABLE IF NOT EXISTS user_accounts/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS user_sessions/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS scoped_api_tokens/);
});

test("D1 migration 0005_billing_subscriptions.sql defines org_billing, checkout sessions, invoices, and webhooks", () => {
  const sql = fs.readFileSync(path.resolve("cloudflare/migrations/0005_billing_subscriptions.sql"), "utf8");
  assert.match(sql, /CREATE TABLE IF NOT EXISTS org_billing/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS billing_checkout_sessions/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS billing_invoices/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS billing_webhook_events/);
});

test("D1 migration 0006_curated_rankings_schedule.sql defines scheduled publication snapshots & state", () => {
  const sql = fs.readFileSync(
    path.resolve("cloudflare/migrations/0006_curated_rankings_schedule.sql"),
    "utf8"
  );
  assert.match(sql, /CREATE TABLE IF NOT EXISTS ranking_publication_snapshots/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS ranking_schedule_state/);
  assert.match(sql, /heav3ns\.telemetry\/v2/);
  assert.match(sql, /HEAV3NS-MICRO/);
});

test("wrangler.toml schedules curated rankings cron and uses real Cloudflare D1 and KV identifiers", () => {
  const toml = fs.readFileSync(path.resolve("cloudflare/wrangler.toml"), "utf8");
  assert.match(toml, /\[triggers\]/);
  assert.match(toml, /crons\s*=\s*\["\*\/15 \* \* \* \*"\]/);
  assert.match(toml, /MEOWACC_RANKINGS_CADENCE_SECS\s*=\s*"900"/);
  assert.match(toml, /CLOUDFLARE_D1_DATABASE_ID\s*=\s*"054af059-05e3-465d-bd66-c98344e1eae9"/);
  assert.doesNotMatch(toml, /00000000-0000-0000-0000-000000000000/);
  assert.doesNotMatch(toml, /00000000000000000000000000000000/);
});

test("D1 migration 0007_d1_state_version_and_glxb_shards.sql adds monotonic state_version, GLXB catalog & composite indexes", () => {
  const sql = fs.readFileSync(
    path.resolve("cloudflare/migrations/0007_d1_state_version_and_glxb_shards.sql"),
    "utf8"
  );
  assert.match(sql, /ADD COLUMN state_version INTEGER NOT NULL DEFAULT 0/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS ranking_glxb_shards/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS d1_mirror_checkpoints/);
  assert.match(sql, /idx_ranking_glxb_shards_route_rev/);
  assert.match(sql, /idx_telemetry_shards_bucket_window/);
});

test("D1 migration 0008_shards_categories_harnesses_and_sync.sql adds category/harness shard metadata, sync cursors, sync runs, harness rollups & quarantine", () => {
  const sql = fs.readFileSync(
    path.resolve("cloudflare/migrations/0008_shards_categories_harnesses_and_sync.sql"),
    "utf8"
  );
  assert.match(sql, /ALTER TABLE ranking_glxb_shards[\s\S]*ADD COLUMN shard_kind TEXT NOT NULL DEFAULT 'curated'/);
  assert.match(sql, /ALTER TABLE ranking_glxb_shards[\s\S]*ADD COLUMN category_slug TEXT/);
  assert.match(sql, /ALTER TABLE ranking_glxb_shards[\s\S]*ADD COLUMN format_version INTEGER NOT NULL DEFAULT 2/);
  assert.match(sql, /ALTER TABLE telemetry_shards[\s\S]*ADD COLUMN category_slug TEXT/);
  assert.match(sql, /ALTER TABLE telemetry_shards[\s\S]*ADD COLUMN harness_id TEXT/);
  assert.match(sql, /ALTER TABLE telemetry_shards[\s\S]*ADD COLUMN stripe_id INTEGER NOT NULL DEFAULT 0/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS telemetry_sync_cursors/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS telemetry_sync_runs/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS telemetry_harness_rollups/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS telemetry_sync_quarantine/);
  assert.match(sql, /idx_ranking_glxb_shards_kind_cat/);
  assert.match(sql, /idx_telemetry_shards_category_window/);
  assert.match(sql, /idx_telemetry_sync_cursors_channel_updated/);
  assert.match(sql, /idx_telemetry_sync_runs_channel_finished/);
  assert.match(sql, /idx_telemetry_harness_rollups_cat_methods/);
});

test("D1 migration 0009_creditwatch_ratings_agency.sql defines provider ratings, actions, surveillance cases, publications, and external evidence", () => {
  const sql = fs.readFileSync(
    path.resolve("cloudflare/migrations/0009_creditwatch_ratings_agency.sql"),
    "utf8"
  );
  assert.match(sql, /CREATE TABLE IF NOT EXISTS creditwatch_provider_ratings/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS creditwatch_rating_actions/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS creditwatch_surveillance_cases/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS creditwatch_publications/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS creditwatch_external_evidence/);
  assert.match(sql, /resolved_at_ms INTEGER/);
  assert.match(sql, /resolution_note TEXT/);
  assert.match(sql, /CW-METH-2026\.1/);
});

test("D1 migration 0010_user_session_telemetry_insights.sql defines personal sessions, daily squares, error codes, and crash events", () => {
  const sql = fs.readFileSync(
    path.resolve("cloudflare/migrations/0010_user_session_telemetry_insights.sql"),
    "utf8"
  );
  assert.match(sql, /CREATE TABLE IF NOT EXISTS user_telemetry_sessions/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS user_daily_activity/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS user_error_code_diagnostics/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS session_crash_events/);
  assert.match(sql, /idx_user_telemetry_sessions_crashes/);
  assert.match(sql, /idx_user_daily_activity_account_day/);
  assert.match(sql, /idx_user_error_codes_account_status/);
  assert.match(sql, /idx_session_crash_events_account_stage/);
});

test("D1 migration 0011_harness_plumbing_telemetry.sql extends harness rollups and adds controlled cohort rollups", () => {
  const sql = fs.readFileSync(
    path.resolve("cloudflare/migrations/0011_harness_plumbing_telemetry.sql"),
    "utf8"
  );
  assert.match(sql, /ADD COLUMN measured_waterfall_turns/);
  assert.match(sql, /ADD COLUMN total_orchestration_ms/);
  assert.match(sql, /ADD COLUMN total_dispatch_ms/);
  assert.match(sql, /ADD COLUMN total_provider_wait_ms/);
  assert.match(sql, /ADD COLUMN total_active_ms/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS telemetry_harness_cohort_rollups/);
  assert.match(sql, /idx_harness_cohort_lookup/);
});

test("worker_d1_edge_read serves GLXB shards & schedule fallback directly from D1 with ETag 304", async () => {
  const { tryEdgeReadGlxbShardsFromD1, tryEdgeReadScheduleFromD1 } = await import(
    "../src/worker_d1_edge_read.ts"
  );
  const mockDb = {
    prepare(sql) {
      return {
        bind() {
          return this;
        },
        async first() {
          if (sql.includes("FROM ranking_schedule_state")) {
            return {
              schedule_id: "primary",
              source_telemetry_schema: "heav3ns.telemetry/v2",
              source_runtime: "HEAV3NS-MICRO",
              cadence_seconds: 900,
              cron_expression: "*/15 * * * *",
              latest_revision: 3,
              last_published_at_ms: Date.now() - 10_000,
              next_refresh_at_ms: Date.now() + 890_000,
              state_version: 11,
              bundle_sha256: "bundle-sha-3",
              total_compressed_bytes: 49361,
              total_raw_bytes: 210068,
            };
          }
          return null;
        },
        async all() {
          if (sql.includes("FROM ranking_glxb_shards")) {
            return {
              results: [
                {
                  revision: 3,
                  route: "overview",
                  shard_id: 0,
                  schema_id: "meowacc.rankings.overview/v1",
                  file_name: "shard_0000_overview.jsonb",
                  record_count: 1,
                  byte_size: 5733,
                  raw_byte_size: 14367,
                  compressed: 1,
                  compression_ratio: 2.506,
                  sha256: "sha-overview-3",
                  state_version: 11,
                  updated_at_ms: Date.now(),
                },
              ],
            };
          }
          if (sql.includes("FROM ranking_publication_snapshots")) {
            return {
              results: [
                {
                  revision: 3,
                  published_at_ms: Date.now() - 10_000,
                  next_refresh_at_ms: Date.now() + 890_000,
                  cadence_seconds: 900,
                  trigger_source: "cron",
                  observed_turns: 66,
                  observed_models: 5,
                  sealed_shards: 2,
                  newly_sealed_shards: 1,
                  shards_compacted: 0,
                  snapshot_sha256: "bundle-sha-3",
                },
              ],
            };
          }
          return { results: [] };
        },
        async run() {
          return { success: true, meta: { changes: 1 } };
        },
      };
    },
  };

  const resp = await tryEdgeReadGlxbShardsFromD1(
    new Request("https://meowacc.com/api/rankings/shards"),
    mockDb
  );
  assert.ok(resp);
  assert.equal(resp.status, 200);
  assert.equal(resp.headers.get("x-meowacc-edge-read"), "d1-direct");
  assert.equal(resp.headers.get("x-meowacc-d1-state-version"), "11");
  const etag = resp.headers.get("etag");
  assert.ok(etag);
  const body = await resp.json();
  assert.equal(body.source, "d1_edge_direct");
  assert.equal(body.revision, 3);
  assert.equal(body.shards.length, 1);

  const condResp = await tryEdgeReadGlxbShardsFromD1(
    new Request("https://meowacc.com/api/rankings/shards", {
      headers: { "if-none-match": etag },
    }),
    mockDb
  );
  assert.ok(condResp);
  assert.equal(condResp.status, 304);

  const schedResp = await tryEdgeReadScheduleFromD1(
    new Request("https://meowacc.com/api/rankings/schedule"),
    mockDb
  );
  assert.ok(schedResp);
  assert.equal(schedResp.status, 200);
  assert.equal(schedResp.headers.get("x-meowacc-edge-read"), "d1-direct");
  const schedBody = await schedResp.json();
  assert.equal(schedBody.schedule.revision, 3);
  assert.equal(schedBody.schedule.observed_turns, 66);
});

test("worker attachSecurityHeaders disables edge buffering for text/event-stream SSE", async () => {
  const { attachSecurityHeaders } = await import("../src/worker.ts");
  const sseResp = new Response("event: ready\ndata: {}\n\n", {
    status: 200,
    headers: { "content-type": "text/event-stream; charset=utf-8" },
  });
  const secured = attachSecurityHeaders(sseResp, "req-sse-1", 1.2, "https://meowacc.com");
  assert.equal(secured.headers.get("x-accel-buffering"), "no");
  assert.equal(secured.headers.get("cache-control"), "no-cache, no-transform");
  assert.equal(secured.headers.get("x-request-id"), "req-sse-1");
});

test("worker caches /api/market/v1/* responses in MANIFEST_CACHE KV with edge ETag 304 and ingest purge", async () => {
  const mod = await import("../src/worker.ts");
  const worker = mod.default;
  const kvStore = new Map();
  let containerCalls = 0;

  const env = {
    MANIFEST_CACHE: {
      async get(key) {
        return kvStore.get(key) ?? null;
      },
      async put(key, val) {
        kvStore.set(key, val);
      },
      async delete(key) {
        kvStore.delete(key);
      },
    },
    MEOWACC_CONTAINER: {
      idFromName: (n) => n,
      get: () => ({
        async fetch(req) {
          containerCalls += 1;
          const u = new URL(req.url);
          if (req.method === "POST" && u.pathname === "/api/telemetry/ingest") {
            return new Response(JSON.stringify({ accepted: 1 }), { status: 200 });
          }
          return new Response(JSON.stringify({ schema: "meowacc.market/v1", assets: [] }), {
            status: 200,
            headers: {
              "content-type": "application/json; charset=utf-8",
              etag: '"market-etag-v1"',
            },
          });
        },
      }),
    },
    ASSETS: { fetch: async () => new Response("ok") },
  };

  const r1 = await worker.fetch(new Request("https://meowacc.com/api/market/v1/snapshot"), env);
  assert.equal(r1.status, 200);
  assert.equal(r1.headers.get("x-market-cache"), "MISS");
  assert.equal(r1.headers.get("etag"), '"market-etag-v1"');
  assert.equal(containerCalls, 1);

  const r2 = await worker.fetch(new Request("https://meowacc.com/api/market/v1/snapshot"), env);
  assert.equal(r2.status, 200);
  assert.equal(r2.headers.get("x-market-cache"), "HIT");
  assert.equal(containerCalls, 1);

  // Conditional If-None-Match answered with 304 directly from edge KV without waking container
  const r3 = await worker.fetch(
    new Request("https://meowacc.com/api/market/v1/snapshot", {
      headers: { "if-none-match": '"market-etag-v1"' },
    }),
    env
  );
  assert.equal(r3.status, 304);
  assert.equal(r3.headers.get("x-market-cache"), "HIT");
  assert.equal(containerCalls, 1);

  // Also warm a dynamic parameterized market route (/categories?window=7d)
  const c1 = await worker.fetch(
    new Request("https://meowacc.com/api/market/v1/categories?window=7d"),
    env
  );
  assert.equal(c1.headers.get("x-market-cache"), "MISS");
  const c2 = await worker.fetch(
    new Request("https://meowacc.com/api/market/v1/categories?window=7d"),
    env
  );
  assert.equal(c2.headers.get("x-market-cache"), "HIT");
  assert.equal(containerCalls, 2);

  // Ingesting telemetry advances O(1) KV epoch so EVERY dynamic market route invalidates cleanly
  const ingest = await worker.fetch(
    new Request("https://meowacc.com/api/telemetry/ingest", { method: "POST", body: "{}" }),
    env
  );
  assert.equal(ingest.status, 200);
  const r4 = await worker.fetch(new Request("https://meowacc.com/api/market/v1/snapshot"), env);
  assert.equal(r4.headers.get("x-market-cache"), "MISS");
  const c3 = await worker.fetch(
    new Request("https://meowacc.com/api/market/v1/categories?window=7d"),
    env
  );
  assert.equal(c3.headers.get("x-market-cache"), "MISS");
  assert.equal(containerCalls, 5);
});

test("worker routes /mcp and /.well-known/mcp.json to container and purges market KV on mutation", async () => {
  const workerMod = await import("../src/worker.ts");
  const worker = workerMod.default;

  const kvStore = new Map();
  let snapshotFetches = 0;

  const env = {
    MANIFEST_CACHE: {
      get: async (k) => kvStore.get(k) ?? null,
      put: async (k, v) => {
        kvStore.set(k, v);
      },
      delete: async (k) => {
        kvStore.delete(k);
      },
    },
    MEOWACC_CONTAINER: {
      idFromName: (n) => n,
      get: () => ({
        fetch: async (req) => {
          const u = new URL(req.url);
          if (u.pathname === "/mcp" && req.method === "POST") {
            return new Response(JSON.stringify({ jsonrpc: "2.0", id: 1, result: { ok: true } }), {
              status: 200,
              headers: {
                "content-type": "application/json",
                "x-meowacc-telemetry-mutated": "1",
              },
            });
          }
          if (u.pathname === "/mcp" && req.method === "DELETE") {
            return new Response(null, { status: 204 });
          }
          if (u.pathname === "/.well-known/mcp.json") {
            return new Response(JSON.stringify({ transport: "streamable_http" }), {
              status: 200,
              headers: { "content-type": "application/json" },
            });
          }
          if (
            u.pathname === "/.well-known/oauth-protected-resource" ||
            u.pathname === "/.well-known/oauth-protected-resource/mcp" ||
            u.pathname === "/mcp/.well-known/oauth-protected-resource"
          ) {
            return new Response(JSON.stringify({ resource: "https://meowacc.com/mcp", tier_required: false }), {
              status: 200,
              headers: { "content-type": "application/json" },
            });
          }
          if (
            u.pathname === "/.well-known/oauth-authorization-server" ||
            u.pathname === "/.well-known/openid-configuration"
          ) {
            return new Response(
              JSON.stringify({ issuer: "https://meowacc.com", code_challenge_methods_supported: ["S256"] }),
              { status: 200, headers: { "content-type": "application/json" } }
            );
          }
          if (u.pathname === "/oauth/register" && req.method === "POST") {
            return new Response(JSON.stringify({ client_id: "meow_mcp_test" }), {
              status: 201,
              headers: { "content-type": "application/json" },
            });
          }
          snapshotFetches += 1;
          return new Response(JSON.stringify({ harnesses: [] }), {
            status: 200,
            headers: {
              "content-type": "application/json",
              etag: `"h-etag-${snapshotFetches}"`,
            },
          });
        },
      }),
    },
    ASSETS: { fetch: async () => new Response("ok") },
  };

  // Warm /api/market/v1/harnesses
  const h1 = await worker.fetch(new Request("https://meowacc.com/api/market/v1/harnesses"), env);
  assert.equal(h1.headers.get("x-market-cache"), "MISS");
  const h2 = await worker.fetch(new Request("https://meowacc.com/api/market/v1/harnesses"), env);
  assert.equal(h2.headers.get("x-market-cache"), "HIT");
  assert.equal(snapshotFetches, 1);

  // OPTIONS /mcp CORS preflight
  const opt = await worker.fetch(new Request("https://meowacc.com/mcp", { method: "OPTIONS" }), env);
  assert.equal(opt.status, 204);
  assert.equal(opt.headers.get("access-control-allow-origin"), "*");

  // /.well-known/mcp.json, RFC 9728, RFC 8414 & /oauth/register routing
  const disc = await worker.fetch(new Request("https://meowacc.com/.well-known/mcp.json"), env);
  assert.equal(disc.status, 200);
  const prm = await worker.fetch(
    new Request("https://meowacc.com/.well-known/oauth-protected-resource"),
    env
  );
  assert.equal(prm.status, 200);
  const prmScoped = await worker.fetch(
    new Request("https://meowacc.com/.well-known/oauth-protected-resource/mcp"),
    env
  );
  assert.equal(prmScoped.status, 200);
  const oas = await worker.fetch(
    new Request("https://meowacc.com/.well-known/oauth-authorization-server"),
    env
  );
  assert.equal(oas.status, 200);
  const oidc = await worker.fetch(
    new Request("https://meowacc.com/.well-known/openid-configuration"),
    env
  );
  assert.equal(oidc.status, 200);
  const mcpDel = await worker.fetch(
    new Request("https://meowacc.com/mcp", { method: "DELETE" }),
    env
  );
  assert.equal(mcpDel.status, 204);
  const reg = await worker.fetch(
    new Request("https://meowacc.com/oauth/register", { method: "POST", body: "{}" }),
    env
  );
  assert.equal(reg.status, 201);

  // POST /mcp with telemetry mutation advances KV epoch -> /harnesses cache misses cleanly
  const mcpPost = await worker.fetch(
    new Request("https://meowacc.com/mcp", { method: "POST", body: "{}" }),
    env
  );
  assert.equal(mcpPost.status, 200);
  const h3 = await worker.fetch(new Request("https://meowacc.com/api/market/v1/harnesses"), env);
  assert.equal(h3.headers.get("x-market-cache"), "MISS");
  assert.equal(snapshotFetches, 2);

  // /api/market/v1/stream SSE must bypass KV cache and pass directly to container
  const sseResp = await worker.fetch(
    new Request("https://meowacc.com/api/market/v1/stream?category=cli_agent"),
    env
  );
  assert.equal(sseResp.status, 200);
  assert.equal(sseResp.headers.get("x-market-cache"), null);
});

test("worker caches /api/creditwatch/v1/* in MANIFEST_CACHE KV with ETag 304 and purges on committee mutation", async () => {
  const workerMod = await import("../src/worker.ts");
  const worker = workerMod.default;

  const kvStore = new Map();
  let overviewFetches = 0;
  let badgeFetches = 0;

  const env = {
    MANIFEST_CACHE: {
      get: async (k) => kvStore.get(k) ?? null,
      put: async (k, v) => {
        kvStore.set(k, v);
      },
      delete: async (k) => {
        kvStore.delete(k);
      },
    },
    MEOWACC_CONTAINER: {
      idFromName: (name) => name,
      get: () => ({
        fetch: async (req) => {
          const u = new URL(req.url);
          if (u.pathname === "/api/creditwatch/v1/committee/action" && req.method === "POST") {
            return new Response(JSON.stringify({ ok: true }), {
              status: 201,
              headers: { "content-type": "application/json" },
            });
          }
          if (u.pathname === "/api/creditwatch/v1/badge/anthropic.svg") {
            badgeFetches += 1;
            return new Response("<svg>AA</svg>", {
              status: 200,
              headers: {
                "content-type": "image/svg+xml; charset=utf-8",
                etag: `"cw-badge-${badgeFetches}"`,
              },
            });
          }
          overviewFetches += 1;
          return new Response(JSON.stringify({ schema: "meowacc.creditwatch/v1", registry: [] }), {
            status: 200,
            headers: {
              "content-type": "application/json",
              etag: `"cw-ov-${overviewFetches}"`,
            },
          });
        },
      }),
    },
    ASSETS: { fetch: async () => new Response("ok") },
  };

  // 1. First GET /overview misses KV cache and warms it
  const r1 = await worker.fetch(new Request("https://meowacc.com/api/creditwatch/v1/overview"), env);
  assert.equal(r1.status, 200);
  assert.equal(r1.headers.get("x-creditwatch-cache"), "MISS");
  assert.equal(overviewFetches, 1);

  // 2. Second GET /overview hits KV cache
  const r2 = await worker.fetch(new Request("https://meowacc.com/api/creditwatch/v1/overview"), env);
  assert.equal(r2.status, 200);
  assert.equal(r2.headers.get("x-creditwatch-cache"), "HIT");
  assert.equal(overviewFetches, 1);

  // 3. Matching If-None-Match returns edge 304 Not Modified without waking container
  const r3 = await worker.fetch(
    new Request("https://meowacc.com/api/creditwatch/v1/overview", {
      headers: { "if-none-match": '"cw-ov-1"' },
    }),
    env
  );
  assert.equal(r3.status, 304);
  assert.equal(r3.headers.get("x-creditwatch-cache"), "HIT");
  assert.equal(overviewFetches, 1);

  // 4. SVG badge also caches cleanly in KV
  const b1 = await worker.fetch(
    new Request("https://meowacc.com/api/creditwatch/v1/badge/anthropic.svg"),
    env
  );
  assert.equal(b1.headers.get("x-creditwatch-cache"), "MISS");
  const b2 = await worker.fetch(
    new Request("https://meowacc.com/api/creditwatch/v1/badge/anthropic.svg"),
    env
  );
  assert.equal(b2.headers.get("x-creditwatch-cache"), "HIT");
  assert.equal(badgeFetches, 1);

  // 5. POST committee action atomically advances CreditWatch epoch -> next GET misses cleanly
  const mut = await worker.fetch(
    new Request("https://meowacc.com/api/creditwatch/v1/committee/action", {
      method: "POST",
      body: JSON.stringify({ provider_id: "anthropic" }),
    }),
    env
  );
  assert.equal(mut.status, 201);
  const r4 = await worker.fetch(new Request("https://meowacc.com/api/creditwatch/v1/overview"), env);
  assert.equal(r4.headers.get("x-creditwatch-cache"), "MISS");
  assert.equal(overviewFetches, 2);
});

test("static asset _headers and attachSecurityHeaders enforce clickjacking, MIME, HSTS, and Permissions-Policy headers", async () => {
  const headersPath = path.resolve("frontend/public/_headers");
  const headersTxt = fs.readFileSync(headersPath, "utf8");
  assert.match(headersTxt, /X-Frame-Options:\s*DENY/i);
  assert.match(headersTxt, /X-Content-Type-Options:\s*nosniff/i);
  assert.match(headersTxt, /Referrer-Policy:\s*strict-origin-when-cross-origin/i);
  assert.match(headersTxt, /Strict-Transport-Security:\s*max-age=/i);
  assert.match(headersTxt, /Permissions-Policy:/i);

  const workerMod = await import("../src/worker.ts");
  const secured = workerMod.attachSecurityHeaders(new Response("ok"), "req-sec", 1.2, null);
  assert.equal(secured.headers.get("x-frame-options"), "DENY");
  assert.equal(secured.headers.get("x-content-type-options"), "nosniff");
  assert.equal(secured.headers.get("referrer-policy"), "strict-origin-when-cross-origin");
  assert.match(secured.headers.get("strict-transport-security") ?? "", /max-age=/);
  assert.ok(secured.headers.get("permissions-policy"));
});

test("D1 migration 0012_chess_elo_arena.sql defines pooled Glicko-2 ratings, online matches, and rating history", () => {
  const sql = fs.readFileSync(
    path.resolve("cloudflare/migrations/0012_chess_elo_arena.sql"),
    "utf8"
  );
  assert.match(sql, /CREATE TABLE IF NOT EXISTS chess_player_ratings/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS chess_matches/);
  assert.match(sql, /CREATE TABLE IF NOT EXISTS chess_rating_history/);
  assert.match(sql, /idx_chess_ratings_pool_leaderboard/);
  assert.match(sql, /idx_chess_matches_status_pool/);
});

test("worker caches /api/chess/v1/leaderboard with ETag 304 and invalidates on match POST mutation", async () => {
  const workerMod = await import("../src/worker.ts");
  const worker = workerMod.default;
  const kvStore = new Map();
  let lbFetches = 0;

  const env = {
    MANIFEST_CACHE: {
      async get(key) {
        return kvStore.has(key) ? kvStore.get(key) : null;
      },
      async put(key, value) {
        kvStore.set(key, value);
      },
    },
    MEOWACC_CONTAINER: {
      idFromName: () => "primary",
      get: () => ({
        async fetch(req) {
          const url = new URL(req.url);
          if (url.pathname === "/api/chess/v1/leaderboard") {
            lbFetches += 1;
            return new Response(JSON.stringify({ pool: "blitz", entries: [] }), {
              status: 200,
              headers: {
                "content-type": "application/json; charset=utf-8",
                etag: '"chess-lb-1"',
              },
            });
          }
          if (url.pathname === "/api/chess/v1/matches/cm_1/move" && req.method === "POST") {
            return Response.json({ status: "active" }, { status: 200 });
          }
          return Response.json({ ok: true }, { status: 200 });
        },
      }),
    },
    ASSETS: { fetch: async () => new Response("ok") },
  };

  const r1 = await worker.fetch(
    new Request("https://meowacc.com/api/chess/v1/leaderboard?pool=blitz"),
    env
  );
  assert.equal(r1.status, 200);
  assert.equal(r1.headers.get("x-chess-cache"), "MISS");
  assert.equal(lbFetches, 1);

  const r2 = await worker.fetch(
    new Request("https://meowacc.com/api/chess/v1/leaderboard?pool=blitz"),
    env
  );
  assert.equal(r2.status, 200);
  assert.equal(r2.headers.get("x-chess-cache"), "HIT");
  assert.equal(lbFetches, 1);

  const r3 = await worker.fetch(
    new Request("https://meowacc.com/api/chess/v1/leaderboard?pool=blitz", {
      headers: { "if-none-match": '"chess-lb-1"' },
    }),
    env
  );
  assert.equal(r3.status, 304);
  assert.equal(lbFetches, 1);

  const mut = await worker.fetch(
    new Request("https://meowacc.com/api/chess/v1/matches/cm_1/move", {
      method: "POST",
      body: JSON.stringify({ uci: "e2e4" }),
    }),
    env
  );
  assert.equal(mut.status, 200);

  const r4 = await worker.fetch(
    new Request("https://meowacc.com/api/chess/v1/leaderboard?pool=blitz"),
    env
  );
  assert.equal(r4.headers.get("x-chess-cache"), "MISS");
  assert.equal(lbFetches, 2);
});

test("worker does not poison MANIFEST_CACHE KV with empty observed_turns=0 cold-boot market snapshots", async () => {
  const mod = await import("../src/worker.ts");
  const worker = mod.default;
  const kvStore = new Map();
  let calls = 0;

  const env = {
    MANIFEST_CACHE: {
      async get(key) {
        return kvStore.get(key) ?? null;
      },
      async put(key, val) {
        kvStore.set(key, val);
      },
      async delete(key) {
        kvStore.delete(key);
      },
    },
    MEOWACC_CONTAINER: {
      idFromName: (n) => n,
      get: () => ({
        async fetch() {
          calls += 1;
          const observedTurns = calls === 1 ? 0 : 69;
          return new Response(
            JSON.stringify({
              schema: "meowacc.market/v1",
              schedule: { observed_turns: observedTurns, revision: calls },
              assets: [],
            }),
            {
              status: 200,
              headers: {
                "content-type": "application/json; charset=utf-8",
                etag: `"market-etag-${observedTurns}"`,
              },
            }
          );
        },
      }),
    },
    ASSETS: { fetch: async () => new Response("ok") },
  };

  // Call 1 returns cold-boot observed_turns=0 -> MUST NOT cache in KV
  const r1 = await worker.fetch(new Request("https://meowacc.com/api/market/v1/snapshot"), env);
  assert.equal(r1.status, 200);
  assert.equal(r1.headers.get("x-market-cache"), "BYPASS-EMPTY");
  assert.equal(r1.headers.get("cache-control"), "no-store");
  assert.equal(calls, 1);

  // Call 2 hits container immediately (not poisoned by Call 1) and caches the hydrated 69-turn snapshot
  const r2 = await worker.fetch(new Request("https://meowacc.com/api/market/v1/snapshot"), env);
  assert.equal(r2.status, 200);
  assert.equal(r2.headers.get("x-market-cache"), "MISS");
  assert.equal(calls, 2);

  // Call 3 serves hydrated 69-turn snapshot from edge KV
  const r3 = await worker.fetch(new Request("https://meowacc.com/api/market/v1/snapshot"), env);
  assert.equal(r3.status, 200);
  assert.equal(r3.headers.get("x-market-cache"), "HIT");
  assert.equal(calls, 2);
});

test("handleCreditWatchEdgeRequest never caches cold-boot observed_turns_total=0 overview in KV", async () => {
  const mod = await import("../src/worker.ts");
  const worker = mod.default;
  const kvStore = new Map();
  let calls = 0;
  const env = {
    MANIFEST_CACHE: {
      async get(key) {
        return kvStore.get(key) ?? null;
      },
      async put(key, val) {
        kvStore.set(key, val);
      },
      async delete(key) {
        kvStore.delete(key);
      },
    },
    MEOWACC_CONTAINER: {
      idFromName: (n) => n,
      get: () => ({
        async fetch() {
          calls += 1;
          const observedTurns = calls === 1 ? 0 : 69;
          return new Response(
            JSON.stringify({
              schema: "meowacc.creditwatch/v1",
              observed_turns_total: observedTurns,
              registry: [],
            }),
            {
              status: 200,
              headers: {
                "content-type": "application/json; charset=utf-8",
                etag: `"cw-etag-${observedTurns}"`,
              },
            }
          );
        },
      }),
    },
    ASSETS: { fetch: async () => new Response("ok") },
  };

  // Call 1 returns cold-boot observed_turns_total=0 -> MUST bypass KV
  const r1 = await worker.fetch(
    new Request("https://meowacc.com/api/creditwatch/v1/overview"),
    env
  );
  assert.equal(r1.status, 200);
  assert.equal(r1.headers.get("x-creditwatch-cache"), "BYPASS-EMPTY");
  assert.equal(r1.headers.get("cache-control"), "no-store");
  assert.equal(calls, 1);

  // Call 2 hits container immediately and caches hydrated 69-turn overview
  const r2 = await worker.fetch(
    new Request("https://meowacc.com/api/creditwatch/v1/overview"),
    env
  );
  assert.equal(r2.status, 200);
  assert.equal(r2.headers.get("x-creditwatch-cache"), "MISS");
  assert.equal(calls, 2);

  // Call 3 serves hydrated 69-turn overview from edge KV
  const r3 = await worker.fetch(
    new Request("https://meowacc.com/api/creditwatch/v1/overview"),
    env
  );
  assert.equal(r3.status, 200);
  assert.equal(r3.headers.get("x-creditwatch-cache"), "HIT");
  assert.equal(calls, 2);
});

test("worker serves stale-while-revalidate KV immediately and refreshes in background via waitUntil", async () => {
  const { default: worker } = await import("../src/worker.ts");
  const kvStore = new Map();
  let calls = 0;
  const waitUntilPromises = [];
  const env = {
    MANIFEST_CACHE: {
      async get(key) {
        return kvStore.get(key) ?? null;
      },
      async put(key, value) {
        kvStore.set(key, value);
      },
      async delete(key) {
        kvStore.delete(key);
      },
    },
    MEOWACC_CONTAINER: {
      idFromName: () => "primary",
      get: () => ({
        fetch: async () => {
          calls += 1;
          return Response.json(
            {
              schema: "meowacc.market/v1",
              schedule: { revision: calls, observed_turns: 262 + calls },
            },
            { status: 200, headers: { etag: `"rev-${calls}"` } }
          );
        },
      }),
    },
    ASSETS: { fetch: async () => new Response("ok") },
  };
  const ctx = {
    waitUntil(p) {
      waitUntilPromises.push(p);
    },
  };

  // Seed KV with a stale (>30s old) non-zero snapshot on epoch 0
  const staleEnvelope = JSON.stringify({
    body: JSON.stringify({
      schema: "meowacc.market/v1",
      schedule: { revision: 1, observed_turns: 262 },
    }),
    etag: '"rev-1"',
    contentType: "application/json; charset=utf-8",
    storedAtMs: Date.now() - 120_000,
  });
  kvStore.set("market:v1:e0:/api/market/v1/snapshot", staleEnvelope);
  kvStore.set("market:v1:lkg:/api/market/v1/snapshot", staleEnvelope);

  // Request returns STALE immediately without blocking on container cold start
  const r1 = await worker.fetch(
    new Request("https://meowacc.com/api/market/v1/snapshot"),
    env,
    ctx
  );
  assert.equal(r1.status, 200);
  assert.equal(r1.headers.get("x-market-cache"), "STALE");
  const j1 = await r1.json();
  assert.equal(j1.schedule.observed_turns, 262);
  assert.equal(waitUntilPromises.length, 1);

  // Await background refresh -> subsequent request gets fresh HIT
  await Promise.all(waitUntilPromises);
  assert.equal(calls, 1);

  const r2 = await worker.fetch(
    new Request("https://meowacc.com/api/market/v1/snapshot"),
    env,
    ctx
  );
  assert.equal(r2.status, 200);
  assert.equal(r2.headers.get("x-market-cache"), "HIT");
  const j2 = await r2.json();
  assert.equal(j2.schedule.observed_turns, 263);
});

test("worker serves LKG fallback instead of cold-boot observed_turns=0 after epoch rotation", async () => {
  const { default: worker } = await import("../src/worker.ts");
  const kvStore = new Map();
  const env = {
    MANIFEST_CACHE: {
      async get(key) {
        return kvStore.get(key) ?? null;
      },
      async put(key, value) {
        kvStore.set(key, value);
      },
      async delete(key) {
        kvStore.delete(key);
      },
    },
    MEOWACC_CONTAINER: {
      idFromName: () => "primary",
      get: () => ({
        fetch: async () =>
          Response.json(
            {
              schema: "meowacc.market/v1",
              schedule: { revision: 0, observed_turns: 0 },
            },
            { status: 200 }
          ),
      }),
    },
    ASSETS: { fetch: async () => new Response("ok") },
  };

  kvStore.set("market:v1:epoch", "rotated-2");
  kvStore.set(
    "market:v1:lkg:/api/market/v1/snapshot",
    JSON.stringify({
      body: JSON.stringify({
        schema: "meowacc.market/v1",
        schedule: { revision: 4961, observed_turns: 262 },
      }),
      etag: '"rev-4961"',
      contentType: "application/json; charset=utf-8",
      storedAtMs: Date.now() - 60_000,
    })
  );

  const r1 = await worker.fetch(
    new Request("https://meowacc.com/api/market/v1/snapshot"),
    env
  );
  assert.equal(r1.status, 200);
  assert.equal(r1.headers.get("x-market-cache"), "STALE-FALLBACK");
  const j1 = await r1.json();
  assert.equal(j1.schedule.observed_turns, 262);
});

test("worker coalesces concurrent stale-while-revalidate refreshes into a single upstream container fetch", async () => {
  const { default: worker } = await import("../src/worker.ts");
  const kvStore = new Map();
  let calls = 0;
  let releaseUpstream;
  const upstreamGate = new Promise((resolve) => {
    releaseUpstream = resolve;
  });
  const waitUntilPromises = [];
  const env = {
    MANIFEST_CACHE: {
      async get(key) {
        return kvStore.get(key) ?? null;
      },
      async put(key, value) {
        kvStore.set(key, value);
      },
      async delete(key) {
        kvStore.delete(key);
      },
    },
    MEOWACC_CONTAINER: {
      idFromName: () => "primary",
      get: () => ({
        fetch: async () => {
          calls += 1;
          await upstreamGate;
          return Response.json(
            {
              schema: "meowacc.market/v1",
              schedule: { revision: 5000, observed_turns: 300 },
            },
            { status: 200, headers: { etag: '"rev-5000"' } }
          );
        },
      }),
    },
    ASSETS: { fetch: async () => new Response("ok") },
  };
  const ctx = {
    waitUntil(p) {
      waitUntilPromises.push(p);
    },
  };

  kvStore.set("market:v1:epoch", "coalesce-epoch");
  const staleEnvelope = JSON.stringify({
    body: JSON.stringify({
      schema: "meowacc.market/v1",
      schedule: { revision: 4999, observed_turns: 299 },
    }),
    etag: '"rev-4999"',
    contentType: "application/json; charset=utf-8",
    storedAtMs: Date.now() - 120_000,
  });
  kvStore.set("market:v1:ecoalesce-epoch:/api/market/v1/snapshot", staleEnvelope);
  kvStore.set("market:v1:lkg:/api/market/v1/snapshot", staleEnvelope);

  const responses = await Promise.all(
    Array.from({ length: 5 }, () =>
      worker.fetch(new Request("https://meowacc.com/api/market/v1/snapshot"), env, ctx)
    )
  );
  for (const r of responses) {
    assert.equal(r.status, 200);
    assert.equal(r.headers.get("x-market-cache"), "STALE");
  }
  assert.equal(calls, 1);

  releaseUpstream();
  await Promise.all(waitUntilPromises);
  assert.equal(calls, 1);
});
