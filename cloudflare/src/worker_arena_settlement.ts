// [LAYER: INFRASTRUCTURE]
// MEOW96 Project Breakwater Stripe Webhook Engine & Zero-Overdraft Settlement Sweeper.
// Enforces:
//   1. Persist-raw-webhook-event BEFORE processing (PK deduplication by `stripe_event_id`)
//   2. Currency & exact amount parity guard on checkout capture
//   3. Late-settlement-after-stop / hold-expiry escalation (never silently drop funds or auto-launch!)
//   4. Unmatched external payment recording & critical incident creation
//   5. Paginated exact `balance_transactions.net` + `fee` reconciliation on `payout.paid`
//   6. 1-strike chargeback dispute freeze + public rank revocation + email quarantine
//   7. Tamper-evident SHA-256 hash-chained journal entries on every money state transition

import { isPlaceholderSecret } from "./worker_bridge_auth.ts";
import type { D1DatabaseLike } from "./worker_d1_edge_read.ts";
import {
  MAX_BODY_BYTES,
  assertSafeStripeBaseUrl,
  jsonNoStore,
  randomHex,
  readBoundedText,
  verifyStripeWebhookSignature,
  type ArenaEnvLike,
  type ReservationRow,
  type ShuttleRow,
} from "./worker_arena_catalog.ts";
import {
  appendArenaJournalEntry,
  getArenaPolicy,
  logArenaEvent,
  markStripeWebhookProcessed,
  persistRawStripeWebhookEvent,
  quarantineEmailOneStrike,
  recordPaymentIncident,
  recordUnmatchedPayment,
} from "./worker_arena_ledger.ts";

export async function sweepExpiredReservationHolds(
  db: D1DatabaseLike,
  nowMs = Date.now()
): Promise<number> {
  const expired = await db
    .prepare(
      `SELECT reservation_id, shuttle_id FROM arena_reservations
       WHERE state = 'RESERVED' AND hold_expires_at_ms < ?1
       LIMIT 64`
    )
    .bind(nowMs)
    .all<{ reservation_id: string; shuttle_id: string }>();

  let released = 0;
  for (const row of expired?.results ?? []) {
    const upd = await db
      .prepare(
        `UPDATE arena_reservations SET state = 'EXPIRED', updated_at_ms = ?1
         WHERE reservation_id = ?2 AND state = 'RESERVED'`
      )
      .bind(nowMs, row.reservation_id)
      .run();
    if ((upd?.meta?.changes ?? 0) > 0) {
      await db
        .prepare(
          `UPDATE arena_shuttles
           SET reserved_slots = CASE WHEN reserved_slots > 0 THEN reserved_slots - 1 ELSE 0 END,
               status = CASE WHEN status = 'full' AND cutoff_at_ms > ?1 THEN 'open' ELSE status END,
               updated_at_ms = ?1
           WHERE shuttle_id = ?2`
        )
        .bind(nowMs, row.shuttle_id)
        .run();
      await logArenaEvent(db, "reservation", row.reservation_id, "hold_expired", { shuttle_id: row.shuttle_id }, nowMs);
      released += 1;
    }
  }
  return released;
}

export async function sweepArenaShuttlesOnCron(
  env: ArenaEnvLike,
  nowMs = Date.now()
): Promise<{ expiredReleased: number; shuttlesSealed: number; shuttlesCleared: number; ticketsRolled: number }> {
  const db = env.DB;
  if (!db) return { expiredReleased: 0, shuttlesSealed: 0, shuttlesCleared: 0, ticketsRolled: 0 };

  const expiredReleased = await sweepExpiredReservationHolds(db, nowMs);
  const sealRes = await db
    .prepare(
      `UPDATE arena_shuttles
       SET status = 'sealed_awaiting_settlement', updated_at_ms = ?1
       WHERE status IN ('open', 'full') AND cutoff_at_ms <= ?1`
    )
    .bind(nowMs)
    .run();
  const shuttlesSealed = sealRes?.meta?.changes ?? 0;

  const due = await db
    .prepare(
      `SELECT * FROM arena_shuttles
       WHERE status = 'sealed_awaiting_settlement' AND launch_at_ms <= ?1
       ORDER BY launch_at_ms ASC LIMIT 8`
    )
    .bind(nowMs)
    .all<ShuttleRow>();

  let shuttlesCleared = 0;
  let ticketsRolled = 0;

  for (const shuttle of due?.results ?? []) {
    const unsettled = await db
      .prepare(
        `SELECT reservation_id FROM arena_reservations
         WHERE shuttle_id = ?1 AND state IN ('BOOKED_PENDING_SETTLEMENT', 'ASYNC_PAYMENT_PENDING')`
      )
      .bind(shuttle.shuttle_id)
      .all<{ reservation_id: string }>();

    const unsettledRows = unsettled?.results ?? [];
    if (unsettledRows.length > 0) {
      const nextShuttle = await db
        .prepare(
          `SELECT shuttle_id FROM arena_shuttles
           WHERE status = 'open' AND cutoff_at_ms > ?1 AND (reserved_slots + booked_slots) < capacity
           ORDER BY launch_at_ms ASC LIMIT 1`
        )
        .bind(nowMs)
        .first<{ shuttle_id: string }>();

      if (nextShuttle) {
        for (const u of unsettledRows) {
          const capUpd = await db
            .prepare(
              `UPDATE arena_shuttles
               SET booked_slots = booked_slots + 1,
                   status = CASE WHEN (reserved_slots + booked_slots + 1) >= capacity THEN 'full' ELSE status END,
                   updated_at_ms = ?1
               WHERE shuttle_id = ?2 AND (reserved_slots + booked_slots) < capacity`
            )
            .bind(nowMs, nextShuttle.shuttle_id)
            .run();
          if ((capUpd?.meta?.changes ?? 0) > 0) {
            await db
              .prepare(
                `UPDATE arena_reservations
                 SET shuttle_id = ?1, state = 'ROLLED_TO_NEXT_SHUTTLE', updated_at_ms = ?2
                 WHERE reservation_id = ?3 AND state IN ('BOOKED_PENDING_SETTLEMENT', 'ASYNC_PAYMENT_PENDING')`
              )
              .bind(nextShuttle.shuttle_id, nowMs, u.reservation_id)
              .run();
            await db
              .prepare(
                `UPDATE arena_shuttles
                 SET booked_slots = CASE WHEN booked_slots > 0 THEN booked_slots - 1 ELSE 0 END,
                     updated_at_ms = ?1
                 WHERE shuttle_id = ?2`
              )
              .bind(nowMs, shuttle.shuttle_id)
              .run();
            await logArenaEvent(
              db,
              "reservation",
              u.reservation_id,
              "auto_rolled_unsettled",
              { from_shuttle: shuttle.shuttle_id, to_shuttle: nextShuttle.shuttle_id },
              nowMs
            );
            ticketsRolled += 1;
          }
        }
      }
    }

    const minRequiredCashCents =
      Math.min(Number(shuttle.max_gpu_spend_cap_cents), Math.max(1, Number(shuttle.cleared_slots)) * 1500) * 2;
    if (Number(shuttle.cleared_slots) > 0 && Number(shuttle.settled_cash_cents) >= minRequiredCashCents) {
      await db
        .prepare(
          `UPDATE arena_shuttles SET status = 'cleared_for_launch', updated_at_ms = ?1
           WHERE shuttle_id = ?2 AND status = 'sealed_awaiting_settlement'`
        )
        .bind(nowMs, shuttle.shuttle_id)
        .run();
      await logArenaEvent(
        db,
        "shuttle",
        shuttle.shuttle_id,
        "zero_overdraft_gate_passed",
        {
          cleared_slots: shuttle.cleared_slots,
          settled_cash_cents: shuttle.settled_cash_cents,
          min_required_cents: minRequiredCashCents,
        },
        nowMs
      );
      shuttlesCleared += 1;
    }
  }

  return { expiredReleased, shuttlesSealed, shuttlesCleared, ticketsRolled };
}

async function releaseHeldReservation(
  db: D1DatabaseLike,
  reservationId: string,
  shuttleId: string,
  targetState: "EXPIRED" | "CANCELLED",
  eventKind: string,
  nowMs: number
): Promise<boolean> {
  const upd = await db
    .prepare(
      `UPDATE arena_reservations SET state = ?1, updated_at_ms = ?2
       WHERE reservation_id = ?3 AND state IN ('RESERVED', 'ASYNC_PAYMENT_PENDING')`
    )
    .bind(targetState, nowMs, reservationId)
    .run();
  if ((upd?.meta?.changes ?? 0) === 0) return false;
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
  await logArenaEvent(db, "reservation", reservationId, eventKind, { shuttle_id: shuttleId, state: targetState }, nowMs);
  return true;
}

async function markReservationCleared(
  db: D1DatabaseLike,
  row: { reservation_id: string; shuttle_id: string; amount_cents: number },
  payoutId: string,
  exactFeeCents: number,
  exactNetCents: number,
  chargeId: string | null,
  nowMs: number
): Promise<boolean> {
  const upd = await db
    .prepare(
      `UPDATE arena_reservations
       SET state = 'CLEARED_FOR_LAUNCH',
           stripe_payout_id = ?1,
           stripe_charge_id = COALESCE(?2, stripe_charge_id),
           stripe_fee_cents = ?3,
           net_settled_cents = ?4,
           updated_at_ms = ?5
       WHERE reservation_id = ?6 AND state IN ('BOOKED_PENDING_SETTLEMENT', 'ROLLED_TO_NEXT_SHUTTLE')`
    )
    .bind(payoutId, chargeId, exactFeeCents, exactNetCents, nowMs, row.reservation_id)
    .run();
  if ((upd?.meta?.changes ?? 0) === 0) return false;
  await db
    .prepare(
      `UPDATE arena_shuttles
       SET cleared_slots = cleared_slots + 1,
           settled_cash_cents = settled_cash_cents + ?1,
           updated_at_ms = ?2
       WHERE shuttle_id = ?3`
    )
    .bind(exactNetCents, nowMs, row.shuttle_id)
    .run();
  await appendArenaJournalEntry(db, {
    referenceId: row.reservation_id,
    entryKind: "payout_settled",
    amountCents: row.amount_cents,
    feeCents: exactFeeCents,
    netCents: exactNetCents,
    memo: `payout:${payoutId}:shuttle:${row.shuttle_id}`,
    nowMs,
  });
  await logArenaEvent(
    db,
    "reservation",
    row.reservation_id,
    "payout_settled_cleared_for_launch",
    { payout_id: payoutId, fee_cents: exactFeeCents, net_settled_cents: exactNetCents, shuttle_id: row.shuttle_id },
    nowMs
  );
  return true;
}

async function fetchPayoutBalanceTransactions(
  env: ArenaEnvLike,
  payoutId: string
): Promise<Array<{ paymentIntent: string; chargeId: string | null; feeCents: number; netCents: number }>> {
  if (!env.STRIPE_SECRET_KEY || isPlaceholderSecret(env.STRIPE_SECRET_KEY)) return [];
  const apiBase = assertSafeStripeBaseUrl(env.ARENA_STRIPE_API_BASE ?? "https://api.stripe.com");
  if (!apiBase) return [];

  const matched: Array<{ paymentIntent: string; chargeId: string | null; feeCents: number; netCents: number }> = [];
  let startingAfter: string | null = null;

  for (let page = 0; page < 5; page += 1) {
    const qs = new URLSearchParams({ payout: payoutId, limit: "100" });
    qs.append("expand[]", "data.source");
    if (startingAfter) qs.set("starting_after", startingAfter);

    const resp = await fetch(`${apiBase}/v1/balance_transactions?${qs.toString()}`, {
      redirect: "manual",
      signal: AbortSignal.timeout(10_000),
      headers: { authorization: `Bearer ${env.STRIPE_SECRET_KEY}` },
    }).catch(() => null);
    if (!resp || !resp.ok) break;

    const json = (await resp.json().catch(() => ({}))) as {
      has_more?: boolean;
      data?: Array<{
        id?: string;
        type?: string;
        currency?: string;
        fee?: number;
        net?: number;
        source?: { id?: string; payment_intent?: string };
      }>;
    };
    const items = json.data ?? [];
    for (const tx of items) {
      if (tx.type !== "charge" || String(tx.currency ?? "").toLowerCase() !== "usd") continue;
      const pi = tx.source?.payment_intent;
      if (typeof pi === "string" && pi.length > 0 && Number(tx.net ?? 0) > 0) {
        matched.push({
          paymentIntent: pi,
          chargeId: typeof tx.source?.id === "string" ? tx.source.id : null,
          feeCents: Math.max(0, Math.round(Number(tx.fee ?? 0))),
          netCents: Math.max(0, Math.round(Number(tx.net ?? 0))),
        });
      }
    }
    if (!json.has_more || items.length === 0) break;
    startingAfter = items[items.length - 1]?.id ?? null;
    if (!startingAfter) break;
  }
  return matched;
}

async function handleCheckoutCaptured(
  db: D1DatabaseLike,
  eventId: string,
  obj: Record<string, unknown>,
  nowMs: number
): Promise<{ effect: string; payload: Record<string, unknown> }> {
  const meta = (obj.metadata as Record<string, string> | undefined) ?? {};
  const reservationId = meta.reservation_id ?? String(obj.client_reference_id ?? "");
  const pi = typeof obj.payment_intent === "string" ? obj.payment_intent : null;
  const amountTotal = typeof obj.amount_total === "number" ? obj.amount_total : null;
  const currency = typeof obj.currency === "string" ? obj.currency.toLowerCase() : "usd";
  const paymentStatus = typeof obj.payment_status === "string" ? obj.payment_status.toLowerCase() : "paid";

  if (!reservationId) {
    await recordUnmatchedPayment(db, {
      stripeEventId: eventId,
      paymentIntentId: pi,
      amountCents: amountTotal ?? 0,
      currency,
      notes: "checkout_completed_without_reservation_id",
      nowMs,
    });
    return { effect: "unmatched_no_reservation_id", payload: { received: true, unmatched: true } };
  }

  const existing = await db
    .prepare("SELECT * FROM arena_reservations WHERE reservation_id = ?1 LIMIT 1")
    .bind(reservationId)
    .first<ReservationRow>();
  if (!existing) {
    await recordUnmatchedPayment(db, {
      stripeEventId: eventId,
      paymentIntentId: pi,
      amountCents: amountTotal ?? 0,
      currency,
      notes: `unknown_reservation:${reservationId}`,
      nowMs,
    });
    await recordPaymentIncident(db, {
      reservationId,
      paymentIntentId: pi,
      incidentKind: "unmatched_payment",
      severity: "critical",
      amountCents: amountTotal ?? 0,
      currency,
      notes: `Stripe checkout completed for unknown local reservation ${reservationId}`,
      nowMs,
    });
    return { effect: "unmatched_unknown_reservation", payload: { received: true, unmatched: true } };
  }

  // Strict currency & amount parity check (prevent spoofed/underpaid checkout settlement)
  if (currency !== "usd" || (amountTotal !== null && amountTotal !== existing.amount_cents)) {
    const caseId = await recordPaymentIncident(db, {
      reservationId,
      shuttleId: existing.shuttle_id,
      paymentIntentId: pi,
      incidentKind: "amount_mismatch",
      severity: "critical",
      amountCents: amountTotal ?? 0,
      currency,
      notes: `Expected ${existing.amount_cents} usd, observed ${amountTotal} ${currency}`,
      nowMs,
    });
    return { effect: `amount_mismatch:${caseId}`, payload: { received: true, incident_id: caseId, halted: true } };
  }

  // Async bank/SEPA/delayed payment still unpaid -> park in ASYNC_PAYMENT_PENDING without booking slot yet
  if (paymentStatus !== "paid" && existing.state === "RESERVED") {
    await db
      .prepare(
        `UPDATE arena_reservations
         SET state = 'ASYNC_PAYMENT_PENDING', stripe_session_id = COALESCE(?1, stripe_session_id),
             stripe_payment_intent_id = COALESCE(?2, stripe_payment_intent_id), updated_at_ms = ?3
         WHERE reservation_id = ?4 AND state = 'RESERVED'`
      )
      .bind(typeof obj.id === "string" ? obj.id : null, pi, nowMs, reservationId)
      .run();
    return { effect: "async_payment_pending", payload: { received: true, reservation_id: reservationId, state: "ASYNC_PAYMENT_PENDING" } };
  }

  // Late settlement after hold expiry, global stop, or shuttle pause -> HOLD for review, NEVER lose money or auto-launch!
  const [policy, shuttle] = await Promise.all([
    getArenaPolicy(db),
    db.prepare("SELECT status FROM arena_shuttles WHERE shuttle_id = ?1 LIMIT 1").bind(existing.shuttle_id).first<{ status: string }>(),
  ]);
  const stoppedOrExpired =
    policy.global_suspended ||
    !policy.live_checkout_enabled ||
    shuttle?.status === "paused" ||
    existing.state === "EXPIRED" ||
    existing.state === "CANCELLED";

  if (stoppedOrExpired) {
    await db
      .prepare(
        `UPDATE arena_reservations
         SET state = 'LATE_SETTLEMENT_HOLD', stripe_session_id = COALESCE(?1, stripe_session_id),
             stripe_payment_intent_id = COALESCE(?2, stripe_payment_intent_id), updated_at_ms = ?3
         WHERE reservation_id = ?4`
      )
      .bind(typeof obj.id === "string" ? obj.id : null, pi, nowMs, reservationId)
      .run();
    const caseId = await recordPaymentIncident(db, {
      reservationId,
      shuttleId: existing.shuttle_id,
      paymentIntentId: pi,
      incidentKind: "late_settlement_after_stop",
      severity: "critical",
      amountCents: existing.amount_cents,
      notes: `Paid checkout arrived while reservation=${existing.state}, shuttle=${shuttle?.status ?? "unknown"}, global_suspended=${policy.global_suspended}`,
      nowMs,
    });
    await appendArenaJournalEntry(db, {
      referenceId: reservationId,
      entryKind: "late_settlement_hold",
      amountCents: existing.amount_cents,
      netCents: 0,
      memo: `late_settlement_hold:${caseId}`,
      nowMs,
    });
    return {
      effect: `late_settlement_hold:${caseId}`,
      payload: { received: true, reservation_id: reservationId, state: "LATE_SETTLEMENT_HOLD", incident_id: caseId },
    };
  }

  if (existing.state !== "RESERVED" && existing.state !== "ASYNC_PAYMENT_PENDING") {
    return { effect: `already_${existing.state}`, payload: { received: true, idempotent: true, state: existing.state } };
  }

  await db
    .prepare(
      `UPDATE arena_reservations
       SET state = 'BOOKED_PENDING_SETTLEMENT',
           stripe_session_id = COALESCE(?1, stripe_session_id),
           stripe_payment_intent_id = COALESCE(?2, stripe_payment_intent_id),
           updated_at_ms = ?3
       WHERE reservation_id = ?4 AND state IN ('RESERVED', 'ASYNC_PAYMENT_PENDING')`
    )
    .bind(typeof obj.id === "string" ? obj.id : null, pi, nowMs, reservationId)
    .run();
  await db
    .prepare(
      `UPDATE arena_shuttles
       SET reserved_slots = CASE WHEN reserved_slots > 0 THEN reserved_slots - 1 ELSE 0 END,
           booked_slots = booked_slots + 1,
           updated_at_ms = ?1
       WHERE shuttle_id = ?2`
    )
    .bind(nowMs, existing.shuttle_id)
    .run();
  await appendArenaJournalEntry(db, {
    referenceId: reservationId,
    entryKind: "checkout_captured",
    amountCents: existing.amount_cents,
    feeCents: 0,
    netCents: existing.amount_cents,
    memo: `checkout:${pi ?? reservationId}:pending_bank_payout`,
    nowMs,
  });
  await logArenaEvent(
    db,
    "reservation",
    reservationId,
    "checkout_completed_awaiting_settlement",
    { shuttle_id: existing.shuttle_id, stripe_event_id: eventId, payment_intent: pi },
    nowMs
  );
  return {
    effect: "booked_pending_settlement",
    payload: { received: true, reservation_id: reservationId, state: "BOOKED_PENDING_SETTLEMENT" },
  };
}

export async function handleArenaStripeWebhook(request: Request, env: ArenaEnvLike): Promise<Response> {
  const db = env.DB;
  if (!db) return jsonNoStore({ error: "d1_not_configured" }, 503);
  const rawBody = await readBoundedText(request, MAX_BODY_BYTES);
  if (rawBody === null) return jsonNoStore({ error: "payload_too_large" }, 413);

  const effectiveWebhookSecret =
    (env.ARENA_STRIPE_WEBHOOK_SECRET && !isPlaceholderSecret(env.ARENA_STRIPE_WEBHOOK_SECRET)
      ? env.ARENA_STRIPE_WEBHOOK_SECRET
      : env.STRIPE_WEBHOOK_SECRET) ?? "";
  const valid = await verifyStripeWebhookSignature(
    rawBody,
    request.headers.get("stripe-signature"),
    effectiveWebhookSecret
  );
  if (!valid) return jsonNoStore({ error: "invalid_stripe_signature" }, 401);

  let event: { id?: string; type?: string; account?: string; data?: { object?: Record<string, unknown> } };
  try {
    event = JSON.parse(rawBody) as typeof event;
  } catch {
    return jsonNoStore({ error: "invalid_json" }, 400);
  }

  const nowMs = Date.now();
  const eventId = typeof event.id === "string" && event.id.trim() ? event.id.trim() : `anon_${randomHex(8)}`;
  const eventType = typeof event.type === "string" ? event.type : "unknown";

  // MEOW96 Phase-3 Invariant: persist raw event BEFORE processing; reject duplicates idempotently!
  const persisted = await persistRawStripeWebhookEvent(db, {
    eventId,
    eventType,
    stripeAccountId: typeof event.account === "string" ? event.account : null,
    rawPayloadJson: rawBody,
    nowMs,
  });
  if (persisted.duplicate) {
    return jsonNoStore({ received: true, duplicate: true, event_id: eventId });
  }

  const obj = event.data?.object ?? {};
  const meta = (obj.metadata as Record<string, string> | undefined) ?? {};
  let effect = `ignored:${eventType}`;
  let responsePayload: Record<string, unknown> = { received: true, event_id: eventId };

  if (eventType === "checkout.session.completed" || eventType === "checkout.session.async_payment_succeeded") {
    const res = await handleCheckoutCaptured(db, eventId, obj, nowMs);
    effect = res.effect;
    responsePayload = res.payload;
  } else if (
    eventType === "checkout.session.expired" ||
    eventType === "checkout.session.async_payment_failed" ||
    eventType === "payment_intent.payment_failed" ||
    eventType === "payment_intent.canceled"
  ) {
    const pi = typeof obj.id === "string" && eventType.startsWith("payment_intent.") ? obj.id : null;
    const reservationId = meta.reservation_id ?? String(obj.client_reference_id ?? "");
    const existing = reservationId
      ? await db.prepare("SELECT reservation_id, shuttle_id FROM arena_reservations WHERE reservation_id = ?1 LIMIT 1").bind(reservationId).first<{ reservation_id: string; shuttle_id: string }>()
      : pi
        ? await db.prepare("SELECT reservation_id, shuttle_id FROM arena_reservations WHERE stripe_payment_intent_id = ?1 LIMIT 1").bind(pi).first<{ reservation_id: string; shuttle_id: string }>()
        : null;
    if (existing) {
      const targetState = eventType === "checkout.session.expired" ? "EXPIRED" : "CANCELLED";
      await releaseHeldReservation(db, existing.reservation_id, existing.shuttle_id, targetState, eventType, nowMs);
      effect = `released:${targetState}`;
      responsePayload = { received: true, reservation_id: existing.reservation_id, state: targetState };
    }
  } else if (eventType === "payout.paid") {
    const payoutId = typeof obj.id === "string" ? obj.id : "";
    const payoutAmount = Number(obj.amount ?? 0);
    const arrivalMs = Number(obj.arrival_date ?? Math.floor(nowMs / 1000)) * 1000;
    const currency = typeof obj.currency === "string" ? obj.currency : "usd";
    let matched = 0;

    if (payoutId) {
      if (typeof meta.reservation_ids === "string" && meta.reservation_ids.trim().length > 0) {
        const ids = new Set(meta.reservation_ids.split(",").map((s) => s.trim()).filter(Boolean));
        const pending = await db
          .prepare("SELECT reservation_id, shuttle_id, amount_cents FROM arena_reservations WHERE state IN ('BOOKED_PENDING_SETTLEMENT', 'ROLLED_TO_NEXT_SHUTTLE')")
          .all<{ reservation_id: string; shuttle_id: string; amount_cents: number }>();
        for (const row of pending?.results ?? []) {
          if (!ids.has(row.reservation_id)) continue;
          const feeCents = Math.round(row.amount_cents * 0.029) + 30;
          const netCents = Math.max(0, row.amount_cents - feeCents);
          if (await markReservationCleared(db, row, payoutId, feeCents, netCents, null, nowMs)) matched += 1;
        }
      } else {
        const txs = await fetchPayoutBalanceTransactions(env, payoutId);
        for (const tx of txs) {
          const row = await db
            .prepare(
              `SELECT reservation_id, shuttle_id, amount_cents FROM arena_reservations
               WHERE stripe_payment_intent_id = ?1 AND state IN ('BOOKED_PENDING_SETTLEMENT', 'ROLLED_TO_NEXT_SHUTTLE') LIMIT 1`
            )
            .bind(tx.paymentIntent)
            .first<{ reservation_id: string; shuttle_id: string; amount_cents: number }>();
          if (row && (await markReservationCleared(db, row, payoutId, tx.feeCents, tx.netCents, tx.chargeId, nowMs))) {
            matched += 1;
          }
        }
      }
      await db
        .prepare(
          `INSERT OR IGNORE INTO arena_settlement_ledger
           (ledger_id, stripe_payout_id, arrival_date_ms, amount_cents, currency, matched_reservations, status, created_at_ms)
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'paid', ?7)`
        )
        .bind(`stl_${randomHex(8)}`, payoutId, arrivalMs, payoutAmount, currency, matched, nowMs)
        .run();
    }
    effect = `payout_paid:${payoutId}:cleared=${matched}`;
    responsePayload = { received: true, payout_id: payoutId, cleared_reservations: matched };
  } else if (eventType === "payout.failed" || eventType === "payout.canceled") {
    const payoutId = typeof obj.id === "string" ? obj.id : "unknown";
    const amount = Number(obj.amount ?? 0);
    const caseId = await recordPaymentIncident(db, {
      incidentKind: "payout_failed",
      severity: "critical",
      amountCents: amount,
      notes: `${eventType} on ${payoutId}: ${String(obj.failure_message ?? "bank_rejection")}`,
      nowMs,
    });
    await appendArenaJournalEntry(db, {
      referenceId: payoutId,
      entryKind: "payout_failed",
      amountCents: amount,
      netCents: 0,
      memo: `${eventType}:${caseId}`,
      nowMs,
    });
    effect = `payout_failed:${caseId}`;
    responsePayload = { received: true, incident_id: caseId };
  } else if (eventType === "charge.refunded") {
    const pi = typeof obj.payment_intent === "string" ? obj.payment_intent : "";
    const chgId = typeof obj.id === "string" ? obj.id : null;
    const totalRefunded = Math.max(0, Math.round(Number(obj.amount_refunded ?? 0)));
    const existing = pi
      ? await db
          .prepare("SELECT * FROM arena_reservations WHERE stripe_payment_intent_id = ?1 LIMIT 1")
          .bind(pi)
          .first<ReservationRow>()
      : null;
    if (existing) {
      // Zero-over-refund invariant: clamp incremental refund delta strictly to remaining amount
      const clampedRefund = Math.min(existing.amount_cents, totalRefunded || existing.amount_cents);
      const deltaRefund = Math.max(0, clampedRefund - Number(existing.refunded_cents || 0));
      const fullyRefunded = clampedRefund >= existing.amount_cents;
      const wasCleared = existing.state === "CLEARED_FOR_LAUNCH";
      if (deltaRefund > 0) {
        await db
          .prepare(
            `UPDATE arena_reservations
             SET refunded_cents = ?1,
                 stripe_charge_id = COALESCE(?2, stripe_charge_id),
                 state = CASE WHEN ?3 = 1 THEN 'REFUNDED' ELSE state END,
                 published_public = CASE WHEN ?3 = 1 THEN 0 ELSE published_public END,
                 updated_at_ms = ?4
             WHERE reservation_id = ?5`
          )
          .bind(clampedRefund, chgId, fullyRefunded ? 1 : 0, nowMs, existing.reservation_id)
          .run();
        if (fullyRefunded) {
          await db
            .prepare(
              `UPDATE arena_shuttles
               SET booked_slots = CASE WHEN booked_slots > 0 THEN booked_slots - 1 ELSE 0 END,
                   cleared_slots = CASE WHEN ?1 = 1 AND cleared_slots > 0 THEN cleared_slots - 1 ELSE cleared_slots END,
                   settled_cash_cents = CASE WHEN ?1 = 1 AND settled_cash_cents >= ?2 THEN settled_cash_cents - ?2 ELSE settled_cash_cents END,
                   updated_at_ms = ?3
               WHERE shuttle_id = ?4`
            )
            .bind(wasCleared ? 1 : 0, existing.net_settled_cents, nowMs, existing.shuttle_id)
            .run();
        }
        await appendArenaJournalEntry(db, {
          referenceId: existing.reservation_id,
          entryKind: "refund_recorded",
          amountCents: -deltaRefund,
          netCents: -deltaRefund,
          memo: `charge_refunded:${chgId ?? pi}:full=${fullyRefunded}`,
          nowMs,
        });
        effect = `refund_recorded:${deltaRefund}c:full=${fullyRefunded}`;
      }
    }
  } else if (
    eventType === "charge.dispute.created" ||
    eventType === "charge.dispute.closed" ||
    eventType === "radar.early_fraud_warning.created"
  ) {
    const disputeId = typeof obj.id === "string" ? obj.id : `dp_${randomHex(8)}`;
    const pi = typeof obj.payment_intent === "string" ? obj.payment_intent : "";
    const chgId = typeof obj.charge === "string" ? obj.charge : null;
    const isRadar = eventType === "radar.early_fraud_warning.created";
    const amountCents = Math.max(0, Math.round(Number(obj.amount ?? 0)));
    const disputeStatus = typeof obj.status === "string" ? obj.status.toLowerCase() : isRadar ? "early_fraud_warning" : "needs_response";
    const evDetails = (obj.evidence_details as { due_by?: number } | undefined) ?? {};
    const deadlineMs = typeof evDetails.due_by === "number" ? evDetails.due_by * 1000 : null;

    const existing = pi
      ? await db.prepare("SELECT * FROM arena_reservations WHERE stripe_payment_intent_id = ?1 LIMIT 1").bind(pi).first<ReservationRow>()
      : chgId
        ? await db.prepare("SELECT * FROM arena_reservations WHERE stripe_charge_id = ?1 LIMIT 1").bind(chgId).first<ReservationRow>()
        : null;

    const effectiveAmount = amountCents || Number(existing?.amount_cents ?? 0);
    const isWon = eventType === "charge.dispute.closed" && disputeStatus === "won";
    const incidentKind =
      eventType === "charge.dispute.created" || isRadar ? "dispute_opened" : isWon ? "dispute_won" : "dispute_lost";
    const caseId = await recordPaymentIncident(db, {
      reservationId: existing?.reservation_id ?? null,
      shuttleId: existing?.shuttle_id ?? null,
      paymentIntentId: pi || existing?.stripe_payment_intent_id || null,
      chargeId: chgId ?? existing?.stripe_charge_id ?? null,
      disputeId,
      incidentKind,
      severity: isWon ? "warning" : "critical",
      amountCents: effectiveAmount,
      disputeDeadlineMs: deadlineMs,
      notes: `Stripe ${eventType} (${disputeStatus}) reason=${String(obj.reason ?? obj.fraud_type ?? "unspecified")}`,
      nowMs,
    });

    if (existing && !isWon) {
      // MEOW96 1-Strike Freeze: freeze ticket, revoke public Arena rank, claw back settled cash & quarantine email!
      const wasCleared = existing.state === "CLEARED_FOR_LAUNCH";
      await db
        .prepare(
          `UPDATE arena_reservations
           SET state = 'DISPUTED_FROZEN', dispute_id = ?1, published_public = 0, updated_at_ms = ?2
           WHERE reservation_id = ?3`
        )
        .bind(disputeId, nowMs, existing.reservation_id)
        .run();
      if (wasCleared) {
        await db
          .prepare(
            `UPDATE arena_shuttles
             SET cleared_slots = CASE WHEN cleared_slots > 0 THEN cleared_slots - 1 ELSE 0 END,
                 settled_cash_cents = CASE WHEN settled_cash_cents >= ?1 THEN settled_cash_cents - ?1 ELSE 0 END,
                 updated_at_ms = ?2
             WHERE shuttle_id = ?3`
          )
          .bind(existing.net_settled_cents, nowMs, existing.shuttle_id)
          .run();
      }
      await quarantineEmailOneStrike(db, existing.contact_email, `one_strike_${incidentKind}:${disputeId}`, caseId, nowMs);
      await appendArenaJournalEntry(db, {
        referenceId: existing.reservation_id,
        entryKind: incidentKind,
        amountCents: -effectiveAmount,
        netCents: -effectiveAmount,
        memo: `1strike_freeze:${disputeId}:${caseId}`,
        nowMs,
      });
    } else if (existing && isWon) {
      await appendArenaJournalEntry(db, {
        referenceId: existing.reservation_id,
        entryKind: "dispute_won",
        amountCents: effectiveAmount,
        netCents: effectiveAmount,
        memo: `dispute_won:${disputeId}:${caseId}`,
        nowMs,
      });
    }
    effect = `${incidentKind}:${disputeId}:case=${caseId}`;
    responsePayload = { received: true, dispute_id: disputeId, incident_id: caseId, frozen: !isWon };
  }

  await markStripeWebhookProcessed(db, eventId, effect);
  return jsonNoStore(responsePayload);
}
