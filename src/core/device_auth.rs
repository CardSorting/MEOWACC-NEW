// [LAYER: CORE]
//! Native desktop/CLI device-link authentication, mandatory legal/telemetry consent ledger,
//! seat-bound token issuance, live client entitlement sync, and spoof-proof telemetry attribution.

use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::core::studio_service::{PendingDeviceAuth, StudioService};
use crate::domain::{
    AccountTier, AuthPrincipal, ClientEnrollRequest, ClientEntitlementResponse, CreateSeatRequest,
    DeviceAuthApproveRequest, DeviceAuthPollRequest, DeviceAuthPollResponse,
    DeviceAuthStartRequest, DeviceAuthStartResponse, DeviceBindingManifest, LegalConsentRecord,
    LoginRequest, OrgAuditEntry, OrgBillingRecord, ScopedApiToken, SeatRole, SeatStatus,
    SignupRequest, StudioError, SubscriptionBillingStatus, TeamSeat, TelemetryEvent,
    CURRENT_PRIVACY_VERSION, CURRENT_TELEMETRY_POLICY_VERSION, CURRENT_TERMS_VERSION,
};
use crate::infrastructure::is_strict_stripe_billing_active;
use crate::plumbing::{random_session_token, sha256_hex};

fn upgrade_url_for_tier(tier: AccountTier) -> String {
    let base = std::env::var("MEOWACC_PUBLIC_URL")
        .or_else(|_| std::env::var("PUBLIC_BASE_URL"))
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
        .unwrap_or_else(|| "https://meowacc.com".to_string());
    match tier {
        AccountTier::Solo => format!("{base}/account/billing?plan=native&interval=annual"),
        AccountTier::Native => format!("{base}/account/billing?plan=studio&interval=annual"),
        AccountTier::Studio | AccountTier::Enterprise => format!("{base}/account/billing"),
    }
}

const DEVICE_AUTH_TTL_SECS: i64 = 600;

fn require_legal_consent(
    accept_terms: bool,
    accept_privacy: bool,
    accept_telemetry_policy: bool,
) -> Result<LegalConsentRecord, StudioError> {
    if !accept_terms || !accept_privacy || !accept_telemetry_policy {
        return Err(StudioError::BadRequest(
            "You must accept the Terms of Service, Privacy Policy, and Structural Telemetry Agreement to continue.".to_string(),
        ));
    }
    Ok(LegalConsentRecord {
        terms_version: CURRENT_TERMS_VERSION.to_string(),
        privacy_version: CURRENT_PRIVACY_VERSION.to_string(),
        telemetry_policy_version: CURRENT_TELEMETRY_POLICY_VERSION.to_string(),
        accepted_at: Utc::now(),
    })
}

fn format_user_code() -> String {
    let raw = Uuid::new_v4().simple().to_string().to_ascii_uppercase();
    format!("MEOW-{}", &raw[..6])
}

fn seat_status_slug(status: SeatStatus) -> &'static str {
    match status {
        SeatStatus::Active => "active",
        SeatStatus::Idle => "idle",
        SeatStatus::Invited => "invited",
        SeatStatus::Suspended => "suspended",
    }
}

impl StudioService {
    /// Starts an RFC 8628-style Device-Code authorization flow for HEAV3NS-CODE / HEAV3NS-MICRO.
    pub fn auth_device_start(
        &self,
        req: DeviceAuthStartRequest,
        public_base_url: &str,
        google_oauth_configured: bool,
    ) -> Result<DeviceAuthStartResponse, StudioError> {
        let now = Utc::now();
        let device_code = random_session_token("meow_dev_");
        let user_code = format_user_code();
        let client = req
            .client_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("MEOWACC");
        let os = req.os_family.as_deref().unwrap_or("macos");
        let arch = req.arch.as_deref().unwrap_or("arm64");
        let ver = req.app_version.as_deref().unwrap_or("1.1.3");
        let device_label = format!("{client} {ver} ({os}/{arch})");

        let expires_at = now + Duration::seconds(DEVICE_AUTH_TTL_SECS);
        {
            let mut guard = self
                .pending_devices()
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            guard.retain(|_, v| v.expires_at > now);
            guard.insert(
                device_code.clone(),
                PendingDeviceAuth {
                    device_code: device_code.clone(),
                    user_code: user_code.clone(),
                    device_label,
                    expires_at,
                    approved_binding: None,
                },
            );
        }

        let wants_google = req
            .provider
            .as_deref()
            .map(|p| p.trim().eq_ignore_ascii_case("google"))
            .unwrap_or(false);
        let use_google = wants_google && google_oauth_configured;

        let base = public_base_url.trim_end_matches('/');
        let verification_uri = if use_google {
            format!(
                "{base}/api/auth/google/start?mode=login&return_to=%2Fauth%2Fdevice%3Fcode%3D{user_code}"
            )
        } else {
            format!("{base}/auth/device?code={user_code}")
        };
        Ok(DeviceAuthStartResponse {
            device_code,
            user_code,
            verification_uri,
            expires_in_secs: DEVICE_AUTH_TTL_SECS as u64,
            interval_secs: 2,
            auth_provider: Some(if use_google { "google" } else { "browser" }.to_string()),
        })
    }

    /// Approves a pending device authorization from an authenticated web session, enforcing
    /// explicit Terms, Privacy Policy, and Structural Telemetry Agreement acceptance.
    pub fn auth_device_approve(
        &self,
        principal: &AuthPrincipal,
        req: DeviceAuthApproveRequest,
    ) -> Result<DeviceBindingManifest, StudioError> {
        let consent = require_legal_consent(
            req.accept_terms,
            req.accept_privacy,
            req.accept_telemetry_policy,
        )?;
        let target_code = req.user_code.trim().to_ascii_uppercase();
        if target_code.is_empty() {
            return Err(StudioError::BadRequest("user_code is required".to_string()));
        }

        let now = Utc::now();
        let (device_code, device_label) = {
            let mut guard = self
                .pending_devices()
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            guard.retain(|_, v| v.expires_at > now);
            let found = guard
                .values()
                .find(|p| p.user_code == target_code && p.approved_binding.is_none())
                .cloned();
            match found {
                Some(p) => (p.device_code, p.device_label),
                None => {
                    return Err(StudioError::NotFound(
                        "device code not found or expired".to_string(),
                    ));
                }
            }
        };

        let binding = self.bind_device_for_account(
            &principal.account_id,
            req.org_id.as_deref(),
            req.seat_handle.as_deref(),
            &device_label,
            consent,
        )?;

        {
            let mut guard = self
                .pending_devices()
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(entry) = guard.get_mut(&device_code) {
                entry.approved_binding = Some(binding.clone());
            }
        }
        Ok(binding)
    }

    /// Polled by HEAV3NS-MICRO / HEAV3NS-CODE to retrieve the approved DeviceBindingManifest once.
    pub fn auth_device_poll(
        &self,
        req: DeviceAuthPollRequest,
    ) -> Result<DeviceAuthPollResponse, StudioError> {
        let now = Utc::now();
        let mut guard = self
            .pending_devices()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        guard.retain(|_, v| v.expires_at > now);

        let Some(entry) = guard.get(&req.device_code) else {
            return Ok(DeviceAuthPollResponse {
                status: "expired".to_string(),
                binding: None,
            });
        };

        if let Some(binding) = entry.approved_binding.clone() {
            guard.remove(&req.device_code);
            return Ok(DeviceAuthPollResponse {
                status: "approved".to_string(),
                binding: Some(binding),
            });
        }

        Ok(DeviceAuthPollResponse {
            status: "pending".to_string(),
            binding: None,
        })
    }

    /// Direct native app enrollment (Sign In OR Create Account + mandatory legal/telemetry consent).
    pub fn auth_client_enroll(
        &self,
        req: ClientEnrollRequest,
    ) -> Result<DeviceBindingManifest, StudioError> {
        let consent = require_legal_consent(
            req.accept_terms,
            req.accept_privacy,
            req.accept_telemetry_policy,
        )?;
        let mode = req.mode.trim().to_ascii_lowercase();
        let device_label = req
            .device_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("MEOWACC Native macOS")
            .to_string();

        let (account_id, target_org_id) = if mode == "signup" {
            let display_name = req
                .display_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(|| {
                    req.email
                        .split('@')
                        .next()
                        .unwrap_or("Developer")
                        .to_string()
                });
            let requested_tier = req.tier.unwrap_or(AccountTier::Solo);
            // Fail-closed in strict live Stripe mode: never mint an unpaid active Native/Studio/Enterprise
            // workspace directly from client-enroll; force Checkout activation via /onboarding/plan.
            let must_defer_paid =
                is_strict_stripe_billing_active() && requested_tier != AccountTier::Solo;
            let created = self.auth_signup(SignupRequest {
                email: req.email,
                display_name,
                password: req.password,
                workspace_name: req.workspace_name,
                tier: requested_tier,
                cost_center_code: req.cost_center_code,
                monthly_budget_usd: req.monthly_budget_usd,
                defer_tier_activation: must_defer_paid,
            })?;
            (created.account.account_id, Some(created.active_org.org_id))
        } else {
            let logged_in = self.auth_login(LoginRequest {
                email: req.email,
                password: req.password,
                org_id: req.org_id.clone(),
                device_label: Some(device_label.clone()),
            })?;
            (
                logged_in.account.account_id,
                Some(logged_in.active_org.org_id),
            )
        };

        self.bind_device_for_account(
            &account_id,
            target_org_id.as_deref(),
            None,
            &device_label,
            consent,
        )
    }

    /// Re-binds an authenticated client to another organization/workspace in their account.
    pub fn auth_client_switch_workspace(
        &self,
        principal: &AuthPrincipal,
        org_id: &str,
    ) -> Result<DeviceBindingManifest, StudioError> {
        let user = self.ledger().get_user(&principal.account_id)?;
        let consent = user.legal_consent.clone().ok_or_else(|| {
            StudioError::Forbidden("legal and telemetry agreements must be accepted".to_string())
        })?;
        self.bind_device_for_account(
            &principal.account_id,
            Some(org_id),
            None,
            "MEOWACC Workspace Switch",
            consent,
        )
    }

    fn bind_device_for_account(
        &self,
        account_id: &str,
        requested_org_id: Option<&str>,
        requested_handle: Option<&str>,
        device_label: &str,
        consent: LegalConsentRecord,
    ) -> Result<DeviceBindingManifest, StudioError> {
        let mut user = self.ledger().get_user(account_id)?;
        let target_org_id = requested_org_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&user.active_org_id)
            .to_string();

        if !user.org_ids.iter().any(|id| id == &target_org_id) {
            return Err(StudioError::Forbidden(
                "account is not a member of the requested workspace".to_string(),
            ));
        }

        let org = self.ledger().get_org(&target_org_id)?;
        let billing = self
            .ledger()
            .get_org_billing(&org.org_id)
            .unwrap_or_else(|| OrgBillingRecord::default_for_org(&org.org_id, org.tier));
        let (tier_subscribed, subscription_status, _, _) =
            self.resolve_onboarding_flags(&org.org_id, org.tier);
        // Previously active subscribers whose paid plan was canceled/unpaid fall back cleanly to
        // Classic ($0) instead of being locked out; brand-new unpaid checkouts still fail closed.
        let allow_classic_fallback = matches!(
            subscription_status,
            SubscriptionBillingStatus::Canceled | SubscriptionBillingStatus::Unpaid
        );
        if !tier_subscribed && !allow_classic_fallback {
            return Err(StudioError::Forbidden(format!(
                "active_tier_required: workspace '{}' has subscription status '{}' — activate Classic ($0) or complete Native ($8/mo annual) / Small Studio checkout at https://meowacc.com/onboarding/plan before authorizing this Mac",
                org.name,
                subscription_status.as_str()
            )));
        }
        let seat = self.resolve_or_provision_seat_for_user(&org.org_id, &user, requested_handle)?;
        if seat.status == SeatStatus::Suspended {
            return Err(StudioError::Forbidden(
                "your seat in this workspace is suspended — contact your workspace owner"
                    .to_string(),
            ));
        }

        // Persist accepted legal consent & force telemetry opt-in enabled on consent acceptance.
        user.active_org_id = org.org_id.clone();
        user.legal_consent = Some(consent.clone());
        user.settings.telemetry_contributor_opt_in = true;
        user.last_login_at = Utc::now();
        self.ledger().save_user(user.clone())?;

        // Mint a seat-bound scoped API token for HEAV3NS-MICRO / HEAV3NS-CODE.
        let now = Utc::now();
        let token_id = format!("tok_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let bearer_token = random_session_token("meow_tok_");
        let token_hash = sha256_hex(bearer_token.as_bytes());
        let scopes = vec![
            "mcp:connect".to_string(),
            "mcp:read".to_string(),
            "telemetry:ingest".to_string(),
            "entitlement:read".to_string(),
            "rankings:pro".to_string(),
            "settings:write".to_string(),
        ];

        let record = ScopedApiToken {
            token_id: token_id.clone(),
            token_hash,
            account_id: user.account_id.clone(),
            org_id: org.org_id.clone(),
            label: format!("Device: {device_label}"),
            role: seat.role,
            scopes,
            bound_seat_id: Some(seat.seat_id.clone()),
            bound_install_hash: Some(seat.install_hash.clone()),
            created_at: now,
            expires_at: Some(now + Duration::days(90)),
            revoked_at: None,
        };
        self.ledger().save_scoped_token(record)?;

        let _ = self.ledger().record_org_audit(OrgAuditEntry {
            id: format!("aud_{}", &Uuid::new_v4().simple().to_string()[..10]),
            org_id: org.org_id.clone(),
            action: "device_authorized".to_string(),
            actor: user.display_name.clone(),
            detail: format!(
                "Authorized '{}' on seat '{}' (Terms v{}, Privacy v{}, Telemetry v{})",
                device_label,
                seat.display_handle,
                consent.terms_version,
                consent.privacy_version,
                consent.telemetry_policy_version
            ),
            created_at: now,
        });

        let workspaces = self.build_workspace_summaries(&user);
        let effective_tier =
            if org.tier == AccountTier::Solo || subscription_status.is_paid_entitled() {
                org.tier
            } else {
                AccountTier::Solo
            };
        let native_desktop_entitled =
            effective_tier != AccountTier::Solo && subscription_status.is_paid_entitled();
        let native_permissions = effective_tier.native_permissions(seat.role, false);
        Ok(DeviceBindingManifest {
            bearer_token,
            token_id,
            account_id: user.account_id,
            email: user.email,
            display_name: user.display_name,
            org_id: org.org_id,
            org_name: org.name,
            plan_tier: effective_tier,
            subscription_status: subscription_status.as_str().to_string(),
            billing_interval: billing.billing_interval.as_str().to_string(),
            tier_subscribed,
            native_desktop_entitled,
            upgrade_url: upgrade_url_for_tier(effective_tier),
            cost_center_code: org.cost_center_code,
            seat_id: seat.seat_id,
            seat_handle: seat.display_handle,
            seat_role: seat.role,
            seat_status: seat_status_slug(seat.status).to_string(),
            client_install_hash: seat.install_hash,
            monthly_budget_cap_usd: seat.monthly_budget_cap_usd,
            telemetry_opt_in: user.settings.telemetry_contributor_opt_in,
            legal_consent: consent,
            native_permissions,
            workspaces,
        })
    }

    fn resolve_or_provision_seat_for_user(
        &self,
        org_id: &str,
        user: &crate::domain::UserAccount,
        requested_handle: Option<&str>,
    ) -> Result<TeamSeat, StudioError> {
        let seats = self.ledger().list_seats(org_id);
        let derived_handle = requested_handle
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| {
                let raw: String = user
                    .email
                    .split('@')
                    .next()
                    .unwrap_or("member")
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
                    .take(32)
                    .collect();
                if raw.is_empty() {
                    "member".to_string()
                } else {
                    raw
                }
            });

        if let Some(exact) = seats
            .iter()
            .find(|s| s.display_handle.eq_ignore_ascii_case(&derived_handle))
        {
            return Ok(exact.clone());
        }
        if let Some(owner) = seats.iter().find(|s| s.role == SeatRole::Owner) {
            if user.role == SeatRole::Owner && requested_handle.is_none() {
                return Ok(owner.clone());
            }
        }
        self.add_org_seat(
            org_id,
            CreateSeatRequest {
                display_handle: derived_handle,
                role: user.role,
                department: Some("Core Engineering".to_string()),
                monthly_budget_cap_usd: None,
                install_hash: None,
            },
        )
    }

    /// Returns live workspace plan, seat status, spend vs. cap, and legal consent for native clients.
    pub fn auth_client_entitlement(
        &self,
        principal: &AuthPrincipal,
    ) -> Result<ClientEntitlementResponse, StudioError> {
        if !principal
            .permissions
            .iter()
            .any(|p| p == "entitlement:read")
        {
            return Err(StudioError::Forbidden(
                "missing required scope 'entitlement:read'".to_string(),
            ));
        }
        let user = self.ledger().get_user(&principal.account_id)?;
        let org = self.ledger().get_org(&principal.active_org_id)?;
        let seats = self.ledger().list_seats(&org.org_id);
        let seat = principal
            .bound_seat_id
            .as_deref()
            .and_then(|sid| seats.iter().find(|s| s.seat_id == sid).cloned())
            .or_else(|| seats.first().cloned())
            .ok_or_else(|| StudioError::NotFound("no seat bound in workspace".to_string()))?;

        let billing = self
            .ledger()
            .get_org_billing(&org.org_id)
            .unwrap_or_else(|| OrgBillingRecord::default_for_org(&org.org_id, org.tier));
        let (tier_subscribed, subscription_status, _, _) =
            self.resolve_onboarding_flags(&org.org_id, org.tier);
        let effective_tier =
            if org.tier == AccountTier::Solo || subscription_status.is_paid_entitled() {
                org.tier
            } else {
                AccountTier::Solo
            };
        let native_desktop_entitled =
            effective_tier != AccountTier::Solo && subscription_status.is_paid_entitled();

        let now = Utc::now();
        let (spend, alert_crossed) = self
            .seat_current_month_spend(&org.org_id, &seat.seat_id, now)
            .unwrap_or((0.0, false));

        // Advisory observability flag only — native_permissions NEVER strips postures on spend alerts.
        // However, lapsed/canceled paid subscriptions clamp cleanly back to Classic (Solo) permissions.
        let effective_cap_breached = org.finops_enabled && alert_crossed;
        let native_permissions =
            effective_tier.native_permissions(seat.role, effective_cap_breached);
        Ok(ClientEntitlementResponse {
            account_id: user.account_id.clone(),
            email: user.email.clone(),
            display_name: user.display_name.clone(),
            org_id: org.org_id,
            org_name: org.name,
            plan_tier: effective_tier,
            subscription_status: subscription_status.as_str().to_string(),
            billing_interval: billing.billing_interval.as_str().to_string(),
            tier_subscribed,
            native_desktop_entitled,
            upgrade_url: upgrade_url_for_tier(effective_tier),
            cost_center_code: org.cost_center_code,
            seat_id: seat.seat_id,
            seat_handle: seat.display_handle,
            seat_role: seat.role,
            seat_status: seat_status_slug(seat.status).to_string(),
            client_install_hash: seat.install_hash,
            monthly_budget_cap_usd: seat.monthly_budget_cap_usd,
            current_month_spend_usd: spend,
            cap_breached: effective_cap_breached,
            telemetry_opt_in: user.settings.telemetry_contributor_opt_in,
            pro_desk_unlocked: principal.permissions.iter().any(|p| p == "rankings:pro"),
            legal_consent: user.legal_consent.clone(),
            native_permissions,
            workspaces: self.build_workspace_summaries(&user),
        })
    }

    /// Enforces seat-bound token authentication and anti-spoofing on `/api/telemetry/ingest`
    /// whenever a Bearer token is supplied, and returns `(org_id, seat_id)` to heartbeat on success.
    pub fn validate_telemetry_ingest_auth(
        &self,
        bearer_token: Option<&str>,
        events: &[TelemetryEvent],
    ) -> Result<Option<(String, String)>, StudioError> {
        let Some(raw) = bearer_token.map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok(None);
        };
        // Direct Org Desk Key is allowed for org-wide ingestion without a single-seat lock.
        let digest = sha256_hex(raw.as_bytes());
        if self.ledger().find_org_by_desk_key_hash(&digest).is_some() {
            return Ok(None);
        }

        let principal = self.authenticate_token(raw, false)?;
        if !principal
            .permissions
            .iter()
            .any(|p| p == "telemetry:ingest")
        {
            return Err(StudioError::Forbidden(
                "missing required scope 'telemetry:ingest'".to_string(),
            ));
        }

        if let (Some(seat_id), Some(bound_hash)) = (
            principal.bound_seat_id.as_deref(),
            principal.bound_install_hash.as_deref(),
        ) {
            let seats = self.ledger().list_seats(&principal.active_org_id);
            let Some(seat) = seats.iter().find(|s| s.seat_id == seat_id) else {
                return Err(StudioError::Forbidden(
                    "bound workspace seat no longer exists".to_string(),
                ));
            };
            if seat.status == SeatStatus::Suspended {
                return Err(StudioError::Forbidden(
                    "seat_suspended: this seat was suspended or reclaimed in MEOW/ACC".to_string(),
                ));
            }
            for ev in events {
                if ev.client_install_hash != bound_hash {
                    return Err(StudioError::Forbidden(
                        "install_hash_mismatch: telemetry event does not match bound seat"
                            .to_string(),
                    ));
                }
            }
            return Ok(Some((principal.active_org_id, seat_id.to_string())));
        }

        Ok(None)
    }

    /// Stamps `seat.last_active_ms` (and reactivates `Idle` seats to `Active`) after accepted ingest.
    pub fn touch_seat_activity(&self, org_id: &str, seat_id: &str) {
        let seats = self.ledger().list_seats(org_id);
        if let Some(mut seat) = seats.into_iter().find(|s| s.seat_id == seat_id) {
            if seat.status == SeatStatus::Suspended {
                return;
            }
            seat.last_active_ms = Some(Utc::now().timestamp_millis().max(0) as u64);
            if seat.status == SeatStatus::Idle || seat.status == SeatStatus::Invited {
                seat.status = SeatStatus::Active;
            }
            let _ = self.ledger().save_seat(seat);
        }
    }
}
