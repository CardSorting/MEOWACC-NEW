// [LAYER: UI]
// Shared TypeScript contracts for MA-003 AGENT ARENA Calendar Shuttles & Self-Serve API.

export type ArenaTierId = 'arena' | 'replay' | 'xray';

export interface ArenaTierInfo {
  id: ArenaTierId;
  name: string;
  price_usd: number;
  amount_cents: number;
  default_visibility: 'public' | 'private';
  trials: number;
  tagline: string;
  deliverables: string[];
}

export interface ArenaShuttle {
  shuttle_id: string;
  season_id: string;
  title: string;
  cadence_kind: 'inaugural_14d_hold' | 'weekly_t2_thursday' | string;
  suite_version: string;
  suite_sha256: string;
  model_id: string;
  hardware_profile: string;
  capacity: number;
  reserved_slots: number;
  booked_slots: number;
  cleared_slots: number;
  remaining_slots: number;
  max_gpu_spend_cap_usd: number;
  cutoff_at_ms: number;
  cutoff_at_iso: string;
  settlement_target_at_ms: number;
  settlement_target_at_iso: string;
  launch_at_ms: number;
  launch_at_iso: string;
  status: string;
  bookable: boolean;
}

export interface ArenaDivision {
  id: string;
  name: string;
  championship: string;
  metric: string;
  gate: string;
}

export interface ArenaPublicChallenger {
  reservation_id: string;
  shuttle_id: string;
  tier: ArenaTierId;
  agent_name: string;
  agent_version: string;
  image_ref: string;
  summary: Record<string, unknown> | null;
  published_at_iso: string;
}

export interface ArenaOverviewPayload {
  schema: string;
  catalog_id: string;
  zero_overdraft_policy: {
    mode: string;
    inaugural_clearance_days: number;
    steady_state_settlement: string;
    max_slots_per_shuttle: number;
    modal_hard_spend_cap_usd: number;
    cli_download_url: string;
  };
  tiers: ArenaTierInfo[];
  divisions: ArenaDivision[];
  shuttles: ArenaShuttle[];
  public_challengers: ArenaPublicChallenger[];
}

export interface ArenaReservationReceipt {
  reservation_id: string;
  status_token: string;
  shuttle_id: string;
  tier: ArenaTierId;
  amount_usd: number;
  visibility: 'public' | 'private';
  state: string;
  checkout_mode: 'stripe_live' | 'dry_run';
  checkout_url: string;
  hold_expires_at_iso: string;
  settlement_target_at_iso: string;
  launch_at_iso: string;
  cli_status_cmd: string;
  cli_pull_cmd: string;
}

export interface ArenaReservationStatus {
  reservation_id: string;
  shuttle_id: string;
  tier: ArenaTierId;
  amount_usd: number;
  visibility: 'public' | 'private';
  published_public: boolean;
  agent_name: string;
  agent_version: string;
  image_ref: string;
  state: string;
  settlement_cleared: boolean;
  report_ready: boolean;
  shuttle: ArenaShuttle | null;
  summary: Record<string, unknown> | null;
  updated_at_iso: string;
}

export function fmtUtcDate(iso: string | undefined | null): string {
  if (!iso) return '—';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso.slice(0, 10);
  return d.toLocaleDateString('en-US', {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
    timeZone: 'UTC',
  });
}

export async function copyClipboardText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}
