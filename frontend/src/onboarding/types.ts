// [LAYER: UI]
import type { AccountTier, SeatRole } from '@/auth/types';

export type OnboardingStage = 'account' | 'workspace' | 'complete';

export interface NativeClientPermissions {
  tier: AccountTier;
  tier_label: string;
  seat_limit: number;
  max_concurrent_workspaces: number;
  allowed_postures: string[];
  agent_swarm_enabled: boolean;
  specialist_teams_enabled: boolean;
  critical_review_enabled: boolean;
  swarm_radar_enabled: boolean;
  studio_projects_enabled?: boolean;
  studio_bots_enabled?: boolean;
  overlay_enabled?: boolean;
  pro_desk_rankings: boolean;
  can_manage_seats: boolean;
  can_manage_budgets: boolean;
  can_view_statements: boolean;
  can_rotate_desk_key: boolean;
  org_guardrails_enforced: boolean;
}

export interface SignupAttribution {
  ref_code?: string;
  utm_source?: string;
  utm_medium?: string;
  utm_campaign?: string;
  utm_content?: string;
  utm_term?: string;
}

export interface OnboardingDraft {
  step: 1 | 2;
  email?: string;
  displayName?: string;
  workspaceName?: string;
  costCenterCode?: string;
  monthlyBudgetUsd?: number;
  finopsEnabled?: boolean;
  archetype?: string;
  attribution?: SignupAttribution;
}

export interface WorkspaceArchetypePreset {
  id: string;
  label: string;
  tagline: string;
  recommended_tier: AccountTier;
  default_cost_center: string;
  default_monthly_budget_usd: number;
  default_department: string;
}

export interface OnboardingStatusResponse {
  stage: OnboardingStage;
  tier_subscribed: boolean;
  subscription_status: string;
  onboarding_completed: boolean;
  plan_tier: AccountTier;
  billing_interval?: string;
  org_id: string;
  org_name: string;
  finops_enabled?: boolean;
  cost_center_code: string;
  monthly_budget_usd: number;
  seats_used: number;
  seat_limit: number;
  archetype?: string | null;
  native_permissions: NativeClientPermissions;
  archetypes: WorkspaceArchetypePreset[];
}

export interface CompleteOnboardingPayload {
  workspace_name?: string;
  archetype?: string;
  cost_center_code?: string;
  monthly_budget_usd?: number;
  finops_enabled?: boolean;
  skip_finops?: boolean;
  initial_teammate_handle?: string;
  initial_teammate_role?: SeatRole;
  initial_teammate_department?: string;
}
