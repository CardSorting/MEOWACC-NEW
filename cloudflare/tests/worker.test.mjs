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

test("wrangler.toml uses real Cloudflare D1 and KV identifiers (no zero placeholders)", () => {
  const toml = fs.readFileSync(path.resolve("cloudflare/wrangler.toml"), "utf8");
  assert.doesNotMatch(toml, /00000000-0000-0000-0000-000000000000/);
  assert.doesNotMatch(toml, /00000000000000000000000000000000/);
});
