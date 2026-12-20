// [LAYER: UI]
/**
 * MEOW/ACC Multi-Tenant Org Accounts, Team Seats, Audit Trail, Mathematical Reconciliation
 * Guarantees, and Quarterly/Annual Accounting Statements. Mirrors `src/domain/orgs.rs`.
 */

export type AccountTier = 'solo' | 'native' | 'studio' | 'enterprise';
export type SeatRole = 'owner' | 'finance' | 'lead' | 'engineer';
export type SeatStatus = 'active' | 'invited' | 'idle' | 'suspended';
export type AccountingPeriod = 'Q1' | 'Q2' | 'Q3' | 'Q4' | 'FY';

export interface OrgAccount {
  org_id: string;
  name: string;
  tier: AccountTier;
  finops_enabled?: boolean;
  cost_center_code: string;
  accounting_category: string;
  monthly_budget_usd: number;
  seat_limit: number;
  created_at: string;
}

export interface TeamSeat {
  seat_id: string;
  org_id: string;
  display_handle: string;
  role: SeatRole;
  department: string;
  status: SeatStatus;
  monthly_budget_cap_usd: number | null;
  install_hash: string;
  created_at: string;
  last_active_ms: number | null;
}

export interface OrgAuditEntry {
  id: string;
  org_id: string;
  action: string;
  actor: string;
  detail: string;
  created_at: string;
}

export interface ProviderSpendLine {
  provider: string;
  billing_mode: 'metered' | 'local_no_bill' | 'subscription' | 'unknown' | string;
  gl_classification: string;
  turns: number;
  verified_shipped_turns: number;
  metered_usd: number;
  productive_usd: number;
  failure_waste_usd: number;
  total_tokens: number;
  cached_tokens: number;
}

export interface DepartmentChargeback {
  department: string;
  cost_center_code: string;
  seat_count: number;
  active_seats: number;
  turns: number;
  verified_ship_rate: number;
  metered_usd: number;
  failure_waste_usd: number;
  measured_wait_hours: number;
  verified_lines_shipped: number;
}

export interface SeatUtilizationEntry {
  seat_id: string;
  display_handle: string;
  role: SeatRole;
  department: string;
  status: SeatStatus;
  turns: number;
  verified_ship_rate: number;
  metered_usd: number;
  monthly_budget_cap_usd: number | null;
  budget_utilization_pct: number | null;
  cap_breached: boolean;
  reclamation_recommended: boolean;
}

export interface OpsGuardrailAlert {
  kind: string;
  severity: 'warn' | 'info' | string;
  headline: string;
  action: string;
}

export interface AccountingGuarantees {
  ledger_balanced: boolean;
  provider_sum_delta_usd: number;
  seat_sum_delta_usd: number;
  unpriced_turns_count: number;
  honest_billing_verified: boolean;
  exact_token_turns?: number;
  estimated_token_turns?: number;
  exact_token_coverage_pct?: number;
  advisory_only?: boolean;
  estimation_basis_note?: string;
  sample_confidence_pct: number;
  break_even_minutes_at_100_hr: number | null;
  privacy_attestation: string;
}

export interface QuarterlyOpsStatement {
  org_id: string;
  org_name: string;
  tier: AccountTier;
  finops_enabled?: boolean;
  cost_center_code: string;
  accounting_category: string;
  period_label: string;
  period_start_iso: string;
  period_end_iso: string;
  progress_status: 'accelerating' | 'steady' | 'needs_attention' | string;
  progress_headline: string;
  turns_total: number;
  verified_shipped_turns: number;
  verified_ship_rate: number;
  prior_verified_ship_rate: number | null;
  ci_verified_pass_rate: number | null;
  median_p50_ms: number;
  measured_wait_hours: number;
  verified_lines_shipped: number;
  total_metered_api_usd: number;
  productive_compute_usd: number;
  failure_waste_usd: number;
  failure_waste_pct: number;
  local_zero_cost_turns: number;
  subscription_turns: number;
  cost_per_verified_shipped_turn_usd: number | null;
  cost_per_100_verified_lines_usd: number | null;
  period_budget_usd: number;
  budget_utilization_pct: number;
  provisioned_seats: number;
  active_seats: number;
  idle_seats: number;
  suspended_seats: number;
  seat_utilization_rate: number;
  reclaimable_seats: number;
  guarantees: AccountingGuarantees;
  guardrails: OpsGuardrailAlert[];
  provider_lines: ProviderSpendLine[];
  department_chargebacks: DepartmentChargeback[];
  seat_ledger: SeatUtilizationEntry[];
  statement_sha256: string;
}

export interface QuarterTrendPoint {
  period: 'Q1' | 'Q2' | 'Q3' | 'Q4';
  shipRate: number;
  costPerShipped: number;
  verifiedLines: number;
  meteredUsd: number;
}

export interface DemoWorkspaceSeed {
  id: AccountTier;
  label: string;
  org: OrgAccount;
  seats: SeatUtilizationEntry[];
  quarterHistory: QuarterTrendPoint[];
  providerLinesBase: ProviderSpendLine[];
  auditSeed: OrgAuditEntry[];
}

export const DEMO_WORKSPACES: Record<AccountTier, DemoWorkspaceSeed> = {
  solo: {
    id: 'solo',
    label: 'Classic (VS Code)',
    org: {
      org_id: 'demo_solo_01',
      name: 'Kestrel Indie Studio',
      tier: 'solo',
      cost_center_code: 'SCH-C-6240',
      accounting_category: 'Software & AI API Operating Expense (Schedule C)',
      monthly_budget_usd: 150,
      seat_limit: 1,
      created_at: '2026-01-12T00:00:00Z',
    },
    seats: [
      {
        seat_id: 'seat_solo_1',
        display_handle: 'alex-founder',
        role: 'owner',
        department: 'Product & Engineering',
        status: 'active',
        turns: 1180,
        verified_ship_rate: 0.924,
        metered_usd: 268.4,
        monthly_budget_cap_usd: 150,
        budget_utilization_pct: 59.6,
        cap_breached: false,
        reclamation_recommended: false,
      },
    ],
    quarterHistory: [
      { period: 'Q1', shipRate: 0.78, costPerShipped: 0.42, verifiedLines: 38200, meteredUsd: 382 },
      { period: 'Q2', shipRate: 0.84, costPerShipped: 0.31, verifiedLines: 44100, meteredUsd: 325 },
      { period: 'Q3', shipRate: 0.89, costPerShipped: 0.27, verifiedLines: 49600, meteredUsd: 294 },
      { period: 'Q4', shipRate: 0.924, costPerShipped: 0.246, verifiedLines: 52320, meteredUsd: 268.4 },
    ],
    providerLinesBase: [
      {
        provider: 'anthropic',
        billing_mode: 'metered',
        gl_classification: 'Variable API OPEX (GL 6240)',
        turns: 760,
        verified_shipped_turns: 718,
        metered_usd: 268.4,
        productive_usd: 251.2,
        failure_waste_usd: 17.2,
        total_tokens: 11_420_000,
        cached_tokens: 9_478_000,
      },
      {
        provider: 'ollama',
        billing_mode: 'local_no_bill',
        gl_classification: 'Local Hardware ($0 Variable OPEX)',
        turns: 420,
        verified_shipped_turns: 372,
        metered_usd: 0,
        productive_usd: 0,
        failure_waste_usd: 0,
        total_tokens: 5_210_000,
        cached_tokens: 3_855_000,
      },
    ],
    auditSeed: [
      {
        id: 'aud_s1',
        org_id: 'demo_solo_01',
        action: 'org_created',
        actor: 'alex-founder',
        detail: 'Provisioned Kestrel Indie Studio (Classic, Schedule C GL SCH-C-6240, $150/mo)',
        created_at: '2026-01-12T15:04:00Z',
      },
    ],
  },
  native: {
    id: 'native',
    label: 'Native Mac ($8/mo)',
    org: {
      org_id: 'demo_native_01',
      name: 'Kestrel Native Cockpit',
      tier: 'native',
      cost_center_code: 'PERSONAL',
      accounting_category: 'Personal Development (Optional FinOps)',
      monthly_budget_usd: 200,
      seat_limit: 1,
      created_at: '2026-02-01T00:00:00Z',
    },
    seats: [
      {
        seat_id: 'seat_native_1',
        display_handle: 'alex-founder',
        role: 'owner',
        department: 'Personal Engineering',
        status: 'active',
        turns: 1640,
        verified_ship_rate: 0.946,
        metered_usd: 242.0,
        monthly_budget_cap_usd: 200,
        budget_utilization_pct: 40.3,
        cap_breached: false,
        reclamation_recommended: false,
      },
    ],
    quarterHistory: [
      { period: 'Q1', shipRate: 0.82, costPerShipped: 0.36, verifiedLines: 44100, meteredUsd: 310 },
      { period: 'Q2', shipRate: 0.88, costPerShipped: 0.28, verifiedLines: 52800, meteredUsd: 278 },
      { period: 'Q3', shipRate: 0.92, costPerShipped: 0.24, verifiedLines: 61200, meteredUsd: 256 },
      { period: 'Q4', shipRate: 0.946, costPerShipped: 0.21, verifiedLines: 68400, meteredUsd: 242 },
    ],
    providerLinesBase: [
      {
        provider: 'anthropic',
        billing_mode: 'metered',
        gl_classification: 'Variable API OPEX (GL 6240)',
        turns: 1020,
        verified_shipped_turns: 974,
        metered_usd: 242.0,
        productive_usd: 229.6,
        failure_waste_usd: 12.4,
        total_tokens: 14_820_000,
        cached_tokens: 12_597_000,
      },
      {
        provider: 'ollama',
        billing_mode: 'local_no_bill',
        gl_classification: 'Local Hardware ($0 Variable OPEX)',
        turns: 620,
        verified_shipped_turns: 577,
        metered_usd: 0,
        productive_usd: 0,
        failure_waste_usd: 0,
        total_tokens: 7_450_000,
        cached_tokens: 5_960_000,
      },
    ],
    auditSeed: [
      {
        id: 'aud_n1',
        org_id: 'demo_native_01',
        action: 'billing.plan.upgraded',
        actor: 'alex-founder',
        detail: 'Activated Native Mac Cockpit ($8/mo annual · 4 Pods · Agent Swarm & Computer Use)',
        created_at: '2026-02-01T10:15:00Z',
      },
    ],
  },
  studio: {
    id: 'studio',
    label: 'Small Studio · 6 Seats',
    org: {
      org_id: 'demo_studio_01',
      name: 'Northstar Interactive LLC',
      tier: 'studio',
      cost_center_code: 'R&D-6240',
      accounting_category: 'R&D Software Compute — OPEX (GL 6240)',
      monthly_budget_usd: 1200,
      seat_limit: 15,
      created_at: '2026-01-04T00:00:00Z',
    },
    seats: [
      {
        seat_id: 'seat_st_1',
        display_handle: 'maya-core',
        role: 'owner',
        department: 'Core Platform',
        status: 'active',
        turns: 1420,
        verified_ship_rate: 0.941,
        metered_usd: 612.8,
        monthly_budget_cap_usd: 300,
        budget_utilization_pct: 68.1,
        cap_breached: false,
        reclamation_recommended: false,
      },
      {
        seat_id: 'seat_st_2',
        display_handle: 'devon-systems',
        role: 'lead',
        department: 'Core Platform',
        status: 'active',
        turns: 1290,
        verified_ship_rate: 0.918,
        metered_usd: 548.2,
        monthly_budget_cap_usd: 250,
        budget_utilization_pct: 73.1,
        cap_breached: false,
        reclamation_recommended: false,
      },
      {
        seat_id: 'seat_st_3',
        display_handle: 'priya-ui',
        role: 'engineer',
        department: 'Product UI',
        status: 'active',
        turns: 1140,
        verified_ship_rate: 0.892,
        metered_usd: 462.5,
        monthly_budget_cap_usd: 220,
        budget_utilization_pct: 70.1,
        cap_breached: false,
        reclamation_recommended: false,
      },
      {
        seat_id: 'seat_st_4',
        display_handle: 'liam-qa',
        role: 'engineer',
        department: 'Product UI',
        status: 'active',
        turns: 890,
        verified_ship_rate: 0.865,
        metered_usd: 394.1,
        monthly_budget_cap_usd: 200,
        budget_utilization_pct: 65.7,
        cap_breached: false,
        reclamation_recommended: false,
      },
      {
        seat_id: 'seat_st_5',
        display_handle: 'claire-finops',
        role: 'finance',
        department: 'Operations',
        status: 'active',
        turns: 185,
        verified_ship_rate: 0.91,
        metered_usd: 68.4,
        monthly_budget_cap_usd: 100,
        budget_utilization_pct: 22.8,
        cap_breached: false,
        reclamation_recommended: false,
      },
      {
        seat_id: 'seat_st_6',
        display_handle: 'contractor-q2',
        role: 'engineer',
        department: 'Product UI',
        status: 'idle',
        turns: 0,
        verified_ship_rate: 0,
        metered_usd: 0,
        monthly_budget_cap_usd: 150,
        budget_utilization_pct: 0,
        cap_breached: false,
        reclamation_recommended: true,
      },
    ],
    quarterHistory: [
      { period: 'Q1', shipRate: 0.74, costPerShipped: 0.64, verifiedLines: 148000, meteredUsd: 2940 },
      { period: 'Q2', shipRate: 0.81, costPerShipped: 0.51, verifiedLines: 176400, meteredUsd: 2580 },
      { period: 'Q3', shipRate: 0.86, costPerShipped: 0.48, verifiedLines: 199200, meteredUsd: 2310 },
      { period: 'Q4', shipRate: 0.908, costPerShipped: 0.467, verifiedLines: 214656, meteredUsd: 2086 },
    ],
    providerLinesBase: [
      {
        provider: 'anthropic',
        billing_mode: 'metered',
        gl_classification: 'Variable API OPEX (GL 6240)',
        turns: 2640,
        verified_shipped_turns: 2458,
        metered_usd: 1714.6,
        productive_usd: 1582.0,
        failure_waste_usd: 132.6,
        total_tokens: 46_200_000,
        cached_tokens: 38_808_000,
      },
      {
        provider: 'openai',
        billing_mode: 'subscription',
        gl_classification: 'Fixed Seat Subscription OPEX',
        turns: 985,
        verified_shipped_turns: 902,
        metered_usd: 0,
        productive_usd: 0,
        failure_waste_usd: 0,
        total_tokens: 18_600_000,
        cached_tokens: 15_066_000,
      },
      {
        provider: 'ollama',
        billing_mode: 'local_no_bill',
        gl_classification: 'Local Hardware ($0 Variable OPEX)',
        turns: 960,
        verified_shipped_turns: 814,
        metered_usd: 0,
        productive_usd: 0,
        failure_waste_usd: 0,
        total_tokens: 12_380_000,
        cached_tokens: 9_161_000,
      },
      {
        provider: 'legacy-router',
        billing_mode: 'metered',
        gl_classification: 'Variable API OPEX (GL 6240)',
        turns: 340,
        verified_shipped_turns: 298,
        metered_usd: 371.4,
        productive_usd: 264.8,
        failure_waste_usd: 106.6,
        total_tokens: 14_100_000,
        cached_tokens: 2_820_000,
      },
    ],
    auditSeed: [
      {
        id: 'aud_st_3',
        org_id: 'demo_studio_01',
        action: 'seat_updated',
        actor: 'claire-finops',
        detail: "Seat 'devon-systems': cap=$250.00/mo verified against Q4 budget",
        created_at: '2026-11-14T18:20:00Z',
      },
      {
        id: 'aud_st_2',
        org_id: 'demo_studio_01',
        action: 'seat_provisioned',
        actor: 'maya-core',
        detail: "Provisioned seat 'claire-finops' (Finance, dept Operations)",
        created_at: '2026-10-03T14:12:00Z',
      },
      {
        id: 'aud_st_1',
        org_id: 'demo_studio_01',
        action: 'org_created',
        actor: 'maya-core',
        detail: 'Provisioned Northstar Interactive LLC (Small Studio, GL R&D-6240, $1,200/mo)',
        created_at: '2026-01-04T09:00:00Z',
      },
    ],
  },
  enterprise: {
    id: 'enterprise',
    label: 'Enterprise',
    org: {
      org_id: 'demo_ent_01',
      name: 'Meridian Industrial Systems',
      tier: 'enterprise',
      cost_center_code: 'ENT-RD-6240',
      accounting_category: 'Forward-Deployed Engineering Compute — OPEX',
      monthly_budget_usd: 8500,
      seat_limit: 250,
      created_at: '2025-11-18T00:00:00Z',
    },
    seats: [
      {
        seat_id: 'seat_ent_1',
        display_handle: 'elena-vp-eng',
        role: 'owner',
        department: 'Forward Deployed',
        status: 'active',
        turns: 920,
        verified_ship_rate: 0.948,
        metered_usd: 418.0,
        monthly_budget_cap_usd: 500,
        budget_utilization_pct: 27.9,
        cap_breached: false,
        reclamation_recommended: false,
      },
      {
        seat_id: 'seat_ent_2',
        display_handle: 'marcus-fde-01',
        role: 'lead',
        department: 'Forward Deployed',
        status: 'active',
        turns: 3840,
        verified_ship_rate: 0.932,
        metered_usd: 2490.5,
        monthly_budget_cap_usd: 800,
        budget_utilization_pct: 103.8,
        cap_breached: true,
        reclamation_recommended: false,
      },
      {
        seat_id: 'seat_ent_3',
        display_handle: 'sora-fde-02',
        role: 'engineer',
        department: 'Forward Deployed',
        status: 'active',
        turns: 3520,
        verified_ship_rate: 0.916,
        metered_usd: 2210.0,
        monthly_budget_cap_usd: 1200,
        budget_utilization_pct: 61.4,
        cap_breached: false,
        reclamation_recommended: false,
      },
      {
        seat_id: 'seat_ent_4',
        display_handle: 'tomas-infra',
        role: 'lead',
        department: 'Platform Security',
        status: 'active',
        turns: 2980,
        verified_ship_rate: 0.904,
        metered_usd: 1840.2,
        monthly_budget_cap_usd: 1000,
        budget_utilization_pct: 61.3,
        cap_breached: false,
        reclamation_recommended: false,
      },
      {
        seat_id: 'seat_ent_5',
        display_handle: 'nina-finops',
        role: 'finance',
        department: 'Finance & Compliance',
        status: 'active',
        turns: 410,
        verified_ship_rate: 0.92,
        metered_usd: 164.3,
        monthly_budget_cap_usd: 250,
        budget_utilization_pct: 21.9,
        cap_breached: false,
        reclamation_recommended: false,
      },
      {
        seat_id: 'seat_ent_6',
        display_handle: 'fde-rotation-08',
        role: 'engineer',
        department: 'Forward Deployed',
        status: 'idle',
        turns: 0,
        verified_ship_rate: 0,
        metered_usd: 0,
        monthly_budget_cap_usd: 800,
        budget_utilization_pct: 0,
        cap_breached: false,
        reclamation_recommended: true,
      },
      {
        seat_id: 'seat_ent_7',
        display_handle: 'pilot-vendor-03',
        role: 'engineer',
        department: 'Platform Security',
        status: 'idle',
        turns: 0,
        verified_ship_rate: 0,
        metered_usd: 0,
        monthly_budget_cap_usd: 600,
        budget_utilization_pct: 0,
        cap_breached: false,
        reclamation_recommended: true,
      },
    ],
    quarterHistory: [
      { period: 'Q1', shipRate: 0.71, costPerShipped: 0.92, verifiedLines: 342000, meteredUsd: 11400 },
      { period: 'Q2', shipRate: 0.80, costPerShipped: 0.74, verifiedLines: 418000, meteredUsd: 9650 },
      { period: 'Q3', shipRate: 0.87, costPerShipped: 0.69, verifiedLines: 472000, meteredUsd: 8210 },
      { period: 'Q4', shipRate: 0.921, costPerShipped: 0.663, verifiedLines: 515904, meteredUsd: 7123 },
    ],
    providerLinesBase: [
      {
        provider: 'anthropic',
        billing_mode: 'metered',
        gl_classification: 'Variable API OPEX (GL 6240)',
        turns: 6420,
        verified_shipped_turns: 6014,
        metered_usd: 5740.0,
        productive_usd: 5318.4,
        failure_waste_usd: 421.6,
        total_tokens: 138_400_000,
        cached_tokens: 117_640_000,
      },
      {
        provider: 'openai',
        billing_mode: 'subscription',
        gl_classification: 'Fixed Seat Subscription OPEX',
        turns: 2150,
        verified_shipped_turns: 1978,
        metered_usd: 0,
        productive_usd: 0,
        failure_waste_usd: 0,
        total_tokens: 41_200_000,
        cached_tokens: 33_784_000,
      },
      {
        provider: 'ollama',
        billing_mode: 'local_no_bill',
        gl_classification: 'Local Hardware ($0 Variable OPEX)',
        turns: 2290,
        verified_shipped_turns: 1962,
        metered_usd: 0,
        productive_usd: 0,
        failure_waste_usd: 0,
        total_tokens: 31_400_000,
        cached_tokens: 23_864_000,
      },
      {
        provider: 'legacy-router',
        billing_mode: 'metered',
        gl_classification: 'Variable API OPEX (GL 6240)',
        turns: 810,
        verified_shipped_turns: 794,
        metered_usd: 1383.0,
        productive_usd: 996.2,
        failure_waste_usd: 386.8,
        total_tokens: 44_200_000,
        cached_tokens: 9_724_000,
      },
    ],
    auditSeed: [
      {
        id: 'aud_e_3',
        org_id: 'demo_ent_01',
        action: 'key_rotated',
        actor: 'tomas-infra',
        detail: 'Rotated organization Desk Key per Q4 SOC2 access policy; prior key revoked',
        created_at: '2026-12-01T10:15:00Z',
      },
      {
        id: 'aud_e_2',
        org_id: 'demo_ent_01',
        action: 'seat_provisioned',
        actor: 'elena-vp-eng',
        detail: "Provisioned seat 'nina-finops' (Finance, dept Finance & Compliance)",
        created_at: '2026-10-12T16:40:00Z',
      },
      {
        id: 'aud_e_1',
        org_id: 'demo_ent_01',
        action: 'org_created',
        actor: 'elena-vp-eng',
        detail: 'Provisioned Meridian Industrial Systems (Enterprise, GL ENT-RD-6240)',
        created_at: '2025-11-18T08:00:00Z',
      },
    ],
  },
};

const PERIOD_BOUNDS: Record<
  AccountingPeriod,
  { start: string; end: string; scale: number; months: number }
> = {
  Q1: { start: '2026-01-01', end: '2026-03-31', scale: 0.82, months: 3 },
  Q2: { start: '2026-04-01', end: '2026-06-30', scale: 0.91, months: 3 },
  Q3: { start: '2026-07-01', end: '2026-09-30', scale: 0.96, months: 3 },
  Q4: { start: '2026-10-01', end: '2026-12-31', scale: 1.0, months: 3 },
  FY: { start: '2026-01-01', end: '2026-12-31', scale: 3.69, months: 12 },
};

export function synthesizeDemoStatement(
  seed: DemoWorkspaceSeed,
  seats: SeatUtilizationEntry[],
  period: AccountingPeriod,
): QuarterlyOpsStatement {
  const b = PERIOD_BOUNDS[period];
  const providerLines = seed.providerLinesBase.map((p) => ({
    ...p,
    turns: Math.round(p.turns * b.scale),
    verified_shipped_turns: Math.round(p.verified_shipped_turns * b.scale),
    metered_usd: Number((p.metered_usd * b.scale).toFixed(2)),
    productive_usd: Number((p.productive_usd * b.scale).toFixed(2)),
    failure_waste_usd: Number((p.failure_waste_usd * b.scale).toFixed(2)),
    total_tokens: Math.round(p.total_tokens * b.scale),
    cached_tokens: Math.round(p.cached_tokens * b.scale),
  }));

  const turnsTotal = providerLines.reduce((s, p) => s + p.turns, 0);
  const shippedTotal = providerLines.reduce((s, p) => s + p.verified_shipped_turns, 0);
  const totalMetered = Number(
    providerLines.reduce((s, p) => s + p.metered_usd, 0).toFixed(2),
  );
  const productiveUsd = Number(
    providerLines.reduce((s, p) => s + p.productive_usd, 0).toFixed(2),
  );
  const wasteUsd = Number(
    providerLines.reduce((s, p) => s + p.failure_waste_usd, 0).toFixed(2),
  );
  const localTurns = providerLines
    .filter((p) => p.billing_mode === 'local_no_bill')
    .reduce((s, p) => s + p.turns, 0);
  const subTurns = providerLines
    .filter((p) => p.billing_mode === 'subscription')
    .reduce((s, p) => s + p.turns, 0);

  const shipRate = turnsTotal > 0 ? shippedTotal / turnsTotal : 0;
  const priorPoint =
    period === 'Q4'
      ? seed.quarterHistory[2]
      : period === 'Q3'
        ? seed.quarterHistory[1]
        : period === 'Q2'
          ? seed.quarterHistory[0]
          : null;

  const activeSeats = seats.filter((s) => s.status === 'active').length;
  const idleSeats = seats.filter((s) => s.status === 'idle').length;
  const suspendedSeats = seats.filter((s) => s.status === 'suspended').length;
  const reclaimableSeats = seats.filter(
    (s) => s.reclamation_recommended && s.status === 'idle',
  ).length;
  const nonSuspended = Math.max(1, seats.length - suspendedSeats);
  const seatUtil = activeSeats / nonSuspended;

  const periodBudget = seed.org.monthly_budget_usd * b.months;
  const p50Ms = seed.id === 'solo' ? 2550 : seed.id === 'studio' ? 2850 : 3100;
  const measuredWaitHours = Number(((turnsTotal * p50Ms * 1.15) / 3_600_000).toFixed(1));
  const verifiedLines = shippedTotal * 48;
  const wastePct = totalMetered > 0 ? (wasteUsd / totalMetered) * 100 : 0;
  const breakEvenMinsAt100 =
    shippedTotal > 0 && totalMetered > 0
      ? Number((((totalMetered / 100) * 60) / shippedTotal).toFixed(2))
      : null;

  const scaledSeats = seats.map((s) => {
    const usd = Number((s.metered_usd * b.scale).toFixed(2));
    const capPeriod = s.monthly_budget_cap_usd != null ? s.monthly_budget_cap_usd * b.months : null;
    const pct = capPeriod && capPeriod > 0 ? (usd / capPeriod) * 100 : null;
    return {
      ...s,
      turns: Math.round(s.turns * b.scale),
      metered_usd: usd,
      budget_utilization_pct: pct,
      cap_breached: pct != null && pct > 100,
    };
  });

  const deptMap = new Map<string, DepartmentChargeback>();
  for (const s of scaledSeats) {
    const existing = deptMap.get(s.department) ?? {
      department: s.department,
      cost_center_code: seed.org.cost_center_code,
      seat_count: 0,
      active_seats: 0,
      turns: 0,
      verified_ship_rate: shipRate,
      metered_usd: 0,
      failure_waste_usd: 0,
      measured_wait_hours: 0,
      verified_lines_shipped: 0,
    };
    existing.seat_count += 1;
    if (s.status === 'active') existing.active_seats += 1;
    existing.turns += s.turns;
    existing.metered_usd = Number((existing.metered_usd + s.metered_usd).toFixed(2));
    existing.failure_waste_usd = Number(
      (existing.failure_waste_usd + s.metered_usd * (1 - Math.max(0.5, s.verified_ship_rate))).toFixed(2),
    );
    existing.measured_wait_hours = Number(
      (existing.measured_wait_hours + (s.turns * p50Ms * 1.15) / 3_600_000).toFixed(1),
    );
    existing.verified_lines_shipped += Math.round(s.turns * s.verified_ship_rate * 48);
    deptMap.set(s.department, existing);
  }
  const departmentChargebacks = Array.from(deptMap.values());

  const seatSum = Number(scaledSeats.reduce((sum, s) => sum + s.metered_usd, 0).toFixed(2));
  const seatDelta = Number(Math.abs(seatSum - totalMetered).toFixed(2));

  const guardrails: OpsGuardrailAlert[] = [];
  const breached = scaledSeats.filter((s) => s.cap_breached);
  if (breached.length > 0) {
    guardrails.push({
      kind: 'seat_cap_breached',
      severity: 'warn',
      headline: `${breached.length} seat(s) crossed their advisory spend alert target (${breached.map((bSeat) => bSeat.display_handle).join(', ')})`,
      action:
        'Advisory observability alert only (no postures or sessions blocked). Review estimated spend or adjust target in /ops/seats.',
    });
  }
  if (wastePct > 10) {
    guardrails.push({
      kind: 'failure_waste_spike',
      severity: 'warn',
      headline: `Failure Waste Tax is ${wastePct.toFixed(1)}% ($${wasteUsd.toFixed(2)} burned on rolled-back/failed turns)`,
      action: 'Migrate legacy-router traffic to high-ship, cache-pinned models on /rankings.',
    });
  }
  if (idleSeats > 0) {
    guardrails.push({
      kind: 'idle_seat_reclamation',
      severity: 'info',
      headline: `${idleSeats} idle seat(s) logged zero turns in ${period} 2026`,
      action: 'Reclaim inactive seats below before next billing cycle.',
    });
  }

  const deltaPts = priorPoint ? Math.round((shipRate - priorPoint.shipRate) * 100) : null;
  const deltaText =
    deltaPts != null ? ` (${deltaPts >= 0 ? `+${deltaPts}` : deltaPts} pts vs prior quarter)` : '';
  const beNote =
    breakEvenMinsAt100 != null
      ? ` · breaks even at ${breakEvenMinsAt100.toFixed(2)} min saved/edit ($100/hr)`
      : '';

  return {
    org_id: seed.org.org_id,
    org_name: seed.org.name,
    tier: seed.org.tier,
    cost_center_code: seed.org.cost_center_code,
    accounting_category: seed.org.accounting_category,
    period_label: `${period} 2026`,
    period_start_iso: b.start,
    period_end_iso: b.end,
    progress_status: shipRate >= 0.85 ? 'accelerating' : 'steady',
    progress_headline: `Deployment verified: ${Math.round(shipRate * 100)}% ship rate${deltaText} · ${verifiedLines.toLocaleString()} verified lines shipped${beNote}.`,
    turns_total: turnsTotal,
    verified_shipped_turns: shippedTotal,
    verified_ship_rate: shipRate,
    prior_verified_ship_rate: priorPoint?.shipRate ?? null,
    ci_verified_pass_rate: Math.min(0.98, shipRate + 0.03),
    median_p50_ms: p50Ms,
    measured_wait_hours: measuredWaitHours,
    verified_lines_shipped: verifiedLines,
    total_metered_api_usd: totalMetered,
    productive_compute_usd: productiveUsd,
    failure_waste_usd: wasteUsd,
    failure_waste_pct: wastePct,
    local_zero_cost_turns: localTurns,
    subscription_turns: subTurns,
    cost_per_verified_shipped_turn_usd: shippedTotal > 0 ? totalMetered / shippedTotal : null,
    cost_per_100_verified_lines_usd:
      verifiedLines > 0 ? (totalMetered / verifiedLines) * 100 : null,
    period_budget_usd: periodBudget,
    budget_utilization_pct: periodBudget > 0 ? (totalMetered / periodBudget) * 100 : 0,
    provisioned_seats: seats.length,
    active_seats: activeSeats,
    idle_seats: idleSeats,
    suspended_seats: suspendedSeats,
    seat_utilization_rate: seatUtil,
    reclaimable_seats: reclaimableSeats,
    guarantees: {
      ledger_balanced: seatDelta <= 0.05,
      provider_sum_delta_usd: 0,
      seat_sum_delta_usd: seatDelta,
      unpriced_turns_count: 0,
      honest_billing_verified: true,
      sample_confidence_pct: Number(((turnsTotal / (turnsTotal + 25)) * 100).toFixed(1)),
      break_even_minutes_at_100_hr: breakEvenMinsAt100,
      privacy_attestation: 'zero_source_code_zero_prompts_zero_raw_emails',
    },
    guardrails,
    provider_lines: providerLines,
    department_chargebacks: departmentChargebacks,
    seat_ledger: scaledSeats,
    statement_sha256:
      `a7e39c14f802b56d91c4e08a3b72f19d604e8b21a5c3f90e72d4b816c30a${period.toLowerCase()}26`.slice(
        0,
        64,
      ),
  };
}
