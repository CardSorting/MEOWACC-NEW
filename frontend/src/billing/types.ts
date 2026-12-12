// [LAYER: UI]
import type { AccountTier } from '@/auth/types';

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
  pro_desk_rankings: boolean;
  can_manage_seats: boolean;
  can_manage_budgets: boolean;
  can_view_statements: boolean;
  can_rotate_desk_key: boolean;
  org_guardrails_enforced: boolean;
}

export type BillingInterval = 'monthly' | 'annual';

export type SubscriptionBillingStatus =
  | 'unsubscribed'
  | 'free'
  | 'active'
  | 'trialing'
  | 'past_due'
  | 'paused'
  | 'canceled'
  | 'incomplete'
  | 'unpaid';

export interface BillingPlanCatalogItem {
  tier: AccountTier;
  code: string;
  name: string;
  tagline: string;
  monthly_price_cents: number;
  annual_monthly_price_cents: number;
  annual_total_cents: number;
  annual_savings_cents: number;
  byok_markup_bps: number;
  comparison_label: string;
  badge?: string | null;
  highlighted: boolean;
  self_serve: boolean;
  cta_label: string;
  features: string[];
  native_permissions: NativeClientPermissions;
}

export interface IdeTcoSavingsComparison {
  tier: AccountTier;
  team_seats: number;
  annual: boolean;
  meow_monthly_cents: number;
  effective_per_seat_cents: number;
  legacy_per_seat_monthly_cents: number;
  legacy_tier_name: string;
  monthly_savings_cents: number;
  annual_savings_cents: number;
}

export interface StripeReadinessView {
  configured: boolean;
  mode: string;
  publishable_key_present: boolean;
  strict_stripe_billing?: boolean;
  webhook_secret_configured?: boolean;
  billing_portal_configured?: boolean;
  prices_configured?: Record<string, boolean>;
  platform_account_id?: string | null;
  charges_enabled?: boolean | null;
}

export interface BillingPlansResponse {
  plans: BillingPlanCatalogItem[];
  tco_benchmark_example: IdeTcoSavingsComparison;
  stripe: StripeReadinessView;
}

export interface OrgBillingRecord {
  org_id: string;
  stripe_customer_id?: string | null;
  stripe_subscription_id?: string | null;
  stripe_price_id?: string | null;
  plan_tier: AccountTier;
  billing_interval: BillingInterval;
  subscription_status: SubscriptionBillingStatus;
  current_period_end?: string | null;
  cancel_at_period_end: boolean;
  promo_code?: string | null;
  updated_at: string;
}

export interface BillingInvoiceRecord {
  invoice_id: string;
  org_id: string;
  stripe_subscription_id?: string | null;
  plan_tier: AccountTier;
  billing_interval: BillingInterval;
  status: string;
  amount_due_cents: number;
  amount_paid_cents: number;
  currency: string;
  description?: string | null;
  hosted_invoice_url?: string | null;
  period_start?: string | null;
  period_end?: string | null;
  created_at: string;
}

export interface OrgBillingSummary {
  org_id: string;
  org_name: string;
  cost_center_code: string;
  seats_used: number;
  seat_limit: number;
  billing: OrgBillingRecord;
  plan: BillingPlanCatalogItem;
  native_permissions: NativeClientPermissions;
  tco_savings: IdeTcoSavingsComparison;
  invoices: BillingInvoiceRecord[];
  stripe: StripeReadinessView;
}

export interface BillingCheckoutSession {
  session_id: string;
  org_id: string;
  target_tier: AccountTier;
  billing_interval: BillingInterval;
  promo_code?: string | null;
  base_amount_cents: number;
  discount_cents: number;
  final_amount_cents: number;
  currency: string;
  mode: string;
  status: string;
  checkout_url: string;
  success_url: string;
  cancel_url: string;
  created_at: string;
  completed_at?: string | null;
}

export interface SubscribePlanResponse {
  activated: boolean;
  requires_checkout: boolean;
  subscription_status: string;
  plan_tier: AccountTier;
  billing_interval: BillingInterval;
  checkout_url?: string | null;
  session_id?: string | null;
  mode?: string | null;
  amount_cents?: number | null;
  summary?: OrgBillingSummary | null;
}

export interface BillingSessionUrlResponse {
  url: string;
  session_id: string;
  mode: string;
  summary?: OrgBillingSummary | null;
}
