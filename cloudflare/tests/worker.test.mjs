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
