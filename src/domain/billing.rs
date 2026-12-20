// [LAYER: DOMAIN]
//! Pure MEOW/ACC subscription tier catalog, annual/monthly pricing, TCO savings math,
//! promo-code evaluation, Stripe subscription/checkout/invoice records (0% I/O).

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::orgs::{AccountTier, NativeClientPermissions, SeatRole};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BillingInterval {
    #[default]
    Monthly,
    Annual,
}

impl BillingInterval {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Monthly => "monthly",
            Self::Annual => "annual",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "monthly" | "month" => Some(Self::Monthly),
            "annual" | "annually" | "year" | "yearly" => Some(Self::Annual),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionBillingStatus {
    #[default]
    Unsubscribed,
    Free,
    Active,
    Trialing,
    PastDue,
    Paused,
    Canceled,
    Incomplete,
    Unpaid,
}

impl SubscriptionBillingStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unsubscribed => "unsubscribed",
            Self::Free => "free",
            Self::Active => "active",
            Self::Trialing => "trialing",
            Self::PastDue => "past_due",
            Self::Paused => "paused",
            Self::Canceled => "canceled",
            Self::Incomplete => "incomplete",
            Self::Unpaid => "unpaid",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "unsubscribed" | "none" | "" => Self::Unsubscribed,
            "free" => Self::Free,
            "active" => Self::Active,
            "trialing" => Self::Trialing,
            "past_due" => Self::PastDue,
            "paused" => Self::Paused,
            "canceled" | "cancelled" => Self::Canceled,
            "incomplete" | "incomplete_expired" => Self::Incomplete,
            "unpaid" => Self::Unpaid,
            _ => Self::Unsubscribed,
        }
    }

    pub fn is_paid_entitled(self) -> bool {
        matches!(self, Self::Active | Self::Trialing | Self::PastDue)
    }

    pub fn is_active_or_free(self) -> bool {
        matches!(
            self,
            Self::Free | Self::Active | Self::Trialing | Self::PastDue
        )
    }
}

pub fn tier_rank(tier: AccountTier) -> u8 {
    match tier {
        AccountTier::Solo => 0,
        AccountTier::Native => 1,
        AccountTier::Studio => 2,
        AccountTier::Enterprise => 3,
    }
}

pub fn parse_plan_code_or_tier(raw: &str) -> Option<AccountTier> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "solo" | "classic" | "vscode" | "starter" | "free" | "maker" => Some(AccountTier::Solo),
        "native" | "mac" | "cockpit" | "pro" | "plus" => Some(AccountTier::Native),
        "studio" | "small_studio" | "team" | "growth" => Some(AccountTier::Studio),
        "enterprise" | "org" | "scale" => Some(AccountTier::Enterprise),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BillingPlanCatalogItem {
    pub tier: AccountTier,
    pub code: String,
    pub name: String,
    pub tagline: String,
    pub monthly_price_cents: i64,
    pub annual_monthly_price_cents: i64,
    pub annual_total_cents: i64,
    pub annual_savings_cents: i64,
    pub byok_markup_bps: u32,
    pub comparison_label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge: Option<String>,
    pub highlighted: bool,
    pub self_serve: bool,
    pub cta_label: String,
    pub features: Vec<String>,
    pub native_permissions: NativeClientPermissions,
}

impl BillingPlanCatalogItem {
    pub fn charge_amount_cents(&self, interval: BillingInterval) -> i64 {
        match interval {
            BillingInterval::Monthly => self.monthly_price_cents,
            BillingInterval::Annual => self.annual_total_cents,
        }
    }
}

pub fn billing_plan_for_tier(tier: AccountTier) -> BillingPlanCatalogItem {
    let perms = tier.native_permissions(SeatRole::Owner, false);
    match tier {
        AccountTier::Solo => BillingPlanCatalogItem {
            tier,
            code: "solo".to_string(),
            name: "Classic".to_string(),
            tagline: "MEOWACC-VS for VS Code & CLI — free forever on your own computer."
                .to_string(),
            monthly_price_cents: 0,
            annual_monthly_price_cents: 0,
            annual_total_cents: 0,
            annual_savings_cents: 0,
            byok_markup_bps: 0,
            comparison_label: "vs Restricted AI IDE trials — zero card, zero lock-in".to_string(),
            badge: Some("FREE FOREVER".to_string()),
            highlighted: false,
            self_serve: true,
            cta_label: "Start Free Classic ($0)".to_string(),
            features: vec![
                "MEOWACC-VS extension (LUMI sidebar + 11-tab Sovereign Studio) & CLI".to_string(),
                "Built-in free models + 0% markup on 65+ BYOK keys & your own subscriptions"
                    .to_string(),
                "Full HEAV3NS-MICRO Rust engine: REWIND checkpoints, SPIDER & BROCCOLI".to_string(),
                "Plan, Ask & Accept-Edits postures — zero GL or FinOps setup required".to_string(),
            ],
            native_permissions: perms,
        },
        AccountTier::Native => BillingPlanCatalogItem {
            tier,
            code: "native".to_string(),
            name: "Native".to_string(),
            tagline: "The signed Swift/AppKit macOS cockpit — craft-funded with 0% token markup."
                .to_string(),
            monthly_price_cents: 1_000,
            annual_monthly_price_cents: 800,
            annual_total_cents: 9_600,
            annual_savings_cents: 2_400,
            byok_markup_bps: 0,
            comparison_label: "vs Cursor Pro ($20/mo) & Capy Lite ($20/mo) — save 50–60%"
                .to_string(),
            badge: Some("MOST POPULAR".to_string()),
            highlighted: true,
            self_serve: true,
            cta_label: "Get Native Mac ($8/mo)".to_string(),
            features: vec![
                "Signed, notarized macOS Swift/AppKit cockpit (MEOWACC) + Sparkle auto-updates"
                    .to_string(),
                "Up to 4 concurrent native Mac Pods — zero Electron overhead".to_string(),
                "Agent Swarm (Legion), Auto-Review posture & Double-Wrapped Computer Use"
                    .to_string(),
                "Pro Desk live rankings + funds Apple notarization & 65-provider maintenance"
                    .to_string(),
            ],
            native_permissions: perms,
        },
        AccountTier::Studio => BillingPlanCatalogItem {
            tier,
            code: "studio".to_string(),
            name: "Small Studio".to_string(),
            tagline: "One flat org license for up to 15 seats — includes Native Mac for everyone."
                .to_string(),
            monthly_price_cents: 4_900,
            annual_monthly_price_cents: 3_900,
            annual_total_cents: 46_800,
            annual_savings_cents: 12_000,
            byok_markup_bps: 0,
            comparison_label: "vs Per-Seat AI IDE Teams ($39/seat/mo = $585/mo for 15 seats)"
                .to_string(),
            badge: Some("FLAT TEAM".to_string()),
            highlighted: false,
            self_serve: true,
            cta_label: "Upgrade to Small Studio".to_string(),
            features: vec![
                "Up to 15 seats ($2.60/seat/mo at capacity) & 6 concurrent Mac windows"
                    .to_string(),
                "Shared Specialist Teams, Swarm Radar & Org Cost Analyzer".to_string(),
                "0% BYOK markup across all 65+ providers & team subscriptions".to_string(),
                "Advisory spend alerts, idle-seat reclaim & SHA-256 quarterly GL statements"
                    .to_string(),
            ],
            native_permissions: perms,
        },
        AccountTier::Enterprise => BillingPlanCatalogItem {
            tier,
            code: "enterprise".to_string(),
            name: "Enterprise".to_string(),
            tagline:
                "Flat org-wide license for up to 250 seats — zero per-seat tax or sales lock-in."
                    .to_string(),
            monthly_price_cents: 29_900,
            annual_monthly_price_cents: 24_900,
            annual_total_cents: 298_800,
            annual_savings_cents: 60_000,
            byok_markup_bps: 0,
            comparison_label: "vs Legacy Enterprise AI Contracts ($49/seat/mo = $12,250/mo)"
                .to_string(),
            badge: Some("FULL GOVERNANCE".to_string()),
            highlighted: false,
            self_serve: true,
            cta_label: "Launch Enterprise".to_string(),
            features: vec![
                "Up to 250 seats ($1.00/seat/mo at capacity) & 32 concurrent Mac workspaces"
                    .to_string(),
                "All 5 execution postures including Full Access + Critical Review".to_string(),
                "Read-only Finance auditor seats & multi-department GL cost centers".to_string(),
                "Cryptographically signed annual/quarterly accounting packets & priority SLA"
                    .to_string(),
            ],
            native_permissions: perms,
        },
    }
}

pub fn list_billing_plans() -> Vec<BillingPlanCatalogItem> {
    vec![
        billing_plan_for_tier(AccountTier::Solo),
        billing_plan_for_tier(AccountTier::Native),
        billing_plan_for_tier(AccountTier::Studio),
        billing_plan_for_tier(AccountTier::Enterprise),
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromoCodeOffer {
    pub code: String,
    pub label: String,
    pub discount_bps: u32,
    pub applies_to_tier: Option<AccountTier>,
}

/// Evaluates known self-serve promotional codes (pure, zero-I/O).
pub fn resolve_promo_code(raw: &str, target_tier: AccountTier) -> Option<PromoCodeOffer> {
    let clean = raw.trim().to_ascii_uppercase();
    if clean.is_empty() {
        return None;
    }
    let offer = match clean.as_str() {
        "MEOWFOUNDER" => PromoCodeOffer {
            code: clean,
            label: "Founder 25% First Cycle Discount".to_string(),
            discount_bps: 2_500,
            applies_to_tier: None,
        },
        "NATIVE20" => PromoCodeOffer {
            code: clean,
            label: "Native Mac 20% Launch Discount".to_string(),
            discount_bps: 2_000,
            applies_to_tier: Some(AccountTier::Native),
        },
        "STUDIO20" => PromoCodeOffer {
            code: clean,
            label: "Small Studio 20% Launch Discount".to_string(),
            discount_bps: 2_000,
            applies_to_tier: Some(AccountTier::Studio),
        },
        "HEAV3NSVIP" => PromoCodeOffer {
            code: clean,
            label: "HEAV3NS VIP 30% Partner Credit".to_string(),
            discount_bps: 3_000,
            applies_to_tier: None,
        },
        _ => return None,
    };
    if let Some(req_tier) = offer.applies_to_tier {
        if req_tier != target_tier {
            return None;
        }
    }
    Some(offer)
}

pub fn apply_promo_discount_cents(base_cents: i64, discount_bps: u32) -> (i64, i64) {
    if base_cents <= 0 || discount_bps == 0 {
        return (base_cents.max(0), 0);
    }
    let capped_bps = discount_bps.min(10_000) as i128;
    let discount = ((base_cents as i128).saturating_mul(capped_bps) + 5_000) / 10_000;
    let discount_i64 = (discount as i64).min(base_cents);
    (base_cents.saturating_sub(discount_i64), discount_i64)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdeTcoSavingsComparison {
    pub tier: AccountTier,
    pub team_seats: usize,
    pub annual: bool,
    pub meow_monthly_cents: i64,
    pub effective_per_seat_cents: i64,
    pub legacy_per_seat_monthly_cents: i64,
    pub legacy_tier_name: String,
    pub monthly_savings_cents: i64,
    pub annual_savings_cents: i64,
}

/// Compares MEOW/ACC flat-org pricing against legacy per-seat AI IDE contracts.
pub fn estimate_ide_tco_savings(
    tier: AccountTier,
    team_seats: usize,
    annual: bool,
) -> IdeTcoSavingsComparison {
    let seats = team_seats.clamp(1, 250);
    let plan = billing_plan_for_tier(tier);
    let meow_monthly_cents = if annual {
        plan.annual_monthly_price_cents
    } else {
        plan.monthly_price_cents
    };
    let effective_per_seat_cents = meow_monthly_cents / (seats as i64);

    let (legacy_tier_name, legacy_seat_cents) = match tier {
        AccountTier::Solo | AccountTier::Native => {
            ("Cursor Pro / Capy Lite ($20/seat/mo)", 2_000i64)
        }
        AccountTier::Studio => ("Per-Seat AI IDE Business ($39/seat/mo)", 3_900i64),
        AccountTier::Enterprise => ("Legacy Enterprise AI Contract ($49/seat/mo)", 4_900i64),
    };
    let legacy_per_seat_monthly_cents = legacy_seat_cents.saturating_mul(seats as i64);
    let monthly_savings_cents = legacy_per_seat_monthly_cents
        .saturating_sub(meow_monthly_cents)
        .max(0);

    IdeTcoSavingsComparison {
        tier,
        team_seats: seats,
        annual,
        meow_monthly_cents,
        effective_per_seat_cents,
        legacy_per_seat_monthly_cents,
        legacy_tier_name: legacy_tier_name.to_string(),
        monthly_savings_cents,
        annual_savings_cents: monthly_savings_cents.saturating_mul(12),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrgBillingRecord {
    pub org_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stripe_customer_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stripe_subscription_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stripe_price_id: Option<String>,
    pub plan_tier: AccountTier,
    pub billing_interval: BillingInterval,
    pub subscription_status: SubscriptionBillingStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_period_end: Option<DateTime<Utc>>,
    #[serde(default)]
    pub cancel_at_period_end: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promo_code: Option<String>,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archetype: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_event_created: Option<i64>,
    pub updated_at: DateTime<Utc>,
}

impl OrgBillingRecord {
    pub fn default_for_org(org_id: impl Into<String>, tier: AccountTier) -> Self {
        let status = match tier {
            AccountTier::Solo => SubscriptionBillingStatus::Free,
            AccountTier::Native | AccountTier::Studio | AccountTier::Enterprise => {
                SubscriptionBillingStatus::Active
            }
        };
        Self {
            org_id: org_id.into(),
            stripe_customer_id: None,
            stripe_subscription_id: None,
            stripe_price_id: None,
            plan_tier: tier,
            billing_interval: BillingInterval::Monthly,
            subscription_status: status,
            current_period_end: None,
            cancel_at_period_end: false,
            promo_code: None,
            onboarding_completed: true,
            archetype: None,
            last_event_created: None,
            updated_at: Utc::now(),
        }
    }

    /// Initial GALXAI fail-closed record for staged onboarding (`Account -> Plan -> Workspace`):
    /// account starts unsubscribed on Solo until the user explicitly activates Solo ($0) or completes checkout.
    pub fn pending_onboarding(org_id: impl Into<String>) -> Self {
        Self {
            org_id: org_id.into(),
            stripe_customer_id: None,
            stripe_subscription_id: None,
            stripe_price_id: None,
            plan_tier: AccountTier::Solo,
            billing_interval: BillingInterval::Annual,
            subscription_status: SubscriptionBillingStatus::Unsubscribed,
            current_period_end: None,
            cancel_at_period_end: false,
            promo_code: None,
            onboarding_completed: false,
            archetype: None,
            last_event_created: None,
            updated_at: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnboardingStage {
    Account,
    Plan,
    Workspace,
    Complete,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceArchetypePreset {
    pub id: String,
    pub label: String,
    pub tagline: String,
    pub recommended_tier: AccountTier,
    pub default_cost_center: String,
    pub default_monthly_budget_usd: u32,
    pub default_department: String,
}

pub fn list_workspace_archetypes() -> Vec<WorkspaceArchetypePreset> {
    vec![
        WorkspaceArchetypePreset {
            id: "solo_hacker".to_string(),
            label: "Classic Maker (VS Code)".to_string(),
            tagline: "Free forever in MEOWACC-VS & CLI with 0% BYOK markup — zero FinOps setup."
                .to_string(),
            recommended_tier: AccountTier::Solo,
            default_cost_center: "PERSONAL".to_string(),
            default_monthly_budget_usd: 0,
            default_department: "Personal Engineering".to_string(),
        },
        WorkspaceArchetypePreset {
            id: "native_pilot".to_string(),
            label: "Native Mac Pilot".to_string(),
            tagline: "Signed Swift/AppKit cockpit ($8/mo annual), 4 Mac Pods, Agent Swarm & Computer Use."
                .to_string(),
            recommended_tier: AccountTier::Native,
            default_cost_center: "PERSONAL".to_string(),
            default_monthly_budget_usd: 0,
            default_department: "Personal Engineering".to_string(),
        },
        WorkspaceArchetypePreset {
            id: "product_studio".to_string(),
            label: "Product Studio".to_string(),
            tagline: "Up to 15 engineers with Agent Swarm, Swarm Radar & quarterly GL statements."
                .to_string(),
            recommended_tier: AccountTier::Studio,
            default_cost_center: "GL-6420-ENG".to_string(),
            default_monthly_budget_usd: 2_500,
            default_department: "Core Product".to_string(),
        },
        WorkspaceArchetypePreset {
            id: "ai_agency".to_string(),
            label: "AI Agency & Consultancy".to_string(),
            tagline: "Client cost-center chargebacks, idle-seat reclamation & model ROI tracking."
                .to_string(),
            recommended_tier: AccountTier::Studio,
            default_cost_center: "GL-6450-CLIENT".to_string(),
            default_monthly_budget_usd: 4_000,
            default_department: "Client Delivery".to_string(),
        },
        WorkspaceArchetypePreset {
            id: "enterprise_org".to_string(),
            label: "Enterprise Engineering".to_string(),
            tagline: "Up to 250 seats, Critical Review, Finance auditor seats & audit chains."
                .to_string(),
            recommended_tier: AccountTier::Enterprise,
            default_cost_center: "GL-6400-ENT".to_string(),
            default_monthly_budget_usd: 18_000,
            default_department: "Platform Engineering".to_string(),
        },
    ]
}

#[derive(Debug, Clone, Deserialize)]
pub struct CompleteOnboardingRequest {
    #[serde(default)]
    pub workspace_name: Option<String>,
    #[serde(default)]
    pub archetype: Option<String>,
    #[serde(default)]
    pub cost_center_code: Option<String>,
    #[serde(default)]
    pub monthly_budget_usd: Option<f64>,
    #[serde(default)]
    pub finops_enabled: Option<bool>,
    #[serde(default)]
    pub skip_finops: bool,
    #[serde(default)]
    pub initial_teammate_handle: Option<String>,
    #[serde(default)]
    pub initial_teammate_role: Option<SeatRole>,
    #[serde(default)]
    pub initial_teammate_department: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnboardingStatusResponse {
    pub stage: OnboardingStage,
    pub tier_subscribed: bool,
    pub subscription_status: SubscriptionBillingStatus,
    pub onboarding_completed: bool,
    pub plan_tier: AccountTier,
    pub billing_interval: BillingInterval,
    pub org_id: String,
    pub org_name: String,
    #[serde(default)]
    pub finops_enabled: bool,
    pub cost_center_code: String,
    pub monthly_budget_usd: f64,
    pub seats_used: usize,
    pub seat_limit: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archetype: Option<String>,
    pub native_permissions: NativeClientPermissions,
    pub archetypes: Vec<WorkspaceArchetypePreset>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BillingCheckoutSession {
    pub session_id: String,
    pub org_id: String,
    pub target_tier: AccountTier,
    pub billing_interval: BillingInterval,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promo_code: Option<String>,
    pub base_amount_cents: i64,
    pub discount_cents: i64,
    pub final_amount_cents: i64,
    pub currency: String,
    pub mode: String,
    pub status: String,
    pub checkout_url: String,
    pub success_url: String,
    pub cancel_url: String,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BillingInvoiceRecord {
    pub invoice_id: String,
    pub org_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stripe_subscription_id: Option<String>,
    pub plan_tier: AccountTier,
    pub billing_interval: BillingInterval,
    pub status: String,
    pub amount_due_cents: i64,
    pub amount_paid_cents: i64,
    pub currency: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hosted_invoice_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period_start: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period_end: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BillingWebhookEventRecord {
    pub event_id: String,
    pub event_type: String,
    pub livemode: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub processed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StripeReadinessView {
    pub configured: bool,
    pub mode: String,
    pub publishable_key_present: bool,
    #[serde(default)]
    pub strict_stripe_billing: bool,
    #[serde(default)]
    pub webhook_secret_configured: bool,
    #[serde(default)]
    pub billing_portal_configured: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub prices_configured: BTreeMap<String, bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform_account_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charges_enabled: Option<bool>,
}

impl StripeReadinessView {
    /// Minimal public-safe view for unauthenticated `/api/billing/plans`.
    pub fn redacted(&self) -> Self {
        Self {
            configured: self.configured,
            mode: self.mode.clone(),
            publishable_key_present: self.publishable_key_present,
            strict_stripe_billing: self.strict_stripe_billing,
            webhook_secret_configured: false,
            billing_portal_configured: false,
            prices_configured: BTreeMap::new(),
            platform_account_id: None,
            charges_enabled: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillingPlansResponse {
    pub plans: Vec<BillingPlanCatalogItem>,
    pub tco_benchmark_example: IdeTcoSavingsComparison,
    pub stripe: StripeReadinessView,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrgBillingSummary {
    pub org_id: String,
    pub org_name: String,
    pub cost_center_code: String,
    pub seats_used: usize,
    pub seat_limit: usize,
    pub billing: OrgBillingRecord,
    pub plan: BillingPlanCatalogItem,
    pub native_permissions: NativeClientPermissions,
    pub tco_savings: IdeTcoSavingsComparison,
    pub invoices: Vec<BillingInvoiceRecord>,
    pub stripe: StripeReadinessView,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SubscribePlanRequest {
    pub plan: String,
    #[serde(default)]
    pub interval: BillingInterval,
    #[serde(default)]
    pub promo_code: Option<String>,
    #[serde(default)]
    pub success_url: Option<String>,
    #[serde(default)]
    pub cancel_url: Option<String>,
    /// When true on Solo Maker ($0/mo), finishes onboarding immediately without requiring
    /// FinOps GL codes or monthly spend caps (FinOps stays opt-in from /ops or /settings).
    #[serde(default)]
    pub skip_finops: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscribePlanResponse {
    pub activated: bool,
    pub requires_checkout: bool,
    pub subscription_status: String,
    pub plan_tier: AccountTier,
    pub billing_interval: BillingInterval,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkout_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_cents: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<OrgBillingSummary>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SyncCheckoutSessionRequest {
    pub session_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChangeSubscriptionPlanRequest {
    pub plan: String,
    #[serde(default)]
    pub interval: BillingInterval,
    #[serde(default)]
    pub promo_code: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreatePortalSessionRequest {
    #[serde(default)]
    pub return_url: Option<String>,
    #[serde(default)]
    pub flow: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillingSessionUrlResponse {
    pub url: String,
    pub session_id: String,
    pub mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<OrgBillingSummary>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_plans_align_with_native_seat_and_workspace_limits() {
        let plans = list_billing_plans();
        assert_eq!(plans.len(), 4);

        let solo = &plans[0];
        assert_eq!(solo.tier, AccountTier::Solo);
        assert_eq!(solo.monthly_price_cents, 0);
        assert_eq!(solo.native_permissions.seat_limit, 1);
        assert_eq!(solo.native_permissions.max_concurrent_workspaces, 2);

        let native = &plans[1];
        assert_eq!(native.tier, AccountTier::Native);
        assert_eq!(native.monthly_price_cents, 1_000);
        assert_eq!(native.annual_monthly_price_cents, 800);
        assert_eq!(native.annual_total_cents, 9_600);
        assert_eq!(native.annual_savings_cents, 2_400);
        assert_eq!(native.native_permissions.seat_limit, 1);
        assert_eq!(native.native_permissions.max_concurrent_workspaces, 4);
        assert!(native.native_permissions.agent_swarm_enabled);
        assert!(native.highlighted);

        let studio = &plans[2];
        assert_eq!(studio.tier, AccountTier::Studio);
        assert_eq!(studio.monthly_price_cents, 4_900);
        assert_eq!(studio.annual_monthly_price_cents, 3_900);
        assert_eq!(studio.annual_total_cents, 46_800);
        assert_eq!(studio.native_permissions.seat_limit, 15);

        let ent = &plans[3];
        assert_eq!(ent.tier, AccountTier::Enterprise);
        assert_eq!(ent.monthly_price_cents, 29_900);
        assert_eq!(ent.annual_monthly_price_cents, 24_900);
        assert_eq!(ent.native_permissions.seat_limit, 250);
        assert!(ent.native_permissions.critical_review_enabled);
    }

    #[test]
    fn tco_calculator_computes_exact_savings_vs_per_seat_ides() {
        let studio_10 = estimate_ide_tco_savings(AccountTier::Studio, 10, true);
        assert_eq!(studio_10.meow_monthly_cents, 3_900);
        assert_eq!(studio_10.legacy_per_seat_monthly_cents, 39_000);
        assert_eq!(studio_10.monthly_savings_cents, 35_100);
        assert_eq!(studio_10.annual_savings_cents, 421_200);
    }

    #[test]
    fn promo_code_discount_math_respects_tier_eligibility() {
        let studio_promo = resolve_promo_code("studio20", AccountTier::Studio).unwrap();
        assert_eq!(studio_promo.discount_bps, 2_000);
        let (final_c, disc_c) = apply_promo_discount_cents(46_800, studio_promo.discount_bps);
        assert_eq!(disc_c, 9_360);
        assert_eq!(final_c, 37_440);

        assert!(resolve_promo_code("studio20", AccountTier::Enterprise).is_none());
        assert!(resolve_promo_code("MEOWFOUNDER", AccountTier::Enterprise).is_some());
    }
}
