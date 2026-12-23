// [LAYER: INFRASTRUCTURE]
// Edge-direct Cloudflare D1 read-through & watermark sync for MEOW/ACC curated rankings
// (ported from `GALXAI-NEW-main/cloudflare/src/worker_cms_edge_read.ts` pattern).
//
// Serves cold-boot-critical schedule & GLXB v2 shard catalog reads directly from Cloudflare D1
// with weak ETag conditional 304 support and fail-open fallback to the Rust container.

export interface D1PreparedStatementLike {
  bind(...values: unknown[]): D1PreparedStatementLike;
  first<T = unknown>(): Promise<T | null>;
  all<T = unknown>(): Promise<{ results?: T[] }>;
  run(): Promise<{ success?: boolean; meta?: { changes?: number } }>;
}

export interface D1DatabaseLike {
  prepare(sql: string): D1PreparedStatementLike;
}

interface ScheduleStateRow {
  schedule_id: string;
  source_telemetry_schema: string;
  source_runtime: string;
  cadence_seconds: number;
  cron_expression: string;
  latest_revision: number;
  last_published_at_ms: number | null;
  next_refresh_at_ms: number | null;
  state_version?: number;
  bundle_sha256?: string | null;
  total_compressed_bytes?: number;
  total_raw_bytes?: number;
}

interface PublicationRow {
  revision: number;
  published_at_ms: number;
  next_refresh_at_ms: number;
  cadence_seconds: number;
  trigger_source: string;
  observed_turns: number;
  observed_models: number;
  sealed_shards: number;
  newly_sealed_shards: number;
  shards_compacted: number;
  snapshot_sha256: string;
}

interface GlxbShardRow {
  revision: number;
  route: string;
  shard_id: number;
  schema_id: string;
  file_name: string;
  record_count: number;
  byte_size: number;
  raw_byte_size: number;
  compressed: number;
  compression_ratio: number;
  sha256: string;
  state_version: number;
  updated_at_ms: number;
  shard_kind?: string | null;
  category_slug?: string | null;
  format_version?: number | null;
  min_timestamp_ms?: number | null;
  max_timestamp_ms?: number | null;
}

export function edgeEtagMatches(ifNoneMatch: string | null, etag: string): boolean {
  if (!ifNoneMatch) return false;
  const clean = etag.replace(/^W\//i, "").trim();
  for (const part of ifNoneMatch.split(",")) {
    const t = part.trim();
    if (t === "*" || t.replace(/^W\//i, "") === clean) {
      return true;
    }
  }
  return false;
}

/**
 * Edge-direct D1 read for `GET /api/rankings/shards`.
 * Returns `null` (fail-open to container) when D1 is unbound or contains no shard rows yet.
 */
export async function tryEdgeReadGlxbShardsFromD1(
  request: Request,
  db: D1DatabaseLike | undefined
): Promise<Response | null> {
  if (!db) return null;
  try {
    const [schedRow, shardResult] = await Promise.all([
      db
        .prepare(
          "SELECT schedule_id, source_telemetry_schema, source_runtime, cadence_seconds, cron_expression, latest_revision, last_published_at_ms, next_refresh_at_ms, state_version, bundle_sha256, total_compressed_bytes, total_raw_bytes FROM ranking_schedule_state WHERE schedule_id = 'primary' LIMIT 1"
        )
        .first<ScheduleStateRow>(),
      db
        .prepare(
          "SELECT revision, route, shard_id, schema_id, file_name, record_count, byte_size, raw_byte_size, compressed, compression_ratio, sha256, state_version, updated_at_ms, shard_kind, category_slug, format_version, min_timestamp_ms, max_timestamp_ms FROM ranking_glxb_shards WHERE revision = (SELECT MAX(revision) FROM ranking_glxb_shards) ORDER BY route ASC, shard_id ASC"
        )
        .all<GlxbShardRow>(),
    ]);
    const rows = shardResult?.results ?? [];
    if (rows.length === 0) {
      return null;
    }

    const revision = rows[0].revision;
    const stateVersion = schedRow?.state_version ?? rows[0].state_version ?? 0;
    const totalCompressed = rows.reduce((sum, r) => sum + Number(r.byte_size || 0), 0);
    const totalRaw = rows.reduce((sum, r) => sum + Number(r.raw_byte_size || 0), 0);
    const ratio = totalCompressed > 0 ? totalRaw / totalCompressed : 1.0;
    const etag = `W/"glxb-r${revision}-v${stateVersion}-${rows.length}"`;

    if (edgeEtagMatches(request.headers.get("if-none-match"), etag)) {
      return new Response(null, {
        status: 304,
        headers: {
          etag,
          "cache-control": "public, max-age=30, s-maxage=60, must-revalidate",
          "x-meowacc-edge-read": "d1-direct",
          "x-meowacc-d1-state-version": String(stateVersion),
        },
      });
    }

    return Response.json(
      {
        schema: "meowacc.rankings.sharded_jsonb/v1",
        source: "d1_edge_direct",
        revision,
        state_version: stateVersion,
        bundle_sha256: schedRow?.bundle_sha256 ?? null,
        total_compressed_bytes: totalCompressed,
        total_raw_bytes: totalRaw,
        compression_ratio: Number(ratio.toFixed(3)),
        shards: rows.map((r) => ({
          revision: r.revision,
          route: r.route,
          shard_id: r.shard_id,
          schema_id: r.schema_id,
          file_name: r.file_name,
          record_count: r.record_count,
          byte_size: r.byte_size,
          raw_byte_size: r.raw_byte_size,
          compressed: Boolean(r.compressed),
          compression_ratio: r.compression_ratio,
          sha256: r.sha256,
          state_version: r.state_version,
          updated_at_ms: r.updated_at_ms,
          shard_kind: r.shard_kind ?? "curated",
          category_slug: r.category_slug ?? null,
          format_version: r.format_version ?? 2,
          min_timestamp_ms: r.min_timestamp_ms ?? null,
          max_timestamp_ms: r.max_timestamp_ms ?? null,
        })),
      },
      {
        status: 200,
        headers: {
          etag,
          "cache-control": "public, max-age=30, s-maxage=60, must-revalidate",
          "x-meowacc-schema": "meowacc.rankings.sharded_jsonb/v1",
          "x-meowacc-edge-read": "d1-direct",
          "x-meowacc-d1-state-version": String(stateVersion),
        },
      }
    );
  } catch (err) {
    console.error("[meowacc:edge-d1] tryEdgeReadGlxbShardsFromD1 failed:", err);
    return null;
  }
}

/**
 * Edge-direct D1 fallback for `GET /api/rankings/schedule` when the Rust container is cold
 * or unavailable. Returns `null` if D1 has no published revisions yet.
 */
export async function tryEdgeReadScheduleFromD1(
  request: Request,
  db: D1DatabaseLike | undefined
): Promise<Response | null> {
  if (!db) return null;
  try {
    const [schedRow, historyResult] = await Promise.all([
      db
        .prepare(
          "SELECT schedule_id, source_telemetry_schema, source_runtime, cadence_seconds, cron_expression, latest_revision, last_published_at_ms, next_refresh_at_ms, state_version, bundle_sha256, total_compressed_bytes, total_raw_bytes FROM ranking_schedule_state WHERE schedule_id = 'primary' LIMIT 1"
        )
        .first<ScheduleStateRow>(),
      db
        .prepare(
          "SELECT revision, published_at_ms, next_refresh_at_ms, cadence_seconds, trigger_source, observed_turns, observed_models, sealed_shards, newly_sealed_shards, shards_compacted, snapshot_sha256 FROM ranking_publication_snapshots ORDER BY revision DESC LIMIT 24"
        )
        .all<PublicationRow>(),
    ]);
    const history = historyResult?.results ?? [];
    if (!schedRow && history.length === 0) {
      return null;
    }

    const latest = history[0] ?? null;
    const revision = latest?.revision ?? schedRow?.latest_revision ?? 0;
    const stateVersion = schedRow?.state_version ?? revision;
    const publishedAt = latest?.published_at_ms ?? schedRow?.last_published_at_ms ?? null;
    const cadenceSeconds = latest?.cadence_seconds ?? schedRow?.cadence_seconds ?? 900;
    const nextRefresh =
      latest?.next_refresh_at_ms ??
      schedRow?.next_refresh_at_ms ??
      (publishedAt ? publishedAt + cadenceSeconds * 1000 : Date.now() + cadenceSeconds * 1000);
    const nowMs = Date.now();
    const freshness = !publishedAt
      ? "pending_first_publish"
      : nowMs <= nextRefresh + cadenceSeconds * 1000
        ? "fresh"
        : "stale";
    const etag = `W/"sched-r${revision}-v${stateVersion}"`;

    if (edgeEtagMatches(request.headers.get("if-none-match"), etag)) {
      return new Response(null, {
        status: 304,
        headers: {
          etag,
          "cache-control": "public, max-age=15, s-maxage=30, must-revalidate",
          "x-meowacc-edge-read": "d1-direct",
          "x-meowacc-d1-state-version": String(stateVersion),
        },
      });
    }

    return Response.json(
      {
        schema: "meowacc.rankings.schedule/v1",
        schedule: {
          schema: "meowacc.rankings.schedule/v1",
          source_telemetry_schema: schedRow?.source_telemetry_schema ?? "heav3ns.telemetry/v2",
          source_runtime: schedRow?.source_runtime ?? "HEAV3NS-MICRO",
          cadence_seconds: cadenceSeconds,
          cron_expression: schedRow?.cron_expression ?? "*/15 * * * *",
          revision,
          published_at_ms: publishedAt,
          next_refresh_at_ms: nextRefresh,
          freshness,
          provenance: revision > 0 ? "live_scheduled" : "awaiting_telemetry",
          observed_turns: latest?.observed_turns ?? 0,
          observed_models: latest?.observed_models ?? 0,
          sealed_shards: latest?.sealed_shards ?? 0,
          hot_unsealed_turns: 0,
          last_ingest_at_ms: publishedAt,
          trigger_source: latest?.trigger_source ?? "d1_edge_direct",
          snapshot_sha256: latest?.snapshot_sha256 ?? schedRow?.bundle_sha256 ?? null,
          sync_diagnostics: null,
        },
        history,
      },
      {
        status: 200,
        headers: {
          etag,
          "cache-control": "public, max-age=15, s-maxage=30, must-revalidate",
          "x-meowacc-schema": "meowacc.rankings.schedule/v1",
          "x-meowacc-edge-read": "d1-direct",
          "x-meowacc-d1-state-version": String(stateVersion),
        },
      }
    );
  } catch (err) {
    console.error("[meowacc:edge-d1] tryEdgeReadGlxbShardsFromD1 failed:", err);
    return null;
  }
}

/**
 * Updates D1 `ranking_schedule_state` + `ranking_publication_snapshots` with a monotonic
 * `state_version` guard whenever the scheduled Cloudflare Cron triggers a fresh publication.
 */
export async function syncPublishedRevisionToD1(
  db: D1DatabaseLike | undefined,
  rawPayload: string
): Promise<void> {
  if (!db || !rawPayload) return;
  try {
    const parsed = JSON.parse(rawPayload) as {
      published?: Partial<PublicationRow>;
      record?: Partial<PublicationRow>;
    };
    const rec = parsed.published ?? parsed.record;
    if (!rec || typeof rec.revision !== "number" || rec.revision <= 0) {
      return;
    }
    await db
      .prepare(
        `INSERT INTO ranking_publication_snapshots (
          revision, published_at_ms, next_refresh_at_ms, cadence_seconds, trigger_source,
          observed_turns, observed_models, sealed_shards, newly_sealed_shards,
          shards_compacted, snapshot_sha256
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
        ON CONFLICT(revision) DO UPDATE SET
          published_at_ms = excluded.published_at_ms,
          next_refresh_at_ms = excluded.next_refresh_at_ms,
          observed_turns = excluded.observed_turns,
          observed_models = excluded.observed_models,
          sealed_shards = excluded.sealed_shards,
          snapshot_sha256 = excluded.snapshot_sha256`
      )
      .bind(
        rec.revision,
        rec.published_at_ms ?? Date.now(),
        rec.next_refresh_at_ms ?? Date.now() + 900_000,
        rec.cadence_seconds ?? 900,
        rec.trigger_source ?? "cron",
        rec.observed_turns ?? 0,
        rec.observed_models ?? 0,
        rec.sealed_shards ?? 0,
        rec.newly_sealed_shards ?? 0,
        rec.shards_compacted ?? 0,
        rec.snapshot_sha256 ?? ""
      )
      .run();

    await db
      .prepare(
        `UPDATE ranking_schedule_state
         SET latest_revision = ?1,
             last_published_at_ms = ?2,
             next_refresh_at_ms = ?3,
             cadence_seconds = ?4,
             bundle_sha256 = ?5,
             state_version = state_version + 1,
             updated_at = datetime('now')
         WHERE schedule_id = 'primary' AND latest_revision <= ?1`
      )
      .bind(
        rec.revision,
        rec.published_at_ms ?? Date.now(),
        rec.next_refresh_at_ms ?? Date.now() + 900_000,
        rec.cadence_seconds ?? 900,
        rec.snapshot_sha256 ?? ""
      )
      .run();

    const nowMs = Date.now();
    const publishedAt = rec.published_at_ms ?? nowMs;
    await db
      .prepare(
        `INSERT INTO telemetry_sync_runs (
          run_id, source_channel, trigger_source, started_at_ms, finished_at_ms, elapsed_ms,
          records_accepted, shards_sealed, revision, state_version, status
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'ok')
        ON CONFLICT(run_id) DO NOTHING`
      )
      .bind(
        `cron-rev-${rec.revision}-${publishedAt}`,
        "cron_publish",
        rec.trigger_source ?? "cron",
        publishedAt,
        nowMs,
        Math.max(0, nowMs - publishedAt),
        rec.observed_turns ?? 0,
        rec.newly_sealed_shards ?? 0,
        rec.revision,
        rec.revision
      )
      .run()
      .catch((err) => {
        console.error("[meowacc:edge-d1] telemetry_sync_runs insert failed:", err);
      });
  } catch (err) {
    // Non-fatal: container WAL + D1 mirror dead-letter journal remains authoritative.
    console.error("[meowacc:edge-d1] syncPublishedRevisionToD1 failed:", err);
  }
}
