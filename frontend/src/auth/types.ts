// [LAYER: UI]
//! Shared frontend authentication, workspace, scoped token, and account settings types.

export type SeatRole = 'owner' | 'finance' | 'lead' | 'engineer';
export type AccountTier = 'solo' | 'native' | 'studio' | 'enterprise';
export type DefaultDashboard = 'insights' | 'ops' | 'rankings' | 'account';
export type RankingsLens =
  | 'zenith'
  | 'tokens'
  | 'ship_rate'
  | 'latency'
  | 'kv_cache'
  | 'friction'
  | 'efficiency';
export type AccountingPeriodCode = 'Q1' | 'Q2' | 'Q3' | 'Q4' | 'FY';

export interface AccountSettings {
  default_dashboard: DefaultDashboard;
  default_rankings_lens: RankingsLens;
  default_accounting_period: AccountingPeriodCode;
  blended_eng_rate_usd: number;
  target_waste_tax_alert_pct: number;
  idle_seat_reclaim_days: number;
  telemetry_contributor_opt_in: boolean;
  weekly_drift_digest: boolean;
}

export interface UserAccount {
  account_id: string;
  email: string;
  display_name: string;
  role: SeatRole;
  active_org_id: string;
  org_ids: string[];
  settings: AccountSettings;
  created_at: string;
  last_login_at: string;
}

export interface WorkspaceSummary {
  org_id: string;
  name: string;
  tier: AccountTier;
  cost_center_code: string;
  seat_limit: number;
  active: boolean;
  finops_enabled?: boolean;
  tier_subscribed?: boolean;
  subscription_status?: string;
}

export interface SessionSummary {
  session_id: string;
  active_org_id: string;
  device_label: string;
  created_at: string;
  expires_at: string;
  revoked_at: string | null;
  is_current: boolean;
}

export interface ScopedTokenSummary {
  token_id: string;
  org_id: string;
  label: string;
  role: SeatRole;
  scopes: string[];
  created_at: string;
  expires_at: string | null;
  revoked_at: string | null;
}

export interface IssuedScopedTokenResponse {
  token_id: string;
  org_id: string;
  label: string;
  role: SeatRole;
  scopes: string[];
  bearer_token: string;
  created_at: string;
  expires_at: string | null;
}

export interface AuthSessionState {
  authenticated: boolean;
  account: UserAccount | null;
  active_org_id: string | null;
  role: SeatRole | null;
  permissions: string[];
  workspaces: WorkspaceSummary[];
  session_id: string | null;
  tier_subscribed?: boolean;
  subscription_status?: string;
  onboarding_completed?: boolean;
  onboarding_stage?: 'account' | 'plan' | 'workspace' | 'complete';
}

export interface SignupPayload {
  email: string;
  display_name: string;
  password: string;
  workspace_name?: string;
  tier?: AccountTier;
  cost_center_code?: string;
  monthly_budget_usd?: number;
  defer_tier_activation?: boolean;
}

export interface LoginPayload {
  email: string;
  password: string;
  device_label?: string;
}

export interface CreateWorkspacePayload {
  name: string;
  tier: AccountTier;
  cost_center_code?: string;
  monthly_budget_usd?: number;
  finops_enabled?: boolean;
}

export interface IssueTokenPayload {
  label: string;
  scopes: string[];
  expires_in_days?: number;
}

export const TOKEN_SCOPE_CATALOG: Array<{
  id: string;
  label: string;
  description: string;
}> = [
  {
    id: 'mcp:connect',
    label: 'MCP Connect & Sync',
    description: 'Authenticate Streamable HTTP /mcp harness sessions and sync zero-PII verified coding turns.',
  },
  {
    id: 'mcp:read',
    label: 'MCP Read Queries',
    description: 'Query live harness, model tokenomics, and ecosystem rankings tools over /mcp.',
  },
  {
    id: 'telemetry:ingest',
    label: 'Telemetry Ingest',
    description: 'Submit verified structural coding turn batches via HTTP or MCP with workspace attribution.',
  },
  {
    id: 'rankings:pro',
    label: 'Pro Desk Rankings',
    description: 'Unlock 24h/7d live tape, full cost frontier, and weekly drift alerts inside the terminal.',
  },
  {
    id: 'ops:read',
    label: 'Read Operations',
    description: 'Inspect organization workspaces, seat utilization, and governance audit trails.',
  },
  {
    id: 'seats:manage',
    label: 'Manage Team Seats',
    description: 'Provision, cap, suspend, or reclaim idle engineering seats.',
  },
  {
    id: 'statements:read',
    label: 'Accounting Statements',
    description: 'Generate SHA-256-signed quarterly and annual OPEX accounting packets.',
  },
  {
    id: 'settings:write',
    label: 'Update Preferences',
    description: 'Modify default dashboard lenses, FinOps thresholds, and digest preferences.',
  },
];

export const DEFAULT_ACCOUNT_SETTINGS: AccountSettings = {
  default_dashboard: 'ops',
  default_rankings_lens: 'zenith',
  default_accounting_period: 'Q4',
  blended_eng_rate_usd: 110,
  target_waste_tax_alert_pct: 15.0,
  idle_seat_reclaim_days: 30,
  telemetry_contributor_opt_in: true,
  weekly_drift_digest: true,
};

export const SETTINGS_STORAGE_KEY = 'meowacc.account.settings.v1';

export const DEMO_AUTH_STATE: {
  session: AuthSessionState;
  sessions: SessionSummary[];
  tokens: ScopedTokenSummary[];
} = {
  session: {
    authenticated: true,
    account: {
      account_id: 'usr_demo8a4c210e',
      email: 'ops-lead@studio-preview.dev',
      display_name: 'Studio Ops Lead (Preview)',
      role: 'owner',
      active_org_id: 'org_preview_studio',
      org_ids: ['org_preview_studio', 'org_preview_fwd'],
      settings: { ...DEFAULT_ACCOUNT_SETTINGS },
      created_at: '2026-10-01T14:20:00Z',
      last_login_at: '2026-12-11T19:05:00Z',
    },
    active_org_id: 'org_preview_studio',
    role: 'owner',
    permissions: [
      'mcp:connect',
      'mcp:read',
      'telemetry:ingest',
      'rankings:pro',
      'ops:read',
      'ops:write',
      'seats:manage',
      'statements:read',
      'tokens:manage',
      'settings:write',
    ],
    workspaces: [
      {
        org_id: 'org_preview_studio',
        name: 'Northstar Product Studio',
        tier: 'studio',
        cost_center_code: 'GL-6420-AI',
        seat_limit: 15,
        active: true,
        tier_subscribed: true,
        subscription_status: 'active',
      },
      {
        org_id: 'org_preview_fwd',
        name: 'Enterprise Engineering',
        tier: 'enterprise',
        cost_center_code: 'GL-9010-FWD',
        seat_limit: 250,
        active: false,
        tier_subscribed: true,
        subscription_status: 'active',
      },
    ],
    session_id: 'sess_preview_local',
    tier_subscribed: true,
    subscription_status: 'active',
    onboarding_completed: true,
    onboarding_stage: 'complete',
  },
  sessions: [
    {
      session_id: 'sess_preview_local',
      active_org_id: 'org_preview_studio',
      device_label: 'macOS Safari · Studio Desk',
      created_at: '2026-12-11T19:05:00Z',
      expires_at: '2026-12-18T19:05:00Z',
      revoked_at: null,
      is_current: true,
    },
    {
      session_id: 'sess_preview_mbp',
      active_org_id: 'org_preview_fwd',
      device_label: 'macOS Chrome · CI Review Laptop',
      created_at: '2026-12-09T11:12:00Z',
      expires_at: '2026-12-16T11:12:00Z',
      revoked_at: null,
      is_current: false,
    },
  ],
  tokens: [
    {
      token_id: 'tok_preview_finops',
      org_id: 'org_preview_studio',
      label: 'Quarterly Bookkeeping Packet Reader',
      role: 'owner',
      scopes: ['ops:read', 'statements:read'],
      created_at: '2026-12-02T16:30:00Z',
      expires_at: '2027-03-02T16:30:00Z',
      revoked_at: null,
    },
  ],
};
