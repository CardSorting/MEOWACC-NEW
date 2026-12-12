// [LAYER: DOMAIN]
//! Pure platform authentication, session, scoped API token, workspace membership, and
//! account settings contracts (0% I/O). Adapted from GALXAI's authflow architecture.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::orgs::{AccountTier, OrgAccount, SeatRole};

pub const DEFAULT_PERMISSIONS_OWNER: &[&str] = &[
    "rankings:pro",
    "ops:read",
    "ops:write",
    "seats:manage",
    "statements:read",
    "tokens:manage",
    "settings:write",
];

pub const DEFAULT_PERMISSIONS_FINANCE: &[&str] = &[
    "rankings:pro",
    "ops:read",
    "statements:read",
    "settings:write",
];

pub const DEFAULT_PERMISSIONS_LEAD: &[&str] = &[
    "rankings:pro",
    "ops:read",
    "seats:manage",
    "statements:read",
    "tokens:manage",
    "settings:write",
];

pub const DEFAULT_PERMISSIONS_ENGINEER: &[&str] = &["rankings:pro", "ops:read", "settings:write"];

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
        "seats:manage",
        "statements:read",
        "settings:write",
    ]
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
    pub is_cookie_auth: bool,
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
