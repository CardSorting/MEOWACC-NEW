// [LAYER: INFRASTRUCTURE]
// Edge-native MA-003 AGENT ARENA HTTP router: public overview & calendar slots,
// atomic D1 reservation booking, token-gated private status/report pull, and internal runner APIs.

import {
  constantTimeEqualSecret,
  extractBearerToken,
  isPlaceholderSecret,
} from "./worker_bridge_auth.ts";
import {
  ARENA_API_PREFIX,
  ARENA_DIVISIONS,
  ARENA_TIERS,
  HOLD_TTL_MS,
  MAX_BODY_BYTES,
  MAX_REPORT_BYTES,
  SEASON_0_VERIFIED_RECORDS,
  createStripeCheckoutSession,
  formatShuttlePublic,
  isValidEmail,
  isValidImageRef,
  isValidSha256Hex,
  jsonNoStore,
  jsonPublic,
  randomHex,
  readBoundedText,
  serveArenaDemoVideoFromR2,
  sha256Hex,
  verifyStripeWebhookSignature,
  type ArenaEnvLike,
  type ArenaTier,
  type ReservationRow,
  type ShuttleRow,
} from "./worker_arena_catalog.ts";
import {
  handleArenaStripeWebhook,
  sweepArenaShuttlesOnCron,
  sweepExpiredReservationHolds,
} from "./worker_arena_settlement.ts";
import {
  getArenaPolicy,
  isEmailQuarantined,
  logArenaEvent,
  verifyArenaJournalChain,
} from "./worker_arena_ledger.ts";

export { ARENA_API_PREFIX, sweepArenaShuttlesOnCron, verifyStripeWebhookSignature };

async function authorizeAdminSecret(request: Request, env: ArenaEnvLike): Promise<boolean> {
  const secret = env.MEOWACC_INTERNAL_SECRET ?? "";
  if (secret.length < 16 || isPlaceholderSecret(secret)) return false;
  const presented = request.headers.get("x-meowacc-internal-secret")?.trim() ?? extractBearerToken(request) ?? "";
  return presented.length > 0 && constantTimeEqualSecret(presented, secret);
}

async function verifyReservationAccess(request: Request, url: URL, row: ReservationRow): Promise<boolean> {
  const token = extractBearerToken(request) ?? url.searchParams.get("token")?.trim() ?? "";
  if (!token || token.length < 16) return false;
  return constantTimeEqualSecret(await sha256Hex(token), row.status_token_sha256);
}

export async function handleArenaEdgeRequest(
  request: Request,
  url: URL,
  env: ArenaEnvLike
): Promise<Response> {
  const path = url.pathname.slice(ARENA_API_PREFIX.length) || "/";
  const method = request.method.toUpperCase();
  const db = env.DB;
  const nowMs = Date.now();

  if (path === "/media/launch-demo.mp4" && (method === "GET" || method === "HEAD")) {
    return serveArenaDemoVideoFromR2(request, env);
  }

  if (path === "/overview" && (method === "GET" || method === "HEAD")) {
    let shuttles: ReturnType<typeof formatShuttlePublic>[] = [];
    let publicEntries: Array<Record<string, unknown>> = [];
    if (db) {
      await sweepExpiredReservationHolds(db, nowMs).catch(() => 0);
      const [shRes, pubRes] = await Promise.all([
        db.prepare("SELECT * FROM arena_shuttles ORDER BY launch_at_ms ASC LIMIT 12").all<ShuttleRow>(),
        db
          .prepare(
            `SELECT reservation_id, shuttle_id, tier, agent_name, agent_version, image_ref, summary_json, updated_at_ms
             FROM arena_reservations
             WHERE published_public = 1 AND state = 'REPORT_READY'
             ORDER BY updated_at_ms DESC LIMIT 50`
          )
          .all<{
            reservation_id: string;
            shuttle_id: string;
            tier: string;
            agent_name: string;
            agent_version: string;
            image_ref: string;
            summary_json: string | null;
            updated_at_ms: number;
          }>(),
      ]);
      shuttles = (shRes?.results ?? []).map((r) => formatShuttlePublic(r, nowMs));
      publicEntries = (pubRes?.results ?? []).map((e) => ({
        reservation_id: e.reservation_id,
        shuttle_id: e.shuttle_id,
        tier: e.tier,
        agent_name: e.agent_name,
        agent_version: e.agent_version,
        image_ref: e.image_ref,
        summary: e.summary_json ? JSON.parse(e.summary_json) : null,
        published_at_iso: new Date(e.updated_at_ms).toISOString(),
      }));
    }
    return jsonPublic(
      {
        schema: "meowacc.arena.overview/v1",
        catalog_id: "MA-003",
        zero_overdraft_policy: {
          mode: "calendar_shuttle_cash_cleared",
          inaugural_clearance_days: 16,
          steady_state_settlement: "Stripe T+2 business days (Mon cutoff -> Wed payout.paid -> Thu automated GPU launch)",
          max_slots_per_shuttle: 12,
          modal_hard_spend_cap_usd: 150,
          cli_download_url: `${(env.MEOWACC_PUBLIC_ORIGIN ?? "https://meowacc.com").replace(/\/+$/, "")}/arena/meow-arena.mjs`,
        },
        tiers: Object.values(ARENA_TIERS),
        divisions: ARENA_DIVISIONS,
        season_0: SEASON_0_VERIFIED_RECORDS,
        shuttles,
        public_challengers: publicEntries,
      },
      15
    );
  }

  if (path === "/slots" && (method === "GET" || method === "HEAD")) {
    if (!db) return jsonNoStore({ error: "d1_not_configured" }, 503);
    await sweepExpiredReservationHolds(db, nowMs).catch(() => 0);
    const res = await db.prepare("SELECT * FROM arena_shuttles ORDER BY launch_at_ms ASC LIMIT 16").all<ShuttleRow>();
    return jsonPublic(
      {
        schema: "meowacc.arena.slots/v1",
        generated_at_iso: new Date(nowMs).toISOString(),
        tiers: Object.values(ARENA_TIERS),
        shuttles: (res?.results ?? []).map((r) => formatShuttlePublic(r, nowMs)),
      },
      5
    );
  }

  if (path === "/reserve" && method === "POST") {
    if (!db) return jsonNoStore({ error: "d1_not_configured" }, 503);
    const rawText = await readBoundedText(request, MAX_BODY_BYTES);
    if (rawText === null) return jsonNoStore({ error: "payload_too_large" }, 413);
    let body: Record<string, unknown>;
    try {
      body = JSON.parse(rawText) as Record<string, unknown>;
    } catch {
      return jsonNoStore({ error: "invalid_json" }, 400);
    }

    const shuttleId = String(body.shuttle_id ?? "").trim().toUpperCase();
    const tierId = String(body.tier ?? "xray").trim().toLowerCase() as ArenaTier;
    const agentName = String(body.agent_name ?? "").trim();
    const agentVersion = String(body.agent_version ?? "").trim();
    const imageRef = String(body.image_ref ?? "").trim();
    const preflightDigest = String(body.preflight_digest ?? "").trim().toLowerCase();
    const contactEmail = String(body.contact_email ?? "").trim().toLowerCase();
    const orgName = body.org_name ? String(body.org_name).trim().slice(0, 80) : null;
    const baselineRunId = body.baseline_run_id ? String(body.baseline_run_id).trim().slice(0, 64) : null;
    const acceptTerms = body.accept_zero_overdraft_terms !== false;

    if (!/^SHUTTLE-\d{2,4}$/.test(shuttleId)) return jsonNoStore({ error: "invalid_shuttle_id" }, 400);
    const tierSpec = ARENA_TIERS[tierId];
    if (!tierSpec) return jsonNoStore({ error: "invalid_tier" }, 400);
    if (agentName.length < 2 || agentName.length > 64) return jsonNoStore({ error: "invalid_agent_name" }, 400);
    if (agentVersion.length < 1 || agentVersion.length > 32) return jsonNoStore({ error: "invalid_agent_version" }, 400);
    if (!isValidImageRef(imageRef)) return jsonNoStore({ error: "invalid_image_ref" }, 400);
    if (!isValidSha256Hex(preflightDigest)) {
      return jsonNoStore({ error: "preflight_required", detail: "Run `meow-arena check` locally first ($0)." }, 400);
    }
    if (!isValidEmail(contactEmail)) return jsonNoStore({ error: "invalid_contact_email" }, 400);
    if (tierId === "replay" && !baselineRunId) return jsonNoStore({ error: "baseline_run_required" }, 400);
    if (!acceptTerms) return jsonNoStore({ error: "terms_required" }, 400);

    // MEOW96 Breakwater Gates: Global Emergency Stop + 1-Strike Chargeback Quarantine
    const [policy, quarantine] = await Promise.all([
      getArenaPolicy(db),
      isEmailQuarantined(db, contactEmail),
    ]);
    if (policy.global_suspended || !policy.live_checkout_enabled) {
      return jsonNoStore(
        {
          error: "arena_checkout_paused",
          detail: policy.pause_reason || "New shuttle bookings are temporarily paused; active webhooks remain operational.",
        },
        503
      );
    }
    if (quarantine.quarantined) {
      return jsonNoStore(
        {
          error: "account_quarantined",
          detail: "This email is blocked under HEAV3NS 1-strike chargeback protection.",
        },
        403
      );
    }

    // Client-supplied or deterministic Idempotency-Key deduplication (prevents double-click slot burn!)
    const rawIdem =
      request.headers.get("idempotency-key")?.trim() ||
      (typeof body.idempotency_key === "string" ? body.idempotency_key.trim() : "");
    const idempotencyKey =
      rawIdem.length >= 8
        ? rawIdem.slice(0, 128)
        : `auto_${(await sha256Hex(`${shuttleId}|${tierId}|${contactEmail}|${imageRef}|${preflightDigest}`)).slice(0, 32)}`;

    await sweepExpiredReservationHolds(db, nowMs).catch(() => 0);

    const existingIdem = await db
      .prepare("SELECT * FROM arena_reservations WHERE idempotency_key = ?1 LIMIT 1")
      .bind(idempotencyKey)
      .first<ReservationRow>();
    if (existingIdem && existingIdem.state === "RESERVED" && existingIdem.hold_expires_at_ms > nowMs) {
      const origin = (env.MEOWACC_PUBLIC_ORIGIN ?? "https://meowacc.com").replace(/\/+$/, "");
      return jsonNoStore(
        {
          schema: "meowacc.arena.reservation/v1",
          idempotent: true,
          reservation_id: existingIdem.reservation_id,
          shuttle_id: existingIdem.shuttle_id,
          tier: existingIdem.tier,
          amount_usd: Number((existingIdem.amount_cents / 100).toFixed(2)),
          visibility: existingIdem.visibility,
          state: existingIdem.state,
          hold_expires_at_iso: new Date(existingIdem.hold_expires_at_ms).toISOString(),
          detail: "Duplicate request matched existing active slot hold; zero additional slots consumed.",
          status_endpoint: `${origin}/api/arena/v1/reservations/${existingIdem.reservation_id}`,
        },
        200
      );
    }

    const lockRes = await db
      .prepare(
        `UPDATE arena_shuttles
         SET reserved_slots = reserved_slots + 1,
             status = CASE WHEN (reserved_slots + 1 + booked_slots) >= capacity THEN 'full' ELSE status END,
             updated_at_ms = ?1
         WHERE shuttle_id = ?2 AND status = 'open' AND cutoff_at_ms > ?1 AND (reserved_slots + booked_slots) < capacity`
      )
      .bind(nowMs, shuttleId)
      .run();

    if ((lockRes?.meta?.changes ?? 0) === 0) {
      const nextOpen = await db
        .prepare(
          `SELECT * FROM arena_shuttles
           WHERE status = 'open' AND cutoff_at_ms > ?1 AND (reserved_slots + booked_slots) < capacity
           ORDER BY launch_at_ms ASC LIMIT 1`
        )
        .bind(nowMs)
        .first<ShuttleRow>();
      return jsonNoStore(
        {
          error: "shuttle_full_or_closed",
          detail: `${shuttleId} is full or closed. Select the next open calendar shuttle.`,
          next_open_shuttle: nextOpen ? formatShuttlePublic(nextOpen, nowMs) : null,
        },
        409
      );
    }

    const shuttle = await db
      .prepare("SELECT * FROM arena_shuttles WHERE shuttle_id = ?1 LIMIT 1")
      .bind(shuttleId)
      .first<ShuttleRow>();
    if (!shuttle) return jsonNoStore({ error: "shuttle_lookup_failed" }, 500);

    const reservationId = `res_${randomHex(10)}`;
    const statusToken = `arena_tok_${randomHex(24)}`;
    const statusTokenHash = await sha256Hex(statusToken);
    const holdExpiresAtMs = nowMs + HOLD_TTL_MS;

    const checkout = await createStripeCheckoutSession(env, {
      reservationId,
      idempotencyKey,
      shuttle,
      tier: tierSpec,
      agentName,
      agentVersion,
      imageRef,
      contactEmail,
      holdExpiresAtMs,
    });

    if (!checkout.ok) {
      await db
        .prepare(
          `UPDATE arena_shuttles
           SET reserved_slots = CASE WHEN reserved_slots > 0 THEN reserved_slots - 1 ELSE 0 END,
               status = CASE WHEN status = 'full' AND cutoff_at_ms > ?1 THEN 'open' ELSE status END,
               updated_at_ms = ?1
           WHERE shuttle_id = ?2`
        )
        .bind(nowMs, shuttleId)
        .run();
      return jsonNoStore({ error: "checkout_creation_failed", detail: checkout.error }, 502);
    }

    await db
      .prepare(
        `INSERT INTO arena_reservations (
          reservation_id, shuttle_id, tier, amount_cents, visibility,
          agent_name, agent_version, image_ref, preflight_digest, baseline_run_id,
          contact_email, org_name, status_token_sha256, state, hold_expires_at_ms,
          idempotency_key, stripe_session_id, created_at_ms, updated_at_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'RESERVED', ?14, ?15, ?16, ?17, ?17)`
      )
      .bind(
        reservationId,
        shuttleId,
        tierSpec.id,
        tierSpec.amount_cents,
        tierSpec.default_visibility,
        agentName,
        agentVersion,
        imageRef,
        preflightDigest,
        baselineRunId,
        contactEmail,
        orgName,
        statusTokenHash,
        holdExpiresAtMs,
        idempotencyKey,
        checkout.sessionId,
        nowMs
      )
      .run();

    await logArenaEvent(db, "reservation", reservationId, "slot_reserved", { shuttle_id: shuttleId, tier: tierSpec.id, mode: checkout.mode }, nowMs);
    const origin = (env.MEOWACC_PUBLIC_ORIGIN ?? "https://meowacc.com").replace(/\/+$/, "");
    return jsonNoStore(
      {
        schema: "meowacc.arena.reservation/v1",
        reservation_id: reservationId,
        status_token: statusToken,
        token_warning: "Save status_token now — it is hashed at rest and never shown again.",
        shuttle_id: shuttleId,
        tier: tierSpec.id,
        amount_usd: tierSpec.price_usd,
        visibility: tierSpec.default_visibility,
        state: "RESERVED",
        checkout_mode: checkout.mode,
        checkout_url: checkout.checkoutUrl,
        hold_expires_at_iso: new Date(holdExpiresAtMs).toISOString(),
        settlement_target_at_iso: new Date(Number(shuttle.settlement_target_at_ms)).toISOString(),
        launch_at_iso: new Date(Number(shuttle.launch_at_ms)).toISOString(),
        cli_status_cmd: `node meow-arena.mjs status ${reservationId} --token ${statusToken} --api ${origin}`,
        cli_pull_cmd: `node meow-arena.mjs pull ${reservationId} --token ${statusToken} --api ${origin}`,
      },
      201
    );
  }

  if (path === "/webhooks/stripe" && method === "POST") {
    return handleArenaStripeWebhook(request, env);
  }

  const resMatch = path.match(/^\/reservations\/(res_[a-f0-9]+)(\/report|\/publish)?$/);
  if (resMatch) {
    if (!db) return jsonNoStore({ error: "d1_not_configured" }, 503);
    const reservationId = resMatch[1];
    const subAction = resMatch[2] ?? "";
    const row = await db
      .prepare("SELECT * FROM arena_reservations WHERE reservation_id = ?1 LIMIT 1")
      .bind(reservationId)
      .first<ReservationRow>();
    if (!row) return jsonNoStore({ error: "reservation_not_found" }, 404);
    if (!(await verifyReservationAccess(request, url, row))) {
      return jsonNoStore({ error: "unauthorized_status_token" }, 401);
    }

    if (subAction === "" && method === "GET") {
      const shuttle = await db
        .prepare("SELECT * FROM arena_shuttles WHERE shuttle_id = ?1 LIMIT 1")
        .bind(row.shuttle_id)
        .first<ShuttleRow>();
      return jsonNoStore({
        schema: "meowacc.arena.reservation_status/v1",
        reservation_id: row.reservation_id,
        shuttle_id: row.shuttle_id,
        tier: row.tier,
        amount_usd: Number((row.amount_cents / 100).toFixed(2)),
        visibility: row.visibility,
        published_public: Boolean(row.published_public),
        agent_name: row.agent_name,
        agent_version: row.agent_version,
        image_ref: row.image_ref,
        preflight_digest: row.preflight_digest,
        baseline_run_id: row.baseline_run_id,
        state: row.state,
        settlement_cleared: row.state === "CLEARED_FOR_LAUNCH" || row.state === "RUNNING" || row.state === "REPORT_READY",
        report_ready: row.state === "REPORT_READY" && Boolean(row.report_r2_key),
        hold_expires_at_iso: new Date(row.hold_expires_at_ms).toISOString(),
        shuttle: shuttle ? formatShuttlePublic(shuttle, nowMs) : null,
        summary: row.summary_json ? JSON.parse(row.summary_json) : null,
        created_at_iso: new Date(row.created_at_ms).toISOString(),
        updated_at_iso: new Date(row.updated_at_ms).toISOString(),
      });
    }

    if (subAction === "/report" && method === "GET") {
      if (row.state !== "REPORT_READY" || !row.report_r2_key) {
        return jsonNoStore({ error: "report_not_ready", state: row.state, shuttle_id: row.shuttle_id }, 409);
      }
      if (!env.ARTIFACTS) return jsonNoStore({ error: "r2_not_configured" }, 503);
      const obj = (await env.ARTIFACTS.get(row.report_r2_key)) as { arrayBuffer?: () => Promise<ArrayBuffer> } | null;
      if (!obj || typeof obj.arrayBuffer !== "function") return jsonNoStore({ error: "report_artifact_missing" }, 404);
      const raw = await obj.arrayBuffer();
      return new Response(raw, {
        status: 200,
        headers: {
          "content-type": "application/json; charset=utf-8",
          "cache-control": "no-store",
          "content-disposition": `attachment; filename="${row.reservation_id}-report.json"`,
          "x-meowacc-schema": "meowacc.arena.report/v1",
        },
      });
    }

    if (subAction === "/publish" && method === "POST") {
      if (row.state !== "REPORT_READY") return jsonNoStore({ error: "cannot_publish_before_completion", state: row.state }, 409);
      await db
        .prepare("UPDATE arena_reservations SET published_public = 1, visibility = 'public', updated_at_ms = ?1 WHERE reservation_id = ?2")
        .bind(nowMs, row.reservation_id)
        .run();
      await logArenaEvent(db, "reservation", row.reservation_id, "published_to_public_arena", { shuttle_id: row.shuttle_id }, nowMs);
      return jsonNoStore({ reservation_id: row.reservation_id, published_public: true, visibility: "public" });
    }
  }

  if (path.startsWith("/admin/")) {
    if (!db) return jsonNoStore({ error: "d1_not_configured" }, 503);
    if (!(await authorizeAdminSecret(request, env))) return jsonNoStore({ error: "unauthorized_internal_secret" }, 401);

    if (path === "/admin/dispatch-manifest" && method === "GET") {
      const shuttleId = url.searchParams.get("shuttle_id")?.trim().toUpperCase() ?? "";
      if (!shuttleId) return jsonNoStore({ error: "shuttle_id_required" }, 400);
      const shuttle = await db
        .prepare("SELECT * FROM arena_shuttles WHERE shuttle_id = ?1 LIMIT 1")
        .bind(shuttleId)
        .first<ShuttleRow>();
      if (!shuttle) return jsonNoStore({ error: "shuttle_not_found" }, 404);
      const cleared = await db
        .prepare(
          `SELECT reservation_id, tier, agent_name, agent_version, image_ref, preflight_digest, baseline_run_id, visibility, net_settled_cents
           FROM arena_reservations WHERE shuttle_id = ?1 AND state = 'CLEARED_FOR_LAUNCH' ORDER BY created_at_ms ASC`
        )
        .bind(shuttleId)
        .all<Record<string, unknown>>();
      const jobs = cleared?.results ?? [];
      const minCash = Math.min(Number(shuttle.max_gpu_spend_cap_cents), Math.max(1, jobs.length) * 1500) * 2;
      const zeroOverdraftOk = jobs.length > 0 && Number(shuttle.settled_cash_cents) >= minCash;
      return jsonNoStore({
        schema: "meowacc.arena.dispatch_manifest/v1",
        shuttle: formatShuttlePublic(shuttle, nowMs),
        zero_overdraft_gate_passed: zeroOverdraftOk,
        settled_cash_usd: Number((Number(shuttle.settled_cash_cents) / 100).toFixed(2)),
        max_gpu_spend_cap_usd: Number((Number(shuttle.max_gpu_spend_cap_cents) / 100).toFixed(2)),
        cleared_jobs: zeroOverdraftOk ? jobs : [],
      });
    }

    if (path === "/admin/shuttles" && method === "POST") {
      const rawText = await readBoundedText(request, MAX_BODY_BYTES);
      if (!rawText) return jsonNoStore({ error: "invalid_body" }, 400);
      const body = JSON.parse(rawText) as Record<string, unknown>;
      const shuttleId = String(body.shuttle_id ?? "").trim().toUpperCase();
      if (!/^SHUTTLE-\d{2,4}$/.test(shuttleId)) return jsonNoStore({ error: "invalid_shuttle_id" }, 400);
      if (body.action === "pause" || body.action === "reopen") {
        const nextStatus = body.action === "pause" ? "paused" : "open";
        await db
          .prepare("UPDATE arena_shuttles SET status = ?1, updated_at_ms = ?2 WHERE shuttle_id = ?3")
          .bind(nextStatus, nowMs, shuttleId)
          .run();
        return jsonNoStore({ shuttle_id: shuttleId, status: nextStatus });
      }
      const capacity = Math.min(48, Math.max(1, Number(body.capacity ?? 12)));
      const capCents = Math.max(5000, Number(body.max_gpu_spend_cap_cents ?? 15000));
      const cutoffMs = Number(body.cutoff_at_ms);
      const settleMs = Number(body.settlement_target_at_ms);
      const launchMs = Number(body.launch_at_ms);
      if (!Number.isFinite(cutoffMs) || !Number.isFinite(settleMs) || !Number.isFinite(launchMs) || launchMs <= cutoffMs) {
        return jsonNoStore({ error: "invalid_schedule_timestamps" }, 400);
      }
      await db
        .prepare(
          `INSERT INTO arena_shuttles (
            shuttle_id, season_id, title, cadence_kind, capacity, max_gpu_spend_cap_cents,
            cutoff_at_ms, settlement_target_at_ms, launch_at_ms, status, created_at_ms, updated_at_ms
          ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'open', ?10, ?10)`
        )
        .bind(
          shuttleId,
          String(body.season_id ?? "season-0"),
          String(body.title ?? `Blackwell Verification Shuttle ${shuttleId}`),
          body.cadence_kind === "inaugural_14d_hold" ? "inaugural_14d_hold" : "weekly_t2_thursday",
          capacity,
          capCents,
          cutoffMs,
          settleMs,
          launchMs,
          nowMs
        )
        .run();
      return jsonNoStore({ created: true, shuttle_id: shuttleId, capacity }, 201);
    }

    if (path === "/admin/ledger/verify" && method === "GET") {
      const verification = await verifyArenaJournalChain(db);
      return jsonNoStore({ schema: "meowacc.arena.ledger_verify/v1", ...verification });
    }

    if (path === "/admin/incidents" && method === "GET") {
      const [inc, unm] = await Promise.all([
        db.prepare("SELECT * FROM arena_payment_incidents ORDER BY created_at_ms DESC LIMIT 50").all(),
        db.prepare("SELECT * FROM arena_unmatched_payments ORDER BY observed_at_ms DESC LIMIT 50").all(),
      ]);
      return jsonNoStore({
        schema: "meowacc.arena.incidents/v1",
        incidents: inc?.results ?? [],
        unmatched_payments: unm?.results ?? [],
      });
    }

    if (path === "/admin/policy" && method === "POST") {
      const rawText = await readBoundedText(request, MAX_BODY_BYTES);
      if (!rawText) return jsonNoStore({ error: "invalid_body" }, 400);
      const body = JSON.parse(rawText) as { live_checkout_enabled?: boolean; global_suspended?: boolean; pause_reason?: string | null };
      const liveEnabled = body.live_checkout_enabled === false ? 0 : 1;
      const suspended = body.global_suspended === true ? 1 : 0;
      const reason = body.pause_reason ? String(body.pause_reason).slice(0, 200) : null;
      await db
        .prepare(
          `INSERT INTO arena_policy (policy_id, live_checkout_enabled, global_suspended, pause_reason, updated_at_ms)
           VALUES ('primary', ?1, ?2, ?3, ?4)
           ON CONFLICT(policy_id) DO UPDATE SET
             live_checkout_enabled = excluded.live_checkout_enabled,
             global_suspended = excluded.global_suspended,
             pause_reason = excluded.pause_reason,
             updated_at_ms = excluded.updated_at_ms`
        )
        .bind(liveEnabled, suspended, reason, nowMs)
        .run();
      return jsonNoStore({
        policy_id: "primary",
        live_checkout_enabled: Boolean(liveEnabled),
        global_suspended: Boolean(suspended),
        pause_reason: reason,
      });
    }

    if (path === "/admin/complete" && method === "POST") {
      const rawText = await readBoundedText(request, MAX_REPORT_BYTES);
      if (!rawText) return jsonNoStore({ error: "payload_too_large" }, 413);
      const body = JSON.parse(rawText) as {
        reservation_id?: string;
        summary?: Record<string, unknown>;
        report?: Record<string, unknown>;
      };
      if (!body.reservation_id || !body.report) return jsonNoStore({ error: "reservation_id_and_report_required" }, 400);
      const existing = await db
        .prepare("SELECT reservation_id, shuttle_id, visibility FROM arena_reservations WHERE reservation_id = ?1 LIMIT 1")
        .bind(body.reservation_id)
        .first<{ reservation_id: string; shuttle_id: string; visibility: string }>();
      if (!existing) return jsonNoStore({ error: "reservation_not_found" }, 404);
      const r2Key = `arena/reports/${existing.shuttle_id}/${existing.reservation_id}.json`;
      if (env.ARTIFACTS && typeof env.ARTIFACTS.put === "function") {
        await env.ARTIFACTS.put(r2Key, JSON.stringify(body.report, null, 2), {
          httpMetadata: { contentType: "application/json; charset=utf-8" },
        });
      }
      const autoPublic = existing.visibility === "public" ? 1 : 0;
      await db
        .prepare(
          `UPDATE arena_reservations
           SET state = 'REPORT_READY',
               report_r2_key = ?1,
               summary_json = ?2,
               published_public = CASE WHEN ?3 = 1 THEN 1 ELSE published_public END,
               updated_at_ms = ?4
           WHERE reservation_id = ?5`
        )
        .bind(r2Key, JSON.stringify(body.summary ?? {}), autoPublic, nowMs, existing.reservation_id)
        .run();
      await logArenaEvent(db, "reservation", existing.reservation_id, "report_ready", { r2_key: r2Key }, nowMs);
      return jsonNoStore({ reservation_id: existing.reservation_id, state: "REPORT_READY", report_r2_key: r2Key });
    }
  }

  return jsonNoStore({ error: "arena_route_not_found", path }, 404);
}
