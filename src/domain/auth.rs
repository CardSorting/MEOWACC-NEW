// [LAYER: DOMAIN]
//! Pure platform authentication, session, scoped API token, workspace membership, and
//! account settings contracts (0% I/O). Adapted from GALXAI's authflow architecture.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::billing::{OnboardingStage, SubscriptionBillingStatus};
use crate::domain::orgs::{AccountTier, NativeClientPermissions, OrgAccount, SeatRole};

pub const CURRENT_TERMS_VERSION: &str = "2026.12";
pub const CURRENT_PRIVACY_VERSION: &str = "2026.12";
pub const CURRENT_TELEMETRY_POLICY_VERSION: &str = "2026.12";

pub const DEFAULT_PERMISSIONS_OWNER: &[&str] = &[
    "rankings:pro",
    "ops:read",
    "ops:write",
    "billing:write",
    "seats:manage",
    "statements:read",
    "tokens:manage",
    "settings:write",
    "telemetry:ingest",
    "entitlement:read",
    "mcp:connect",
    "mcp:read",
];

pub const DEFAULT_PERMISSIONS_FINANCE: &[&str] = &[
    "rankings:pro",
    "ops:read",
    "billing:write",
    "statements:read",
    "settings:write",
    "telemetry:ingest",
    "entitlement:read",
    "mcp:connect",
    "mcp:read",
];

pub const DEFAULT_PERMISSIONS_LEAD: &[&str] = &[
    "rankings:pro",
    "ops:read",
    "seats:manage",
    "statements:read",
    "tokens:manage",
    "settings:write",
    "telemetry:ingest",
    "entitlement:read",
    "mcp:connect",
    "mcp:read",
];

pub const DEFAULT_PERMISSIONS_ENGINEER: &[&str] = &[
    "rankings:pro",
    "ops:read",
    "settings:write",
    "telemetry:ingest",
    "entitlement:read",
    "mcp:connect",
    "mcp:read",
];

pub fn permissions_for_role(role: SeatRole) -> Vec<String> {
    let slice = match role {
        SeatRole::Owner => DEFAULT_PERMISSIONS_OWNER,
        SeatRole::Finance => DEFAULT_PERMISSIONS_FINANCE,
        SeatRole::Lead => DEFAULT_PERMISSIONS_LEAD,
        SeatRole::Engineer => DEFAULT_PERMISSIONS_ENGINEER,
    };
    slice.iter().map(|s| (*s).to_string()).collect()
}

pub fn all_valid_token_scopes() -> &'static [&'static str] {
    &[
        "rankings:pro",
        "ops:read",
        "ops:write",
        "billing:write",
        "seats:manage",
        "statements:read",
        "settings:write",
        "telemetry:ingest",
        "entitlement:read",
        "mcp:connect",
        "mcp:read",
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegalConsentRecord {
    pub terms_version: String,
    pub privacy_version: String,
    pub telemetry_policy_version: String,
    pub accepted_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccountSettings {
    pub default_dashboard: String,
    pub default_rankings_lens: String,
    pub default_accounting_period: String,
    pub blended_eng_rate_usd: u32,
    pub target_waste_tax_alert_pct: f64,
    pub idle_seat_reclaim_days: u32,
    pub telemetry_contributor_opt_in: bool,
    pub weekly_drift_digest: bool,
}

impl Default for AccountSettings {
    fn default() -> Self {
        Self {
            default_dashboard: "ops".to_string(),
            default_rankings_lens: "zenith".to_string(),
            default_accounting_period: "Q4".to_string(),
            blended_eng_rate_usd: 110,
            target_waste_tax_alert_pct: 15.0,
            idle_seat_reclaim_days: 30,
            telemetry_contributor_opt_in: true,
            weekly_drift_digest: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserAccount {
    pub account_id: String,
    pub email: String,
    pub display_name: String,
    #[serde(default, skip_serializing)]
    pub password_hash: String,
    pub role: SeatRole,
    pub active_org_id: String,
    pub org_ids: Vec<String>,
    pub settings: AccountSettings,
    #[serde(default)]
    pub legal_consent: Option<LegalConsentRecord>,
    pub created_at: DateTime<Utc>,
    pub last_login_at: DateTime<Utc>,
}

/// Durable snapshot representation preserving `password_hash` on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredUserAccount {
    pub account_id: String,
    pub email: String,
    pub display_name: String,
    pub password_hash: String,
    pub role: SeatRole,
    pub active_org_id: String,
    pub org_ids: Vec<String>,
    #[serde(default)]
    pub settings: AccountSettings,
    #[serde(default)]
    pub legal_consent: Option<LegalConsentRecord>,
    pub created_at: DateTime<Utc>,
    pub last_login_at: DateTime<Utc>,
}

impl From<UserAccount> for StoredUserAccount {
    fn from(u: UserAccount) -> Self {
        Self {
            account_id: u.account_id,
            email: u.email,
            display_name: u.display_name,
            password_hash: u.password_hash,
            role: u.role,
            active_org_id: u.active_org_id,
            org_ids: u.org_ids,
            settings: u.settings,
            legal_consent: u.legal_consent,
            created_at: u.created_at,
            last_login_at: u.last_login_at,
        }
    }
}

impl From<StoredUserAccount> for UserAccount {
    fn from(s: StoredUserAccount) -> Self {
        Self {
            account_id: s.account_id,
            email: s.email,
            display_name: s.display_name,
            password_hash: s.password_hash,
            role: s.role,
            active_org_id: s.active_org_id,
            org_ids: s.org_ids,
            settings: s.settings,
            legal_consent: s.legal_consent,
            created_at: s.created_at,
            last_login_at: s.last_login_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSession {
    pub session_id: String,
    pub token_hash: String,
    pub account_id: String,
    pub active_org_id: String,
    pub role: SeatRole,
    pub device_label: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummary {
    pub session_id: String,
    pub active_org_id: String,
    pub device_label: String,
    pub is_current: bool,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScopedApiToken {
    pub token_id: String,
    pub token_hash: String,
    pub account_id: String,
    pub org_id: String,
    pub label: String,
    pub role: SeatRole,
    pub scopes: Vec<String>,
    #[serde(default)]
    pub bound_seat_id: Option<String>,
    #[serde(default)]
    pub bound_install_hash: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScopedTokenSummary {
    pub token_id: String,
    pub org_id: String,
    pub label: String,
    pub role: SeatRole,
    pub scopes: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IssuedScopedTokenResponse {
    pub token_id: String,
    pub org_id: String,
    pub label: String,
    pub role: SeatRole,
    pub scopes: Vec<String>,
    /// Returned once at issuance time; stored only as SHA-256 on disk.
    pub bearer_token: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceSummary {
    pub org_id: String,
    pub name: String,
    pub tier: AccountTier,
    pub cost_center_code: String,
    pub seat_limit: usize,
    pub active: bool,
    #[serde(default)]
    pub finops_enabled: bool,
    #[serde(default)]
    pub tier_subscribed: bool,
    #[serde(default)]
    pub subscription_status: SubscriptionBillingStatus,
}

#[derive(Debug, Clone)]
pub struct AuthPrincipal {
    pub account_id: String,
    pub email: String,
    pub display_name: String,
    pub active_org_id: String,
    pub role: SeatRole,
    pub permissions: Vec<String>,
    pub session_id: Option<String>,
    pub token_id: Option<String>,
    pub bound_seat_id: Option<String>,
    pub bound_install_hash: Option<String>,
    pub is_cookie_auth: bool,
}

/// Authoritative per-tier MCP quotas & capability entitlements (`Solo`, `Studio`, `Enterprise`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpTierLimits {
    pub tier: AccountTier,
    pub tier_label: String,
    pub max_batch_turns: usize,
    pub requests_per_minute: u32,
    pub seat_limit: usize,
    pub org_seat_attribution: bool,
    pub pro_desk_queries: bool,
}

impl McpTierLimits {
    pub fn for_tier(tier: AccountTier) -> Self {
        match tier {
            AccountTier::Solo => Self {
                tier,
                tier_label: tier.label().to_string(),
                max_batch_turns: 25,
                requests_per_minute: 60,
                seat_limit: tier.default_seat_limit(),
                org_seat_attribution: false,
                pro_desk_queries: false,
            },
            AccountTier::Native => Self {
                tier,
                tier_label: tier.label().to_string(),
                max_batch_turns: 60,
                requests_per_minute: 180,
                seat_limit: tier.default_seat_limit(),
                org_seat_attribution: false,
                pro_desk_queries: true,
            },
            AccountTier::Studio => Self {
                tier,
                tier_label: tier.label().to_string(),
                max_batch_turns: 100,
                requests_per_minute: 300,
                seat_limit: tier.default_seat_limit(),
                org_seat_attribution: true,
                pro_desk_queries: true,
            },
            AccountTier::Enterprise => Self {
                tier,
                tier_label: tier.label().to_string(),
                max_batch_turns: 100,
                requests_per_minute: 1200,
                seat_limit: tier.default_seat_limit(),
                org_seat_attribution: true,
                pro_desk_queries: true,
            },
        }
    }
}

/// Authenticated MCP caller identity with verified workspace tier & billing status attached.
#[derive(Debug, Clone, Serialize)]
pub struct McpAuthContext {
    pub account_id: String,
    pub display_name: String,
    pub org_id: String,
    pub org_name: String,
    pub tier: AccountTier,
    pub subscription_status: SubscriptionBillingStatus,
    pub tier_subscribed: bool,
    pub role: SeatRole,
    pub scopes: Vec<String>,
    pub token_id: Option<String>,
    pub session_id: Option<String>,
    pub bound_seat_id: Option<String>,
    pub limits: McpTierLimits,
}

impl McpAuthContext {
    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes.iter().any(|s| s == scope)
    }

    pub fn can_connect_mcp(&self) -> bool {
        self.has_scope("mcp:connect")
            || self.has_scope("mcp:read")
            || self.has_scope("telemetry:ingest")
            || self.has_scope("rankings:pro")
    }

    pub fn can_ingest_telemetry(&self) -> bool {
        self.has_scope("telemetry:ingest") || self.has_scope("mcp:connect")
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AuthSessionResponse {
    pub account: UserAccount,
    pub active_org: OrgAccount,
    pub workspaces: Vec<WorkspaceSummary>,
    pub role: SeatRole,
    pub permissions: Vec<String>,
    pub session_id: String,
    pub expires_at: DateTime<Utc>,
    pub bearer_token: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initial_org_desk_key: Option<String>,
    pub tier_subscribed: bool,
    pub subscription_status: SubscriptionBillingStatus,
    pub onboarding_completed: bool,
    pub onboarding_stage: OnboardingStage,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SignupRequest {
    pub email: String,
    pub display_name: String,
    pub password: String,
    #[serde(default)]
    pub workspace_name: Option<String>,
    #[serde(default = "default_signup_tier")]
    pub tier: AccountTier,
    #[serde(default)]
    pub cost_center_code: Option<String>,
    #[serde(default)]
    pub monthly_budget_usd: Option<f64>,
    /// GALXAI 3-stage onboarding mode: creates the account unsubscribed on Solo so
    /// Stage 2 (`/onboarding/plan`) enforces explicit Solo ($0) or paid Checkout activation.
    #[serde(default)]
    pub defer_tier_activation: bool,
}

fn default_signup_tier() -> AccountTier {
    AccountTier::Studio
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
    #[serde(default)]
    pub org_id: Option<String>,
    #[serde(default)]
    pub device_label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SwitchWorkspaceRequest {
    pub org_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateProfileRequest {
    pub display_name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateSettingsRequest {
    #[serde(default)]
    pub default_dashboard: Option<String>,
    #[serde(default)]
    pub default_rankings_lens: Option<String>,
    #[serde(default)]
    pub default_accounting_period: Option<String>,
    #[serde(default)]
    pub blended_eng_rate_usd: Option<u32>,
    #[serde(default)]
    pub target_waste_tax_alert_pct: Option<f64>,
    #[serde(default)]
    pub idle_seat_reclaim_days: Option<u32>,
    #[serde(default)]
    pub telemetry_contributor_opt_in: Option<bool>,
    #[serde(default)]
    pub weekly_drift_digest: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateScopedTokenRequest {
    pub label: String,
    #[serde(default)]
    pub scopes: Option<Vec<String>>,
    #[serde(default)]
    pub expires_in_days: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RevokeTokenRequest {
    pub token_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RevokeSessionRequest {
    pub session_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceAuthStartRequest {
    #[serde(default)]
    pub client_name: Option<String>,
    #[serde(default)]
    pub app_version: Option<String>,
    #[serde(default)]
    pub os_family: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
    /// Optional auth provider hint (e.g. `"google"` to kick off Google OAuth and return
    /// directly to `/auth/device?code=...` once authenticated).
    #[serde(default)]
    pub provider: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeviceAuthStartResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in_secs: u64,
    pub interval_secs: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_provider: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceAuthApproveRequest {
    pub user_code: String,
    #[serde(default)]
    pub org_id: Option<String>,
    #[serde(default)]
    pub seat_handle: Option<String>,
    pub accept_terms: bool,
    pub accept_privacy: bool,
    pub accept_telemetry_policy: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceAuthPollRequest {
    pub device_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceBindingManifest {
    pub bearer_token: String,
    pub token_id: String,
    pub account_id: String,
    pub email: String,
    pub display_name: String,
    pub org_id: String,
    pub org_name: String,
    pub plan_tier: AccountTier,
    #[serde(default)]
    pub subscription_status: String,
    #[serde(default)]
    pub billing_interval: String,
    #[serde(default)]
    pub tier_subscribed: bool,
    #[serde(default)]
    pub native_desktop_entitled: bool,
    #[serde(default)]
    pub upgrade_url: String,
    pub cost_center_code: String,
    pub seat_id: String,
    pub seat_handle: String,
    pub seat_role: SeatRole,
    pub seat_status: String,
    pub client_install_hash: String,
    pub monthly_budget_cap_usd: Option<f64>,
    pub telemetry_opt_in: bool,
    pub legal_consent: LegalConsentRecord,
    pub native_permissions: NativeClientPermissions,
    pub workspaces: Vec<WorkspaceSummary>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeviceAuthPollResponse {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binding: Option<DeviceBindingManifest>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClientEnrollRequest {
    #[serde(default = "default_enroll_mode")]
    pub mode: String,
    pub email: String,
    pub password: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub workspace_name: Option<String>,
    #[serde(default)]
    pub org_id: Option<String>,
    #[serde(default)]
    pub tier: Option<AccountTier>,
    #[serde(default)]
    pub cost_center_code: Option<String>,
    #[serde(default)]
    pub monthly_budget_usd: Option<f64>,
    #[serde(default)]
    pub device_label: Option<String>,
    pub accept_terms: bool,
    pub accept_privacy: bool,
    pub accept_telemetry_policy: bool,
}

fn default_enroll_mode() -> String {
    "login".to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct ClientEntitlementResponse {
    pub account_id: String,
    pub email: String,
    pub display_name: String,
    pub org_id: String,
    pub org_name: String,
    pub plan_tier: AccountTier,
    pub subscription_status: String,
    pub billing_interval: String,
    pub tier_subscribed: bool,
    pub native_desktop_entitled: bool,
    pub upgrade_url: String,
    pub cost_center_code: String,
    pub seat_id: String,
    pub seat_handle: String,
    pub seat_role: SeatRole,
    pub seat_status: String,
    pub client_install_hash: String,
    pub monthly_budget_cap_usd: Option<f64>,
    pub current_month_spend_usd: f64,
    pub cap_breached: bool,
    pub telemetry_opt_in: bool,
    pub pro_desk_unlocked: bool,
    pub legal_consent: Option<LegalConsentRecord>,
    pub native_permissions: NativeClientPermissions,
    pub workspaces: Vec<WorkspaceSummary>,
}
