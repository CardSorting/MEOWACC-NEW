-- [LAYER: INFRASTRUCTURE]
-- MEOW/ACC Studio D1 Control-Plane Schema

CREATE TABLE IF NOT EXISTS catalog_releases (
  slug TEXT PRIMARY KEY,
  catalog TEXT NOT NULL,
  name TEXT NOT NULL,
  line TEXT NOT NULL,
  status TEXT NOT NULL,
  platform TEXT NOT NULL,
  href TEXT NOT NULL,
  field TEXT NOT NULL,
  ink TEXT NOT NULL,
  icon TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS release_manifests (
  slug TEXT PRIMARY KEY,
  tag TEXT NOT NULL,
  version TEXT NOT NULL,
  build INTEGER NOT NULL,
  payload_json TEXT NOT NULL,
  source TEXT NOT NULL,
  fetched_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS release_audit_log (
  id TEXT PRIMARY KEY,
  slug TEXT NOT NULL,
  event_type TEXT NOT NULL,
  detail TEXT NOT NULL,
  request_id TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_audit_slug_created
  ON release_audit_log (slug, created_at DESC);

INSERT OR IGNORE INTO catalog_releases (
  slug, catalog, name, line, status, platform, href, field, ink, icon, updated_at
) VALUES (
  'heav3ns-code',
  'MA-001',
  'HEAV3NS-CODE',
  'A native workspace for LUMI. Tell it what you want, watch every step, approve before anything ships.',
  'out-now',
  'macOS 14+',
  '/code',
  '#2849bc',
  '#f7faff',
  '/releases/heav3ns-code/app-icon.svg',
  '2026-12-11T00:00:00Z'
);
