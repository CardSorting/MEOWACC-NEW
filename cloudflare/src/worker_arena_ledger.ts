// [LAYER: INFRASTRUCTURE]
// MEOW96 Breakwater Cryptographic Hash-Chained Settlement Ledger, Durable Raw Webhook
// Persistence, Payment Incident Case Tracking, Unmatched Payment Recording & 1-Strike Quarantine.

import type { D1DatabaseLike } from "./worker_d1_edge_read.ts";
import { randomHex, sha256Hex } from "./worker_arena_catalog.ts";

const GENESIS_HASH = "0".repeat(64);

type ArenaJournalKind =
  | "checkout_captured"
  | "payout_settled"
  | "payout_failed"
  | "refund_recorded"
  | "dispute_opened"
  | "dispute_won"
  | "dispute_lost"
  | "late_settlement_hold";

type ArenaIncidentKind =
  | "dispute_opened"
  | "dispute_won"
  | "dispute_lost"
  | "late_settlement_after_stop"
  | "amount_mismatch"
  | "payout_failed"
  | "unmatched_payment";

export async function logArenaEvent(
  db: D1DatabaseLike,
  entityType: "shuttle" | "reservation" | "settlement",
  entityId: string,
  eventKind: string,
  detail: Record<string, unknown>,
  nowMs: number
): Promise<void> {
  await db
    .prepare(
      `INSERT INTO arena_events (event_id, entity_type, entity_id, event_kind, detail_json, created_at_ms)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6)`
    )
    .bind(`evt_${randomHex(10)}`, entityType, entityId, eventKind, JSON.stringify(detail), nowMs)
    .run()
    .catch(() => {});
}

/**
 * MEOW96 Phase-3 Invariant: persist raw provider webhook BEFORE processing or acknowledging.
 * Returns `{ duplicate: true }` when `event_id` already exists in D1 so retries are strictly no-op.
 */
export async function persistRawStripeWebhookEvent(
  db: D1DatabaseLike,
  params: {
    eventId: string;
    eventType: string;
    stripeAccountId: string | null;
    rawPayloadJson: string;
    nowMs: number;
  }
): Promise<{ duplicate: boolean; payloadSha256: string }> {
  const payloadSha256 = await sha256Hex(params.rawPayloadJson);
  const res = await db
    .prepare(
      `INSERT OR IGNORE INTO arena_stripe_webhook_events (
        event_id, event_type, stripe_account_id, payload_sha256, raw_payload_json,
        received_at_ms, processed, effect_summary
      ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, NULL)`
    )
    .bind(
      params.eventId,
      params.eventType,
      params.stripeAccountId,
      payloadSha256,
      params.rawPayloadJson,
      params.nowMs
    )
    .run();
  return { duplicate: (res?.meta?.changes ?? 0) === 0, payloadSha256 };
}

export async function markStripeWebhookProcessed(
  db: D1DatabaseLike,
  eventId: string,
  effectSummary: string
): Promise<void> {
  await db
    .prepare(
      `UPDATE arena_stripe_webhook_events SET processed = 1, effect_summary = ?1 WHERE event_id = ?2`
    )
    .bind(effectSummary, eventId)
    .run()
    .catch(() => {});
}

/**
 * Appends a tamper-evident SHA-256 hash-chained ledger entry (`prev_hash -> entry_hash`)
 * mirroring MEOW96's `double_entry_journal`.
 */
export async function appendArenaJournalEntry(
  db: D1DatabaseLike,
  params: {
    referenceId: string;
    entryKind: ArenaJournalKind;
    currency?: string;
    amountCents: number;
    feeCents?: number;
    netCents?: number;
    memo: string;
    nowMs: number;
  }
): Promise<{ entryId: string; entryHash: string }> {
  const prevRow = await db
    .prepare("SELECT entry_hash FROM arena_journal_entries ORDER BY seq DESC LIMIT 1")
    .first<{ entry_hash: string }>();
  const prevHash = prevRow?.entry_hash ?? GENESIS_HASH;
  const entryId = `jrn_${randomHex(10)}`;
  const currency = (params.currency ?? "usd").toLowerCase().slice(0, 3);
  const feeCents = params.feeCents ?? 0;
  const netCents = params.netCents ?? params.amountCents - feeCents;
  const preimage = [
    prevHash,
    entryId,
    params.referenceId,
    params.entryKind,
    currency,
    String(params.amountCents),
    String(feeCents),
    String(netCents),
    params.memo,
    String(params.nowMs),
  ].join("|");
  const entryHash = await sha256Hex(preimage);

  await db
    .prepare(
      `INSERT INTO arena_journal_entries (
        entry_id, reference_id, entry_kind, currency, amount_cents, fee_cents, net_cents,
        memo, prev_hash, entry_hash, created_at_ms
      ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)`
    )
    .bind(
      entryId,
      params.referenceId,
      params.entryKind,
      currency,
      params.amountCents,
      feeCents,
      netCents,
      params.memo,
      prevHash,
      entryHash,
      params.nowMs
    )
    .run();

  return { entryId, entryHash };
}

/**
 * Cryptographically verifies the entire `arena_journal_entries` SHA-256 chain from genesis to tip.
 */
export async function verifyArenaJournalChain(
  db: D1DatabaseLike
): Promise<{ valid: boolean; entries: number; tip_hash: string; broken_at_seq: number | null }> {
  const res = await db
    .prepare(
      `SELECT seq, entry_id, reference_id, entry_kind, currency, amount_cents, fee_cents, net_cents,
              memo, prev_hash, entry_hash, created_at_ms
       FROM arena_journal_entries ORDER BY seq ASC`
    )
    .all<{
      seq: number;
      entry_id: string;
      reference_id: string;
      entry_kind: string;
      currency: string;
      amount_cents: number;
      fee_cents: number;
      net_cents: number;
      memo: string;
      prev_hash: string;
      entry_hash: string;
      created_at_ms: number;
    }>();

  const rows = res?.results ?? [];
  let expectedPrev = GENESIS_HASH;
  for (const r of rows) {
    if (r.prev_hash !== expectedPrev) {
      return { valid: false, entries: rows.length, tip_hash: expectedPrev, broken_at_seq: r.seq };
    }
    const preimage = [
      r.prev_hash,
      r.entry_id,
      r.reference_id,
      r.entry_kind,
      r.currency,
      String(r.amount_cents),
      String(r.fee_cents),
      String(r.net_cents),
      r.memo,
      String(r.created_at_ms),
    ].join("|");
    const recomputed = await sha256Hex(preimage);
    if (recomputed !== r.entry_hash) {
      return { valid: false, entries: rows.length, tip_hash: expectedPrev, broken_at_seq: r.seq };
    }
    expectedPrev = r.entry_hash;
  }
  return { valid: true, entries: rows.length, tip_hash: expectedPrev, broken_at_seq: null };
}

export async function recordPaymentIncident(
  db: D1DatabaseLike,
  params: {
    reservationId?: string | null;
    shuttleId?: string | null;
    paymentIntentId?: string | null;
    chargeId?: string | null;
    disputeId?: string | null;
    incidentKind: ArenaIncidentKind;
    severity: "warning" | "critical";
    amountCents: number;
    currency?: string;
    disputeDeadlineMs?: number | null;
    notes: string;
    nowMs: number;
  }
): Promise<string> {
  const caseId = `case_${randomHex(10)}`;
  await db
    .prepare(
      `INSERT INTO arena_payment_incidents (
        case_id, reservation_id, shuttle_id, stripe_payment_intent_id, stripe_charge_id,
        dispute_id, incident_kind, severity, amount_cents, currency, dispute_deadline_ms,
        status, notes, created_at_ms, updated_at_ms
      ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'open', ?12, ?13, ?13)`
    )
    .bind(
      caseId,
      params.reservationId ?? null,
      params.shuttleId ?? null,
      params.paymentIntentId ?? null,
      params.chargeId ?? null,
      params.disputeId ?? null,
      params.incidentKind,
      params.severity,
      params.amountCents,
      (params.currency ?? "usd").toLowerCase().slice(0, 3),
      params.disputeDeadlineMs ?? null,
      params.notes,
      params.nowMs
    )
    .run();
  return caseId;
}

export async function recordUnmatchedPayment(
  db: D1DatabaseLike,
  params: {
    stripeEventId: string;
    paymentIntentId?: string | null;
    chargeId?: string | null;
    amountCents: number;
    currency?: string;
    notes: string;
    nowMs: number;
  }
): Promise<void> {
  await db
    .prepare(
      `INSERT OR IGNORE INTO arena_unmatched_payments (
        record_id, stripe_event_id, stripe_payment_intent_id, stripe_charge_id,
        amount_cents, currency, notes, observed_at_ms
      ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)`
    )
    .bind(
      `unm_${randomHex(8)}`,
      params.stripeEventId,
      params.paymentIntentId ?? null,
      params.chargeId ?? null,
      params.amountCents,
      (params.currency ?? "usd").toLowerCase().slice(0, 3),
      params.notes,
      params.nowMs
    )
    .run();
}

export async function quarantineEmailOneStrike(
  db: D1DatabaseLike,
  email: string,
  reason: string,
  incidentId: string,
  nowMs: number
): Promise<void> {
  const norm = email.trim().toLowerCase();
  if (!norm) return;
  await db
    .prepare(
      `INSERT INTO arena_quarantined_emails (email, reason, incident_id, quarantined_at_ms)
       VALUES (?1, ?2, ?3, ?4)
       ON CONFLICT(email) DO UPDATE SET reason = excluded.reason, incident_id = excluded.incident_id, quarantined_at_ms = excluded.quarantined_at_ms`
    )
    .bind(norm, reason, incidentId, nowMs)
    .run();
}

export async function isEmailQuarantined(db: D1DatabaseLike, email: string): Promise<{ quarantined: boolean; reason: string | null }> {
  const row = await db
    .prepare("SELECT reason FROM arena_quarantined_emails WHERE email = ?1 LIMIT 1")
    .bind(email.trim().toLowerCase())
    .first<{ reason: string }>();
  return { quarantined: Boolean(row), reason: row?.reason ?? null };
}

export async function getArenaPolicy(db: D1DatabaseLike): Promise<{
  live_checkout_enabled: boolean;
  global_suspended: boolean;
  pause_reason: string | null;
}> {
  const row = await db
    .prepare("SELECT live_checkout_enabled, global_suspended, pause_reason FROM arena_policy WHERE policy_id = 'primary' LIMIT 1")
    .first<{ live_checkout_enabled: number; global_suspended: number; pause_reason: string | null }>()
    .catch(() => null);
  if (!row) return { live_checkout_enabled: true, global_suspended: false, pause_reason: null };
  return {
    live_checkout_enabled: Boolean(row.live_checkout_enabled),
    global_suspended: Boolean(row.global_suspended),
    pause_reason: row.pause_reason ?? null,
  };
}
