// [LAYER: CORE]
//! Platform authentication, HttpOnly session management, workspace switching, scoped API tokens,
//! and account settings orchestration (ported from GALXAI's authflow architecture).

use std::sync::OnceLock;
use std::time::Duration as StdDuration;

use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::core::StudioService;
use crate::domain::{
    all_valid_token_scopes, permissions_for_role, AccountSettings, AccountTier, AuthPrincipal,
    AuthSessionResponse, ChangePasswordRequest, CreateOrgRequest, CreateScopedTokenRequest,
    IssuedScopedTokenResponse, LoginRequest, McpAuthContext, McpTierLimits, OrgAccount,
    OrgAuditEntry, ScopedApiToken, ScopedTokenSummary, SeatRole, SessionSummary, SignupRequest,
    StudioError, UpdateProfileRequest, UpdateSettingsRequest, UserAccount, UserSession,
    WorkspaceSummary,
};
use crate::plumbing::{
    constant_time_dummy_verify, hash_password_salted, random_session_token, sha256_hex,
    verify_password_salted, SlidingWindowRateLimiter,
};

const SESSION_TTL_DAYS: i64 = 7;

fn normalize_email(raw: &str) -> Result<String, StudioError> {
    let email = raw.trim().to_ascii_lowercase();
    let Some((local, domain)) = email.split_once('@') else {
        return Err(StudioError::BadRequest(
            "valid email address required".to_string(),
        ));
    };
    if local.is_empty()
        || domain.is_empty()
        || !domain.contains('.')
        || email.len() > 128
        || email.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(StudioError::BadRequest(
            "valid email address required".to_string(),
        ));
    }
    Ok(email)
}

fn clean_display_name(raw: &str) -> Result<String, StudioError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 80 || trimmed.chars().any(char::is_control) {
        return Err(StudioError::BadRequest(
            "display_name must be 1..=80 single-line characters".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

impl StudioService {
    /// Self-service signup: validates email/password, hashes with salted PBKDF2-HMAC-SHA256,
    /// provisions an initial Organization workspace + Owner seat, and issues a 7-day session.
    pub fn auth_signup(&self, req: SignupRequest) -> Result<AuthSessionResponse, StudioError> {
        let email = normalize_email(&req.email)?;
        let display_name = clean_display_name(&req.display_name)?;
        if self.ledger().find_user_by_email(&email).is_some() {
            return Err(StudioError::Conflict(
                "an account with this email already exists".to_string(),
            ));
        }

        let password_hash = hash_password_salted(&req.password).map_err(StudioError::BadRequest)?;

        let ws_name = req
            .workspace_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("{display_name} Workspace"));

        let owner_handle = email
            .split('@')
            .next()
            .unwrap_or("owner")
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            .take(32)
            .collect::<String>();
        let owner_handle = if owner_handle.is_empty() {
            "founder-owner".to_string()
        } else {
            owner_handle
        };

        let initial_tier = if req.defer_tier_activation {
            AccountTier::Solo
        } else {
            req.tier
        };

        let created_org = self.create_org(CreateOrgRequest {
            name: ws_name,
            tier: initial_tier,
            cost_center_code: req.cost_center_code,
            accounting_category: None,
            monthly_budget_usd: req.monthly_budget_usd,
            finops_enabled: None,
            owner_handle: Some(owner_handle),
            owner_department: Some(if initial_tier == AccountTier::Solo {
                "Personal Engineering".to_string()
            } else {
                "Core Engineering".to_string()
            }),
        })?;

        let initial_billing = if req.defer_tier_activation {
            crate::domain::OrgBillingRecord::pending_onboarding(&created_org.org.org_id)
        } else {
            crate::domain::OrgBillingRecord::default_for_org(&created_org.org.org_id, initial_tier)
        };
        self.ledger().save_org_billing(initial_billing)?;

        let now = Utc::now();
        let account_id = format!("usr_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let mut settings = AccountSettings::default();
        if initial_tier == AccountTier::Solo {
            settings.default_dashboard = "insights".to_string();
        }
        let user = UserAccount {
            account_id: account_id.clone(),
            email,
            display_name,
            password_hash,
            role: SeatRole::Owner,
            active_org_id: created_org.org.org_id.clone(),
            org_ids: vec![created_org.org.org_id.clone()],
            settings,
            legal_consent: None,
            created_at: now,
            last_login_at: now,
        };
        self.ledger().save_user(user.clone())?;

        self.issue_user_session(
            user,
            created_org.org.org_id,
            "Web Signup".to_string(),
            Some(created_org.desk_key),
        )
    }

    /// Constant-time login with dummy timing-attack guard on unknown emails.
    pub fn auth_login(&self, req: LoginRequest) -> Result<AuthSessionResponse, StudioError> {
        let email = normalize_email(&req.email)?;
        let Some(mut user) = self.ledger().find_user_by_email(&email) else {
            constant_time_dummy_verify(&req.password);
            return Err(StudioError::Unauthorized);
        };
        if !verify_password_salted(&req.password, &user.password_hash) {
            return Err(StudioError::Unauthorized);
        }

        let target_org_id = match req
            .org_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(requested) if user.org_ids.iter().any(|id| id == requested) => {
                requested.to_string()
            }
            Some(_) => {
                return Err(StudioError::Forbidden(
                    "account does not belong to requested workspace".to_string(),
                ))
            }
            None => user.active_org_id.clone(),
        };

        user.active_org_id = target_org_id.clone();
        user.last_login_at = Utc::now();
        self.ledger().save_user(user.clone())?;

        let device_label = req
            .device_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 64)
            .unwrap_or("Web Browser")
            .to_string();

        self.issue_user_session(user, target_org_id, device_label, None)
    }

    /// Completes Google OAuth sign-in or first-time signup for a verified Google account.
    /// Returns `(AuthSessionResponse, is_new_account)`.
    pub fn auth_google_oauth_login_or_signup(
        &self,
        email: &str,
        display_name: &str,
        defer_tier_activation: bool,
    ) -> Result<(AuthSessionResponse, bool), StudioError> {
        let normalized_email = normalize_email(email)?;
        let fallback_name = normalized_email
            .split('@')
            .next()
            .unwrap_or("MEOW/ACC Member")
            .to_string();
        let cleaned_name = clean_display_name(display_name)
            .or_else(|_| clean_display_name(&fallback_name))
            .unwrap_or_else(|_| "MEOW/ACC Member".to_string());

        if let Some(mut existing) = self.ledger().find_user_by_email(&normalized_email) {
            if existing.display_name.trim().is_empty() {
                existing.display_name = cleaned_name;
            }
            let target_org_id = existing.active_org_id.clone();
            existing.last_login_at = Utc::now();
            self.ledger().save_user(existing.clone())?;
            let session =
                self.issue_user_session(existing, target_org_id, "Google OAuth".to_string(), None)?;
            return Ok((session, false));
        }

        let random_pw = random_session_token("meow_google_oauth_pw_");
        let password_hash = hash_password_salted(&random_pw).map_err(StudioError::Internal)?;

        let owner_handle = normalized_email
            .split('@')
            .next()
            .unwrap_or("owner")
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            .take(32)
            .collect::<String>();
        let owner_handle = if owner_handle.is_empty() {
            "founder-owner".to_string()
        } else {
            owner_handle
        };

        let created_org = self.create_org(CreateOrgRequest {
            name: format!("{cleaned_name} Workspace"),
            tier: AccountTier::Solo,
            cost_center_code: None,
            accounting_category: None,
            monthly_budget_usd: None,
            finops_enabled: Some(false),
            owner_handle: Some(owner_handle),
            owner_department: Some("Personal Engineering".to_string()),
        })?;

        let initial_billing = if defer_tier_activation {
            crate::domain::OrgBillingRecord::pending_onboarding(&created_org.org.org_id)
        } else {
            crate::domain::OrgBillingRecord::default_for_org(
                &created_org.org.org_id,
                AccountTier::Solo,
            )
        };
        self.ledger().save_org_billing(initial_billing)?;

        let now = Utc::now();
        let account_id = format!("usr_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let settings = AccountSettings {
            default_dashboard: "insights".to_string(),
            ..AccountSettings::default()
        };
        let user = UserAccount {
            account_id,
            email: normalized_email,
            display_name: cleaned_name,
            password_hash,
            role: SeatRole::Owner,
            active_org_id: created_org.org.org_id.clone(),
            org_ids: vec![created_org.org.org_id.clone()],
            settings,
            legal_consent: None,
            created_at: now,
            last_login_at: now,
        };
        self.ledger().save_user(user.clone())?;

        let session = self.issue_user_session(
            user,
            created_org.org.org_id,
            "Google OAuth".to_string(),
            Some(created_org.desk_key),
        )?;
        Ok((session, true))
    }

    fn issue_user_session(
        &self,
        user: UserAccount,
        active_org_id: String,
        device_label: String,
        initial_org_desk_key: Option<String>,
    ) -> Result<AuthSessionResponse, StudioError> {
        let now = Utc::now();
        let expires_at = now + Duration::days(SESSION_TTL_DAYS);
        let session_id = format!("sess_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let bearer_token = random_session_token("meow_sess_");
        let token_hash = sha256_hex(bearer_token.as_bytes());

        let session = UserSession {
            session_id: session_id.clone(),
            token_hash,
            account_id: user.account_id.clone(),
            active_org_id: active_org_id.clone(),
            role: user.role,
            device_label,
            created_at: now,
            expires_at,
            revoked_at: None,
        };
        self.ledger().save_session(session)?;

        let active_org = self.ledger().get_org(&active_org_id)?;
        let workspaces = self.build_workspace_summaries(&user);
        let permissions = permissions_for_role(user.role);
        let (tier_subscribed, subscription_status, onboarding_completed, onboarding_stage) =
            self.resolve_onboarding_flags(&active_org_id, active_org.tier);

        Ok(AuthSessionResponse {
            role: user.role,
            account: user,
            active_org,
            workspaces,
            permissions,
            session_id,
            expires_at,
            bearer_token,
            initial_org_desk_key,
            tier_subscribed,
            subscription_status,
            onboarding_completed,
            onboarding_stage,
        })
    }

    pub fn build_workspace_summaries(&self, user: &UserAccount) -> Vec<WorkspaceSummary> {
        user.org_ids
            .iter()
            .filter_map(|id| self.ledger().get_org(id).ok())
            .map(|o| {
                let (tier_subscribed, subscription_status, _, _) =
                    self.resolve_onboarding_flags(&o.org_id, o.tier);
                WorkspaceSummary {
                    active: o.org_id == user.active_org_id,
                    org_id: o.org_id,
                    name: o.name,
                    tier: o.tier,
                    cost_center_code: o.cost_center_code,
                    seat_limit: o.seat_limit,
                    finops_enabled: o.finops_enabled,
                    tier_subscribed,
                    subscription_status,
                }
            })
            .collect()
    }

    /// Resolves a raw `meow_sess_...` or `meow_tok_...` bearer/cookie token into an `AuthPrincipal`.
    pub fn authenticate_token(
        &self,
        raw_token: &str,
        is_cookie_auth: bool,
    ) -> Result<AuthPrincipal, StudioError> {
        let trimmed = raw_token.trim();
        if trimmed.is_empty() {
            return Err(StudioError::Unauthorized);
        }
        let digest = sha256_hex(trimmed.as_bytes());
        let now = Utc::now();

        if let Some(sess) = self.ledger().find_session_by_token_hash(&digest) {
            if sess.revoked_at.is_some() || sess.expires_at < now {
                return Err(StudioError::Unauthorized);
            }
            let user = self.ledger().get_user(&sess.account_id)?;
            return Ok(AuthPrincipal {
                account_id: user.account_id,
                email: user.email,
                display_name: user.display_name,
                active_org_id: sess.active_org_id,
                role: sess.role,
                permissions: permissions_for_role(sess.role),
                session_id: Some(sess.session_id),
                token_id: None,
                bound_seat_id: None,
                bound_install_hash: None,
                is_cookie_auth,
            });
        }

        if let Some(tok) = self.ledger().find_scoped_token_by_hash(&digest) {
            if tok.revoked_at.is_some() || tok.expires_at.is_some_and(|exp| exp < now) {
                return Err(StudioError::Unauthorized);
            }
            let user = self.ledger().get_user(&tok.account_id)?;
            return Ok(AuthPrincipal {
                account_id: user.account_id,
                email: user.email,
                display_name: user.display_name,
                active_org_id: tok.org_id,
                role: tok.role,
                permissions: tok.scopes,
                session_id: None,
                token_id: Some(tok.token_id),
                bound_seat_id: tok.bound_seat_id,
                bound_install_hash: tok.bound_install_hash,
                is_cookie_auth: false,
            });
        }

        Err(StudioError::Unauthorized)
    }

    /// Fail-closed MCP authentication + active workspace tier gate.
    /// Requires a valid user session (`meow_sess_...`) or workspace-bound scoped token (`meow_tok_...`),
    /// resolves the user's bound workspace & billing state, rejects unsubscribed/canceled workspaces,
    /// and verifies the caller holds an MCP-capable scope.
    pub fn authenticate_mcp_token(
        &self,
        raw_token: &str,
        is_cookie_auth: bool,
    ) -> Result<McpAuthContext, StudioError> {
        let principal = self.authenticate_token(raw_token, is_cookie_auth)?;
        let org = self
            .ledger()
            .get_org(&principal.active_org_id)
            .map_err(|_| {
                StudioError::Forbidden(
                    "active_tier_required: no workspace attached to this account".to_string(),
                )
            })?;
        let (tier_subscribed, subscription_status, _onboarding_completed, _stage) =
            self.resolve_onboarding_flags(&org.org_id, org.tier);
        if !tier_subscribed {
            return Err(StudioError::Forbidden(format!(
                "active_tier_required: workspace '{}' has subscription status '{}' — attach a Solo, Studio, or Enterprise tier at https://meowacc.com/onboarding/plan to use MCP",
                org.name,
                subscription_status.as_str()
            )));
        }
        let limits = McpTierLimits::for_tier(org.tier);
        let ctx = McpAuthContext {
            account_id: principal.account_id,
            display_name: principal.display_name,
            org_id: org.org_id,
            org_name: org.name,
            tier: org.tier,
            subscription_status,
            tier_subscribed,
            role: principal.role,
            scopes: principal.permissions,
            token_id: principal.token_id,
            session_id: principal.session_id,
            bound_seat_id: principal.bound_seat_id,
            limits,
        };
        if !ctx.can_connect_mcp() {
            return Err(StudioError::Forbidden(
                "insufficient_scope: token requires 'mcp:connect', 'mcp:read', 'telemetry:ingest', or 'rankings:pro'".to_string(),
            ));
        }
        Ok(ctx)
    }

    /// Enforces per-tier sliding-window MCP rate limits (`Solo`=60, `Native`=180, `Studio`=300, `Enterprise`=1200 req/min).
    /// Returns `(allowed, remaining, retry_after_secs)`.
    pub fn check_mcp_rate_limit(&self, ctx: &McpAuthContext) -> (bool, usize, u64) {
        static SOLO_LIM: OnceLock<SlidingWindowRateLimiter> = OnceLock::new();
        static NATIVE_LIM: OnceLock<SlidingWindowRateLimiter> = OnceLock::new();
        static STUDIO_LIM: OnceLock<SlidingWindowRateLimiter> = OnceLock::new();
        static ENT_LIM: OnceLock<SlidingWindowRateLimiter> = OnceLock::new();
        let limiter = match ctx.tier {
            AccountTier::Solo => SOLO_LIM.get_or_init(|| {
                SlidingWindowRateLimiter::new(
                    StdDuration::from_secs(60),
                    McpTierLimits::for_tier(AccountTier::Solo).requests_per_minute as usize,
                )
            }),
            AccountTier::Native => NATIVE_LIM.get_or_init(|| {
                SlidingWindowRateLimiter::new(
                    StdDuration::from_secs(60),
                    McpTierLimits::for_tier(AccountTier::Native).requests_per_minute as usize,
                )
            }),
            AccountTier::Studio => STUDIO_LIM.get_or_init(|| {
                SlidingWindowRateLimiter::new(
                    StdDuration::from_secs(60),
                    McpTierLimits::for_tier(AccountTier::Studio).requests_per_minute as usize,
                )
            }),
            AccountTier::Enterprise => ENT_LIM.get_or_init(|| {
                SlidingWindowRateLimiter::new(
                    StdDuration::from_secs(60),
                    McpTierLimits::for_tier(AccountTier::Enterprise).requests_per_minute as usize,
                )
            }),
        };
        let key = format!("{}:{}", ctx.org_id, ctx.account_id);
        limiter.check_and_record(&key)
    }

    pub fn auth_logout(&self, raw_token: &str) -> Result<(), StudioError> {
        let digest = sha256_hex(raw_token.trim().as_bytes());
        if let Some(sess) = self.ledger().find_session_by_token_hash(&digest) {
            let _ = self
                .ledger()
                .revoke_session(&sess.account_id, &sess.session_id)?;
            return Ok(());
        }
        if let Some(tok) = self.ledger().find_scoped_token_by_hash(&digest) {
            let _ = self
                .ledger()
                .revoke_scoped_token(&tok.org_id, &tok.token_id)?;
            let _ = self.ledger().record_org_audit(OrgAuditEntry {
                id: format!("aud_{}", &Uuid::new_v4().simple().to_string()[..10]),
                org_id: tok.org_id,
                action: "device_token_revoked".to_string(),
                actor: tok.label,
                detail: format!("Revoked native device token '{}' via logout", tok.token_id),
                created_at: Utc::now(),
            });
        }
        Ok(())
    }

    pub fn auth_get_me(
        &self,
        principal: &AuthPrincipal,
    ) -> Result<(UserAccount, Vec<WorkspaceSummary>), StudioError> {
        let user = self.ledger().get_user(&principal.account_id)?;
        let workspaces = self.build_workspace_summaries(&user);
        Ok((user, workspaces))
    }

    pub fn auth_create_workspace_for_user(
        &self,
        principal: &AuthPrincipal,
        req: CreateOrgRequest,
    ) -> Result<(crate::domain::CreatedOrgResponse, Vec<WorkspaceSummary>), StudioError> {
        let mut user = self.ledger().get_user(&principal.account_id)?;
        let created = self.create_org(req)?;
        if !user.org_ids.contains(&created.org.org_id) {
            user.org_ids.push(created.org.org_id.clone());
        }
        user.active_org_id = created.org.org_id.clone();
        self.ledger().save_user(user.clone())?;
        if let Some(ref sid) = principal.session_id {
            if let Some(mut sess) = self
                .ledger()
                .list_user_sessions(&user.account_id)
                .into_iter()
                .find(|s| s.session_id == *sid)
            {
                sess.active_org_id = created.org.org_id.clone();
                let _ = self.ledger().save_session(sess);
            }
        }
        let workspaces = self.build_workspace_summaries(&user);
        Ok((created, workspaces))
    }

    pub fn auth_switch_workspace(
        &self,
        principal: &AuthPrincipal,
        target_org_id: &str,
    ) -> Result<(UserAccount, Vec<WorkspaceSummary>), StudioError> {
        let mut user = self.ledger().get_user(&principal.account_id)?;
        if !user.org_ids.iter().any(|id| id == target_org_id) {
            return Err(StudioError::Forbidden(
                "workspace is not linked to this account".to_string(),
            ));
        }
        user.active_org_id = target_org_id.to_string();
        self.ledger().save_user(user.clone())?;
        if let Some(ref sid) = principal.session_id {
            if let Some(mut sess) = self
                .ledger()
                .list_user_sessions(&user.account_id)
                .into_iter()
                .find(|s| s.session_id == *sid)
            {
                sess.active_org_id = target_org_id.to_string();
                let _ = self.ledger().save_session(sess);
            }
        }
        let workspaces = self.build_workspace_summaries(&user);
        Ok((user, workspaces))
    }

    pub fn auth_update_profile(
        &self,
        principal: &AuthPrincipal,
        req: UpdateProfileRequest,
    ) -> Result<UserAccount, StudioError> {
        let clean = clean_display_name(&req.display_name)?;
        let mut user = self.ledger().get_user(&principal.account_id)?;
        user.display_name = clean;
        self.ledger().save_user(user.clone())?;
        Ok(user)
    }

    pub fn auth_change_password(
        &self,
        principal: &AuthPrincipal,
        req: ChangePasswordRequest,
    ) -> Result<(), StudioError> {
        let mut user = self.ledger().get_user(&principal.account_id)?;
        if !verify_password_salted(&req.current_password, &user.password_hash) {
            return Err(StudioError::Unauthorized);
        }
        let new_hash = hash_password_salted(&req.new_password).map_err(StudioError::BadRequest)?;
        user.password_hash = new_hash;
        self.ledger().save_user(user.clone())?;

        // Revoke all other sessions on password rotation (defense in depth!)
        for sess in self.ledger().list_user_sessions(&user.account_id) {
            if principal.session_id.as_deref() != Some(sess.session_id.as_str())
                && sess.revoked_at.is_none()
            {
                let _ = self
                    .ledger()
                    .revoke_session(&user.account_id, &sess.session_id);
            }
        }
        let _ = self.ledger().record_org_audit(OrgAuditEntry {
            id: format!("aud_{}", &Uuid::new_v4().simple().to_string()[..10]),
            org_id: principal.active_org_id.clone(),
            action: "password_changed".to_string(),
            actor: principal.display_name.clone(),
            detail: "Rotated account password and revoked other active sessions".to_string(),
            created_at: Utc::now(),
        });
        Ok(())
    }

    pub fn auth_update_settings(
        &self,
        principal: &AuthPrincipal,
        req: UpdateSettingsRequest,
    ) -> Result<AccountSettings, StudioError> {
        let mut user = self.ledger().get_user(&principal.account_id)?;
        if let Some(dash) = req.default_dashboard {
            let d = dash.trim().to_ascii_lowercase();
            if !matches!(d.as_str(), "ops" | "rankings" | "account" | "insights") {
                return Err(StudioError::BadRequest(
                    "default_dashboard must be 'insights', 'ops', 'rankings', or 'account'"
                        .to_string(),
                ));
            }
            user.settings.default_dashboard = d;
        }
        if let Some(lens) = req.default_rankings_lens {
            let l = lens.trim().to_ascii_lowercase();
            if !matches!(
                l.as_str(),
                "zenith"
                    | "tokens"
                    | "ship_rate"
                    | "latency"
                    | "kv_cache"
                    | "friction"
                    | "efficiency"
            ) {
                return Err(StudioError::BadRequest(
                    "invalid default_rankings_lens".to_string(),
                ));
            }
            user.settings.default_rankings_lens = l;
        }
        if let Some(period) = req.default_accounting_period {
            let p = period.trim().to_ascii_uppercase();
            if !matches!(p.as_str(), "Q1" | "Q2" | "Q3" | "Q4" | "FY") {
                return Err(StudioError::BadRequest(
                    "default_accounting_period must be Q1, Q2, Q3, Q4, or FY".to_string(),
                ));
            }
            user.settings.default_accounting_period = p;
        }
        if let Some(rate) = req.blended_eng_rate_usd {
            if !(30..=500).contains(&rate) {
                return Err(StudioError::BadRequest(
                    "blended_eng_rate_usd must be 30..=500".to_string(),
                ));
            }
            user.settings.blended_eng_rate_usd = rate;
        }
        if let Some(pct) = req.target_waste_tax_alert_pct {
            if !pct.is_finite() || !(1.0..=50.0).contains(&pct) {
                return Err(StudioError::BadRequest(
                    "target_waste_tax_alert_pct must be 1..=50".to_string(),
                ));
            }
            user.settings.target_waste_tax_alert_pct = pct;
        }
        if let Some(days) = req.idle_seat_reclaim_days {
            if !(7..=180).contains(&days) {
                return Err(StudioError::BadRequest(
                    "idle_seat_reclaim_days must be 7..=180".to_string(),
                ));
            }
            user.settings.idle_seat_reclaim_days = days;
        }
        if let Some(opt_in) = req.telemetry_contributor_opt_in {
            user.settings.telemetry_contributor_opt_in = opt_in;
        }
        if let Some(digest) = req.weekly_drift_digest {
            user.settings.weekly_drift_digest = digest;
        }
        self.ledger().save_user(user.clone())?;
        Ok(user.settings)
    }

    pub fn auth_list_sessions(&self, principal: &AuthPrincipal) -> Vec<SessionSummary> {
        self.ledger()
            .list_user_sessions(&principal.account_id)
            .into_iter()
            .map(|s| SessionSummary {
                is_current: principal.session_id.as_deref() == Some(s.session_id.as_str()),
                session_id: s.session_id,
                active_org_id: s.active_org_id,
                device_label: s.device_label,
                created_at: s.created_at,
                expires_at: s.expires_at,
                revoked_at: s.revoked_at,
            })
            .collect()
    }

    pub fn auth_revoke_session(
        &self,
        principal: &AuthPrincipal,
        session_id: &str,
    ) -> Result<(), StudioError> {
        let removed = self
            .ledger()
            .revoke_session(&principal.account_id, session_id)?;
        if !removed {
            return Err(StudioError::NotFound(format!(
                "session '{session_id}' not found"
            )));
        }
        Ok(())
    }

    pub fn auth_issue_scoped_token(
        &self,
        principal: &AuthPrincipal,
        req: CreateScopedTokenRequest,
    ) -> Result<IssuedScopedTokenResponse, StudioError> {
        let label = req.label.trim();
        if label.is_empty() || label.len() > 64 || label.chars().any(char::is_control) {
            return Err(StudioError::BadRequest(
                "token label must be 1..=64 single-line characters".to_string(),
            ));
        }
        let valid_scopes = all_valid_token_scopes();
        let scopes: Vec<String> = match req.scopes {
            Some(list) if !list.is_empty() => {
                let mut out = Vec::new();
                for s in list {
                    let clean = s.trim().to_ascii_lowercase();
                    if valid_scopes.contains(&clean.as_str())
                        && principal.permissions.iter().any(|p| p == &clean)
                        && !out.contains(&clean)
                    {
                        out.push(clean);
                    }
                }
                if out.is_empty() {
                    return Err(StudioError::BadRequest(
                        "at least one permitted scope is required".to_string(),
                    ));
                }
                out
            }
            _ => vec!["rankings:pro".to_string(), "ops:read".to_string()],
        };

        let now = Utc::now();
        let expires_at = req
            .expires_in_days
            .filter(|&d| d > 0)
            .map(|d| now + Duration::days(d.min(365) as i64));
        let token_id = format!("tok_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let bearer_token = random_session_token("meow_tok_");
        let token_hash = sha256_hex(bearer_token.as_bytes());

        let record = ScopedApiToken {
            token_id: token_id.clone(),
            token_hash,
            account_id: principal.account_id.clone(),
            org_id: principal.active_org_id.clone(),
            label: label.to_string(),
            role: principal.role,
            scopes: scopes.clone(),
            bound_seat_id: None,
            bound_install_hash: None,
            created_at: now,
            expires_at,
            revoked_at: None,
        };
        self.ledger().save_scoped_token(record)?;
        let _ = self.ledger().record_org_audit(OrgAuditEntry {
            id: format!("aud_{}", &Uuid::new_v4().simple().to_string()[..10]),
            org_id: principal.active_org_id.clone(),
            action: "scoped_token_issued".to_string(),
            actor: principal.display_name.clone(),
            detail: format!("Issued scoped token '{label}' ({})", scopes.join(", ")),
            created_at: now,
        });

        Ok(IssuedScopedTokenResponse {
            token_id,
            org_id: principal.active_org_id.clone(),
            label: label.to_string(),
            role: principal.role,
            scopes,
            bearer_token,
            created_at: now,
            expires_at,
        })
    }

    pub fn auth_list_scoped_tokens(&self, principal: &AuthPrincipal) -> Vec<ScopedTokenSummary> {
        self.ledger()
            .list_scoped_tokens(&principal.active_org_id)
            .into_iter()
            .map(|t| ScopedTokenSummary {
                token_id: t.token_id,
                org_id: t.org_id,
                label: t.label,
                role: t.role,
                scopes: t.scopes,
                created_at: t.created_at,
                expires_at: t.expires_at,
                revoked_at: t.revoked_at,
            })
            .collect()
    }

    pub fn authorize_org_principal(
        &self,
        org_id: &str,
        principal: &AuthPrincipal,
        required_scope: &str,
    ) -> Result<OrgAccount, StudioError> {
        if !principal.permissions.iter().any(|p| p == required_scope) {
            return Err(StudioError::Forbidden(format!(
                "missing required scope '{required_scope}'"
            )));
        }
        if principal.token_id.is_some() {
            if principal.active_org_id != org_id {
                return Err(StudioError::Forbidden(
                    "scoped token is not bound to this workspace".to_string(),
                ));
            }
        } else {
            let user = self.ledger().get_user(&principal.account_id)?;
            if !user.org_ids.iter().any(|id| id == org_id) {
                return Err(StudioError::Forbidden(
                    "account does not have access to this workspace".to_string(),
                ));
            }
        }
        self.ledger().get_org(org_id)
    }

    pub fn auth_revoke_scoped_token(
        &self,
        principal: &AuthPrincipal,
        token_id: &str,
    ) -> Result<(), StudioError> {
        let ok = self
            .ledger()
            .revoke_scoped_token(&principal.active_org_id, token_id)?;
        if !ok {
            return Err(StudioError::NotFound(format!(
                "token '{token_id}' not found"
            )));
        }
        let _ = self.ledger().record_org_audit(OrgAuditEntry {
            id: format!("aud_{}", &Uuid::new_v4().simple().to_string()[..10]),
            org_id: principal.active_org_id.clone(),
            action: "scoped_token_revoked".to_string(),
            actor: principal.display_name.clone(),
            detail: format!("Revoked scoped token '{token_id}'"),
            created_at: Utc::now(),
        });
        Ok(())
    }
}
