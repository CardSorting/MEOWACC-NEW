// [LAYER: CORE]
//! Subscription billing, Stripe Checkout / Portal orchestration, promo evaluation,
//! seat-capacity downgrade guards, and idempotent Stripe webhook reconciliation.

use chrono::{Duration, TimeZone, Utc};
use serde_json::Value;
use uuid::Uuid;

use crate::core::StudioService;
use crate::domain::{
    apply_promo_discount_cents, billing_plan_for_tier, estimate_ide_tco_savings,
    list_billing_plans, list_workspace_archetypes, parse_plan_code_or_tier, resolve_promo_code,
    AccountTier, AuthPrincipal, BillingCheckoutSession, BillingInterval, BillingInvoiceRecord,
    BillingPlansResponse, BillingSessionUrlResponse, BillingWebhookEventRecord,
    ChangeSubscriptionPlanRequest, CompleteOnboardingRequest, CreatePortalSessionRequest,
    CreateSeatRequest, OnboardingStage, OnboardingStatusResponse, OrgAuditEntry, OrgBillingRecord,
    OrgBillingSummary, SeatRole, SeatStatus, StudioError, SubscribePlanRequest,
    SubscribePlanResponse, SubscriptionBillingStatus,
};
use crate::infrastructure::{
    is_strict_stripe_billing_active, read_stripe_webhook_secret, resolve_price_id_from_env,
    resolve_tier_from_price_id_env, stripe_readiness_view, verify_stripe_webhook_signature,
    StripeBillingClient,
};

fn period_duration(interval: BillingInterval) -> Duration {
    match interval {
        BillingInterval::Monthly => Duration::days(30),
        BillingInterval::Annual => Duration::days(365),
    }
}

impl StudioService {
    pub fn billing_plans_catalog(&self) -> BillingPlansResponse {
        BillingPlansResponse {
            plans: list_billing_plans(),
            tco_benchmark_example: estimate_ide_tco_savings(AccountTier::Studio, 10, true),
            stripe: stripe_readiness_view(),
        }
    }

    fn resolve_org_billing(&self, org_id: &str, current_tier: AccountTier) -> OrgBillingRecord {
        self.ledger()
            .get_org_billing(org_id)
            .unwrap_or_else(|| OrgBillingRecord::default_for_org(org_id, current_tier))
    }

    /// Authoritative backend resolution of `(tier_subscribed, subscription_status, onboarding_completed, stage)`.
    pub fn resolve_onboarding_flags(
        &self,
        org_id: &str,
        current_tier: AccountTier,
    ) -> (bool, SubscriptionBillingStatus, bool, OnboardingStage) {
        let billing = self.resolve_org_billing(org_id, current_tier);
        let tier_subscribed = billing.subscription_status.is_active_or_free();
        let stage = if !tier_subscribed {
            OnboardingStage::Plan
        } else if !billing.onboarding_completed {
            OnboardingStage::Workspace
        } else {
            OnboardingStage::Complete
        };
        (
            tier_subscribed,
            billing.subscription_status,
            billing.onboarding_completed,
            stage,
        )
    }

    pub fn get_onboarding_status(
        &self,
        org_id: &str,
    ) -> Result<OnboardingStatusResponse, StudioError> {
        let org = self.ledger().get_org(org_id)?;
        let billing = self.resolve_org_billing(org_id, org.tier);
        let (tier_subscribed, subscription_status, onboarding_completed, stage) =
            self.resolve_onboarding_flags(org_id, org.tier);
        let seats_used = self.active_seat_count(org_id);
        Ok(OnboardingStatusResponse {
            stage,
            tier_subscribed,
            subscription_status,
            onboarding_completed,
            plan_tier: org.tier,
            billing_interval: billing.billing_interval,
            org_id: org.org_id,
            org_name: org.name,
            cost_center_code: org.cost_center_code,
            monthly_budget_usd: org.monthly_budget_usd,
            seats_used,
            seat_limit: org.seat_limit,
            archetype: billing.archetype,
            native_permissions: org.tier.native_permissions(SeatRole::Owner, false),
            archetypes: list_workspace_archetypes(),
        })
    }

    /// Stage 3 atomic workspace finalization (GALXAI fail-closed subscription gate).
    pub fn complete_org_onboarding(
        &self,
        principal: &AuthPrincipal,
        req: CompleteOnboardingRequest,
    ) -> Result<OnboardingStatusResponse, StudioError> {
        let mut org = self.ledger().get_org(&principal.active_org_id)?;
        let mut billing = self.resolve_org_billing(&org.org_id, org.tier);
        if !billing.subscription_status.is_active_or_free() {
            return Err(StudioError::Forbidden(format!(
                "subscription_required: activate Solo Maker ($0/mo) or complete checkout via POST /api/billing/subscribe before finishing workspace onboarding (current status: {})",
                billing.subscription_status.as_str()
            )));
        }

        if let Some(name) = req
            .workspace_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if name.len() > 96 {
                return Err(StudioError::BadRequest(
                    "workspace_name must be 96 characters or fewer".to_string(),
                ));
            }
            org.name = name.to_string();
        }
        if let Some(gl) = req
            .cost_center_code
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if gl.len() > 48 {
                return Err(StudioError::BadRequest(
                    "cost_center_code must be 48 characters or fewer".to_string(),
                ));
            }
            org.cost_center_code = gl.to_ascii_uppercase();
        }
        if let Some(budget) = req.monthly_budget_usd {
            if !budget.is_finite() || budget <= 0.0 || budget > 10_000_000.0 {
                return Err(StudioError::BadRequest(
                    "monthly_budget_usd must be a positive finite number".to_string(),
                ));
            }
            org.monthly_budget_usd = budget;
        }
        self.ledger().save_org(org.clone())?;

        // Optional teammate seat invite (enforces tier seat limit fail-closed!)
        if let Some(handle) = req
            .initial_teammate_handle
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let _ = self.add_org_seat(
                &org.org_id,
                CreateSeatRequest {
                    display_handle: handle.to_string(),
                    role: req.initial_teammate_role.unwrap_or(SeatRole::Engineer),
                    department: req.initial_teammate_department.clone(),
                    monthly_budget_cap_usd: None,
                    install_hash: None,
                },
            )?;
        }

        let clean_archetype = req
            .archetype
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        billing.archetype = clean_archetype.or(billing.archetype);
        billing.onboarding_completed = true;
        billing.updated_at = Utc::now();
        self.ledger().save_org_billing(billing)?;

        let _ = self.ledger().record_org_audit(OrgAuditEntry {
            id: format!("aud_{}", Uuid::new_v4().simple()),
            org_id: org.org_id.clone(),
            action: "onboarding.completed".to_string(),
            actor: principal.email.clone(),
            detail: format!(
                "Completed {} workspace setup (GL {}, budget ${:.0}/mo)",
                org.tier.label(),
                org.cost_center_code,
                org.monthly_budget_usd
            ),
            created_at: Utc::now(),
        });

        self.get_onboarding_status(&org.org_id)
    }

    fn active_seat_count(&self, org_id: &str) -> usize {
        self.ledger()
            .list_seats(org_id)
            .into_iter()
            .filter(|s| s.status != SeatStatus::Suspended)
            .count()
    }

    fn enforce_seat_capacity_for_tier(
        &self,
        org_id: &str,
        target_tier: AccountTier,
    ) -> Result<(), StudioError> {
        let active_seats = self.active_seat_count(org_id);
        let target_limit = target_tier.default_seat_limit();
        if active_seats > target_limit {
            return Err(StudioError::Conflict(format!(
                "Cannot switch to {} ({} seat limit) while {} seats are active. Reclaim or suspend seats in /ops/seats first.",
                target_tier.label(),
                target_limit,
                active_seats
            )));
        }
        Ok(())
    }

    fn apply_org_tier_transition(
        &self,
        org_id: &str,
        target_tier: AccountTier,
        actor: &str,
        action: &str,
        detail: String,
    ) -> Result<(), StudioError> {
        let mut org = self.ledger().get_org(org_id)?;
        org.tier = target_tier;
        org.seat_limit = target_tier.default_seat_limit();
        self.ledger().save_org(org)?;
        let _ = self.ledger().record_org_audit(OrgAuditEntry {
            id: format!("aud_{}", Uuid::new_v4().simple()),
            org_id: org_id.to_string(),
            action: action.to_string(),
            actor: actor.to_string(),
            detail,
            created_at: Utc::now(),
        });
        Ok(())
    }

    pub fn get_org_billing_summary(&self, org_id: &str) -> Result<OrgBillingSummary, StudioError> {
        let org = self.ledger().get_org(org_id)?;
        let billing = self.resolve_org_billing(org_id, org.tier);
        let seats_used = self.active_seat_count(org_id);
        let plan = billing_plan_for_tier(org.tier);
        let annual = billing.billing_interval == BillingInterval::Annual;
        let tco_savings = estimate_ide_tco_savings(org.tier, seats_used.max(1), annual);
        let invoices = self.ledger().list_billing_invoices(org_id, 25);
        let native_permissions = org.tier.native_permissions(SeatRole::Owner, false);
        Ok(OrgBillingSummary {
            org_id: org.org_id,
            org_name: org.name,
            cost_center_code: org.cost_center_code,
            seats_used,
            seat_limit: org.seat_limit,
            billing,
            plan,
            native_permissions,
            tco_savings,
            invoices,
            stripe: stripe_readiness_view(),
        })
    }

    pub fn get_checkout_session_for_org(
        &self,
        org_id: &str,
        session_id: &str,
    ) -> Result<BillingCheckoutSession, StudioError> {
        let session = self
            .ledger()
            .get_checkout_session(session_id.trim())
            .ok_or_else(|| {
                StudioError::NotFound(format!("checkout session '{session_id}' not found"))
            })?;
        if session.org_id != org_id {
            return Err(StudioError::Forbidden(
                "checkout session belongs to another organization".to_string(),
            ));
        }
        Ok(session)
    }

    /// GALXAI-style unified plan subscription flow:
    /// - Solo (`$0/mo`) activates immediately with `requires_checkout: false`
    /// - Studio / Enterprise creates a live Stripe Checkout Session (when configured) or a
    ///   first-class interactive `/checkout?session_id=...` session locally.
    pub async fn subscribe_org_plan(
        &self,
        principal: &AuthPrincipal,
        req: SubscribePlanRequest,
        safe_success_url: String,
        safe_cancel_url: String,
    ) -> Result<SubscribePlanResponse, StudioError> {
        let target_tier = parse_plan_code_or_tier(&req.plan)
            .ok_or_else(|| StudioError::BadRequest(format!("unknown plan '{}'", req.plan)))?;
        let org = self.ledger().get_org(&principal.active_org_id)?;
        self.enforce_seat_capacity_for_tier(&org.org_id, target_tier)?;

        // Instant self-serve $0 Solo activation (no card required)
        if target_tier == AccountTier::Solo {
            let mut rec = self.resolve_org_billing(&org.org_id, org.tier);
            rec.plan_tier = AccountTier::Solo;
            rec.billing_interval = req.interval;
            rec.subscription_status = SubscriptionBillingStatus::Free;
            rec.cancel_at_period_end = false;
            rec.updated_at = Utc::now();
            self.ledger().save_org_billing(rec)?;
            self.apply_org_tier_transition(
                &org.org_id,
                AccountTier::Solo,
                &principal.email,
                "billing.plan.activated_free",
                "Activated Solo Maker ($0/mo, 1 seat, 0% BYOK markup)".to_string(),
            )?;
            let summary = self.get_org_billing_summary(&org.org_id)?;
            return Ok(SubscribePlanResponse {
                activated: true,
                requires_checkout: false,
                subscription_status: SubscriptionBillingStatus::Free.as_str().to_string(),
                plan_tier: AccountTier::Solo,
                billing_interval: req.interval,
                checkout_url: None,
                session_id: None,
                mode: Some("free".to_string()),
                amount_cents: Some(0),
                summary: Some(summary),
            });
        }

        let session = self
            .create_checkout_session_for_org(
                principal,
                target_tier,
                req.interval,
                req.promo_code.as_deref(),
                safe_success_url,
                safe_cancel_url,
            )
            .await?;

        Ok(SubscribePlanResponse {
            activated: false,
            requires_checkout: true,
            subscription_status: self
                .resolve_org_billing(&org.org_id, org.tier)
                .subscription_status
                .as_str()
                .to_string(),
            plan_tier: target_tier,
            billing_interval: req.interval,
            checkout_url: Some(session.checkout_url),
            session_id: Some(session.session_id),
            mode: Some(session.mode),
            amount_cents: Some(session.final_amount_cents),
            summary: None,
        })
    }

    pub async fn create_checkout_session_for_org(
        &self,
        principal: &AuthPrincipal,
        target_tier: AccountTier,
        interval: BillingInterval,
        promo_raw: Option<&str>,
        safe_success_url: String,
        safe_cancel_url: String,
    ) -> Result<BillingCheckoutSession, StudioError> {
        if target_tier == AccountTier::Solo {
            return Err(StudioError::BadRequest(
                "Solo Maker is free — activate directly via POST /api/billing/subscribe"
                    .to_string(),
            ));
        }
        let org = self.ledger().get_org(&principal.active_org_id)?;
        self.enforce_seat_capacity_for_tier(&org.org_id, target_tier)?;

        let plan = billing_plan_for_tier(target_tier);
        let base_amount_cents = plan.charge_amount_cents(interval);
        let clean_promo = promo_raw
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_uppercase());
        let (final_amount_cents, discount_cents, applied_promo) =
            if let Some(ref code) = clean_promo {
                let offer = resolve_promo_code(code, target_tier).ok_or_else(|| {
                    StudioError::BadRequest(format!(
                        "promo code '{code}' is invalid or not eligible for {}",
                        plan.name
                    ))
                })?;
                let (final_c, disc_c) =
                    apply_promo_discount_cents(base_amount_cents, offer.discount_bps);
                (final_c, disc_c, Some(offer.code))
            } else {
                (base_amount_cents, 0, None)
            };

        let existing_billing = self.resolve_org_billing(&org.org_id, org.tier);

        // Attempt live Stripe Checkout if configured with matching price ID
        if let (Some(stripe), Some(price_id)) = (
            StripeBillingClient::from_env_opt(),
            resolve_price_id_from_env(target_tier, interval),
        ) {
            let live_sess = stripe
                .create_subscription_checkout(
                    &org.org_id,
                    existing_billing.stripe_customer_id.as_deref(),
                    Some(&principal.email),
                    target_tier,
                    interval,
                    &price_id,
                    &safe_success_url,
                    &safe_cancel_url,
                )
                .await?;
            let checkout_url = live_sess.url.ok_or_else(|| {
                StudioError::UpstreamError("Stripe Checkout response missing url".to_string())
            })?;
            let session = BillingCheckoutSession {
                session_id: live_sess.id,
                org_id: org.org_id.clone(),
                target_tier,
                billing_interval: interval,
                promo_code: applied_promo,
                base_amount_cents,
                discount_cents,
                final_amount_cents,
                currency: "usd".to_string(),
                mode: stripe.mode,
                status: "open".to_string(),
                checkout_url,
                success_url: safe_success_url,
                cancel_url: safe_cancel_url,
                created_at: Utc::now(),
                completed_at: None,
            };
            self.ledger().save_checkout_session(session.clone())?;
            return Ok(session);
        }

        if is_strict_stripe_billing_active() {
            return Err(StudioError::UpstreamError(
                "Live Stripe Checkout is required (configure STRIPE_SECRET_KEY and MEOWACC_STRIPE_PRICE_* env vars)"
                    .to_string(),
            ));
        }

        // Deterministic local simulated checkout flow pointing to same-origin `/checkout`
        let session_id = format!("cs_sim_{}", Uuid::new_v4().simple());
        let checkout_url = format!("/checkout?session_id={session_id}");
        let session = BillingCheckoutSession {
            session_id,
            org_id: org.org_id.clone(),
            target_tier,
            billing_interval: interval,
            promo_code: applied_promo,
            base_amount_cents,
            discount_cents,
            final_amount_cents,
            currency: "usd".to_string(),
            mode: "simulated".to_string(),
            status: "open".to_string(),
            checkout_url,
            success_url: safe_success_url,
            cancel_url: safe_cancel_url,
            created_at: Utc::now(),
            completed_at: None,
        };
        self.ledger().save_checkout_session(session.clone())?;
        Ok(session)
    }

    /// Reconciles a completed Stripe or simulated checkout session and immediately upgrades
    /// the org's tier, seat limit, and synced `HEAV3NS-CODE` native permissions.
    pub async fn sync_checkout_session_for_org(
        &self,
        principal: &AuthPrincipal,
        session_id: &str,
    ) -> Result<OrgBillingSummary, StudioError> {
        let mut session =
            self.get_checkout_session_for_org(&principal.active_org_id, session_id)?;
        if session.status == "complete" {
            return self.get_org_billing_summary(&principal.active_org_id);
        }

        let mut customer_id = format!("cus_sim_{}", &principal.active_org_id);
        let mut subscription_id = format!("sub_sim_{}", Uuid::new_v4().simple());
        if session.mode != "simulated" {
            let stripe = StripeBillingClient::from_env_opt().ok_or_else(|| {
                StudioError::UpstreamError("Stripe client unavailable for session sync".to_string())
            })?;
            let remote = stripe
                .retrieve_checkout_session(&session.session_id)
                .await?;
            let paid = matches!(
                remote.payment_status.as_deref(),
                Some("paid" | "no_payment_required")
            ) || remote.status.as_deref() == Some("complete");
            if !paid {
                return Err(StudioError::Conflict(
                    "Checkout session has not completed payment yet".to_string(),
                ));
            }
            if let Some(ref cid) = remote.customer {
                customer_id = cid.clone();
            }
            if let Some(sid) = remote.subscription_id() {
                subscription_id = sid;
            }
        }

        let now = Utc::now();
        let period_end = now + period_duration(session.billing_interval);
        let mut billing = self.resolve_org_billing(&principal.active_org_id, session.target_tier);
        billing.stripe_customer_id = Some(customer_id);
        billing.stripe_subscription_id = Some(subscription_id.clone());
        billing.stripe_price_id =
            resolve_price_id_from_env(session.target_tier, session.billing_interval);
        billing.plan_tier = session.target_tier;
        billing.billing_interval = session.billing_interval;
        billing.subscription_status = SubscriptionBillingStatus::Active;
        billing.current_period_end = Some(period_end);
        billing.cancel_at_period_end = false;
        billing.promo_code = session.promo_code.clone();
        billing.updated_at = now;
        self.ledger().save_org_billing(billing)?;

        session.status = "complete".to_string();
        session.completed_at = Some(now);
        self.ledger().save_checkout_session(session.clone())?;

        let plan = billing_plan_for_tier(session.target_tier);
        self.ledger().save_billing_invoice(BillingInvoiceRecord {
            invoice_id: format!("inv_{}", Uuid::new_v4().simple()),
            org_id: principal.active_org_id.clone(),
            stripe_subscription_id: Some(subscription_id),
            plan_tier: session.target_tier,
            billing_interval: session.billing_interval,
            status: "paid".to_string(),
            amount_due_cents: session.final_amount_cents,
            amount_paid_cents: session.final_amount_cents,
            currency: session.currency.clone(),
            description: Some(format!(
                "{} ({} subscription{})",
                plan.name,
                session.billing_interval.as_str(),
                session
                    .promo_code
                    .as_deref()
                    .map(|p| format!(" · promo {p}"))
                    .unwrap_or_default()
            )),
            hosted_invoice_url: None,
            period_start: Some(now),
            period_end: Some(period_end),
            created_at: now,
        })?;

        self.apply_org_tier_transition(
            &principal.active_org_id,
            session.target_tier,
            &principal.email,
            "billing.checkout.completed",
            format!(
                "Subscribed to {} ({}) · ${:.2} paid (session {})",
                plan.name,
                session.billing_interval.as_str(),
                (session.final_amount_cents as f64) / 100.0,
                session.session_id
            ),
        )?;

        self.get_org_billing_summary(&principal.active_org_id)
    }

    /// In-place subscription tier or billing-interval switch (GALXAI `/subscription/change`).
    pub fn change_org_subscription_plan(
        &self,
        principal: &AuthPrincipal,
        req: ChangeSubscriptionPlanRequest,
    ) -> Result<OrgBillingSummary, StudioError> {
        let target_tier = parse_plan_code_or_tier(&req.plan)
            .ok_or_else(|| StudioError::BadRequest(format!("unknown plan '{}'", req.plan)))?;
        let org = self.ledger().get_org(&principal.active_org_id)?;
        self.enforce_seat_capacity_for_tier(&org.org_id, target_tier)?;

        let mut billing = self.resolve_org_billing(&org.org_id, org.tier);
        let now = Utc::now();
        let period_end = now + period_duration(req.interval);
        let plan = billing_plan_for_tier(target_tier);

        if target_tier == AccountTier::Solo {
            billing.plan_tier = AccountTier::Solo;
            billing.billing_interval = req.interval;
            billing.subscription_status = SubscriptionBillingStatus::Free;
            billing.cancel_at_period_end = false;
            billing.current_period_end = None;
            billing.updated_at = now;
            self.ledger().save_org_billing(billing)?;
            self.apply_org_tier_transition(
                &org.org_id,
                AccountTier::Solo,
                &principal.email,
                "billing.subscription.downgraded",
                "Switched workspace to Solo Maker ($0/mo)".to_string(),
            )?;
            return self.get_org_billing_summary(&org.org_id);
        }

        let base_cents = plan.charge_amount_cents(req.interval);
        let (final_cents, applied_promo) = if let Some(code) = req
            .promo_code
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let offer = resolve_promo_code(code, target_tier).ok_or_else(|| {
                StudioError::BadRequest(format!(
                    "promo code '{}' is invalid or not eligible for {}",
                    code, plan.name
                ))
            })?;
            let (f, _) = apply_promo_discount_cents(base_cents, offer.discount_bps);
            (f, Some(offer.code))
        } else {
            (base_cents, billing.promo_code.clone())
        };

        let sub_id = billing
            .stripe_subscription_id
            .clone()
            .unwrap_or_else(|| format!("sub_sim_{}", Uuid::new_v4().simple()));
        billing.stripe_subscription_id = Some(sub_id.clone());
        billing.plan_tier = target_tier;
        billing.billing_interval = req.interval;
        billing.subscription_status = SubscriptionBillingStatus::Active;
        billing.current_period_end = Some(period_end);
        billing.cancel_at_period_end = false;
        billing.promo_code = applied_promo;
        billing.updated_at = now;
        self.ledger().save_org_billing(billing)?;

        self.ledger().save_billing_invoice(BillingInvoiceRecord {
            invoice_id: format!("inv_{}", Uuid::new_v4().simple()),
            org_id: org.org_id.clone(),
            stripe_subscription_id: Some(sub_id),
            plan_tier: target_tier,
            billing_interval: req.interval,
            status: "paid".to_string(),
            amount_due_cents: final_cents,
            amount_paid_cents: final_cents,
            currency: "usd".to_string(),
            description: Some(format!(
                "Plan switch to {} ({})",
                plan.name,
                req.interval.as_str()
            )),
            hosted_invoice_url: None,
            period_start: Some(now),
            period_end: Some(period_end),
            created_at: now,
        })?;

        self.apply_org_tier_transition(
            &org.org_id,
            target_tier,
            &principal.email,
            "billing.subscription.changed",
            format!(
                "Switched subscription to {} ({})",
                plan.name,
                req.interval.as_str()
            ),
        )?;

        self.get_org_billing_summary(&org.org_id)
    }

    pub async fn create_billing_portal_session_for_org(
        &self,
        principal: &AuthPrincipal,
        req: CreatePortalSessionRequest,
        safe_return_url: String,
    ) -> Result<BillingSessionUrlResponse, StudioError> {
        let org = self.ledger().get_org(&principal.active_org_id)?;
        let mut billing = self.resolve_org_billing(&org.org_id, org.tier);

        if let (Some(stripe), Some(customer_id)) = (
            StripeBillingClient::from_env_opt(),
            billing
                .stripe_customer_id
                .as_deref()
                .filter(|c| !c.starts_with("cus_sim_")),
        ) {
            let portal = stripe
                .create_portal_session(customer_id, &safe_return_url)
                .await?;
            return Ok(BillingSessionUrlResponse {
                url: portal.url,
                session_id: portal.id,
                mode: stripe.mode,
                summary: None,
            });
        }

        // Local portal actions (`subscription_cancel` / `subscription_resume`)
        match req.flow.as_deref() {
            Some("subscription_cancel") => {
                billing.cancel_at_period_end = true;
                billing.updated_at = Utc::now();
                self.ledger().save_org_billing(billing)?;
                let _ = self.ledger().record_org_audit(OrgAuditEntry {
                    id: format!("aud_{}", Uuid::new_v4().simple()),
                    org_id: org.org_id.clone(),
                    action: "billing.subscription.cancel_scheduled".to_string(),
                    actor: principal.email.clone(),
                    detail: "Scheduled subscription cancellation at current period end".to_string(),
                    created_at: Utc::now(),
                });
            }
            Some("subscription_resume") => {
                billing.cancel_at_period_end = false;
                billing.updated_at = Utc::now();
                self.ledger().save_org_billing(billing)?;
                let _ = self.ledger().record_org_audit(OrgAuditEntry {
                    id: format!("aud_{}", Uuid::new_v4().simple()),
                    org_id: org.org_id.clone(),
                    action: "billing.subscription.resumed".to_string(),
                    actor: principal.email.clone(),
                    detail: "Resumed subscription renewal".to_string(),
                    created_at: Utc::now(),
                });
            }
            _ => {}
        }

        let summary = self.get_org_billing_summary(&org.org_id)?;
        Ok(BillingSessionUrlResponse {
            url: safe_return_url,
            session_id: format!("bps_sim_{}", Uuid::new_v4().simple()),
            mode: "simulated".to_string(),
            summary: Some(summary),
        })
    }

    /// Handles verified, idempotent Stripe webhooks (`checkout.session.completed`,
    /// `customer.subscription.updated`, `customer.subscription.deleted`, `invoice.paid`,
    /// `invoice.payment_failed`).
    pub fn process_stripe_webhook(
        &self,
        signature_header: Option<&str>,
        raw_body: &[u8],
    ) -> Result<(bool, String), StudioError> {
        let secret = read_stripe_webhook_secret().ok_or_else(|| {
            StudioError::Forbidden(
                "STRIPE_WEBHOOK_SECRET is not configured on this server".to_string(),
            )
        })?;
        let sig = signature_header.ok_or(StudioError::Unauthorized)?;
        verify_stripe_webhook_signature(sig, raw_body, &secret)?;

        let envelope: Value = serde_json::from_slice(raw_body)
            .map_err(|e| StudioError::BadRequest(format!("invalid webhook JSON: {e}")))?;
        let event_id = envelope
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| StudioError::BadRequest("webhook missing event id".to_string()))?;
        let event_type = envelope
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string();
        let livemode = envelope
            .get("livemode")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let event_created = envelope.get("created").and_then(Value::as_i64);

        let claimed = self
            .ledger()
            .claim_webhook_event(BillingWebhookEventRecord {
                event_id: event_id.to_string(),
                event_type: event_type.clone(),
                livemode,
                processed_at: Utc::now(),
            })?;
        if !claimed {
            return Ok((true, event_type));
        }

        let obj = envelope
            .get("data")
            .and_then(|d| d.get("object"))
            .unwrap_or(&Value::Null);
        let meta = obj.get("metadata");
        let meta_org = meta
            .and_then(|m| m.get("org_id"))
            .and_then(Value::as_str)
            .or_else(|| obj.get("client_reference_id").and_then(Value::as_str))
            .map(ToString::to_string);
        let customer_id = obj.get("customer").and_then(Value::as_str);
        let sub_id = obj.get("subscription").and_then(Value::as_str).or_else(|| {
            if event_type.starts_with("customer.subscription.") {
                obj.get("id").and_then(Value::as_str)
            } else {
                None
            }
        });

        let resolved_org = meta_org
            .or_else(|| {
                sub_id
                    .and_then(|sid| self.ledger().find_org_billing_by_subscription(sid))
                    .map(|b| b.org_id)
            })
            .or_else(|| {
                customer_id
                    .and_then(|cid| self.ledger().find_org_billing_by_customer(cid))
                    .map(|b| b.org_id)
            });

        let Some(org_id) = resolved_org else {
            return Ok((false, event_type));
        };
        let Ok(org) = self.ledger().get_org(&org_id) else {
            return Ok((false, event_type));
        };

        let mut billing = self.resolve_org_billing(&org_id, org.tier);
        if let (Some(prev), Some(curr)) = (billing.last_event_created, event_created) {
            if curr < prev && event_type.starts_with("customer.subscription.") {
                return Ok((false, event_type));
            }
        }

        let price_id = obj
            .get("items")
            .and_then(|i| i.get("data"))
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(|item| item.get("price"))
            .and_then(|p| p.get("id"))
            .and_then(Value::as_str);

        let meta_tier = meta
            .and_then(|m| m.get("tier"))
            .and_then(Value::as_str)
            .and_then(parse_plan_code_or_tier)
            .or_else(|| {
                price_id
                    .and_then(resolve_tier_from_price_id_env)
                    .map(|(t, _)| t)
            });
        let meta_interval = meta
            .and_then(|m| m.get("interval"))
            .and_then(Value::as_str)
            .and_then(BillingInterval::parse)
            .or_else(|| {
                price_id
                    .and_then(resolve_tier_from_price_id_env)
                    .map(|(_, i)| i)
            });

        match event_type.as_str() {
            "checkout.session.completed" | "customer.subscription.updated" => {
                let target_tier = meta_tier.unwrap_or(billing.plan_tier);
                let interval = meta_interval.unwrap_or(billing.billing_interval);
                let status_str = obj
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("active");
                let status = if event_type == "checkout.session.completed" {
                    SubscriptionBillingStatus::Active
                } else {
                    SubscriptionBillingStatus::parse(status_str)
                };
                if let Some(cid) = customer_id {
                    billing.stripe_customer_id = Some(cid.to_string());
                }
                if let Some(sid) = sub_id {
                    billing.stripe_subscription_id = Some(sid.to_string());
                }
                if let Some(pid) = price_id {
                    billing.stripe_price_id = Some(pid.to_string());
                }
                billing.plan_tier = target_tier;
                billing.billing_interval = interval;
                billing.subscription_status = status;
                billing.cancel_at_period_end = obj
                    .get("cancel_at_period_end")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if let Some(ts) = obj.get("current_period_end").and_then(Value::as_i64) {
                    billing.current_period_end = Utc.timestamp_opt(ts, 0).single();
                }
                billing.last_event_created = event_created;
                billing.updated_at = Utc::now();
                self.ledger().save_org_billing(billing)?;
                if status.is_paid_entitled() {
                    let _ = self.apply_org_tier_transition(
                        &org_id,
                        target_tier,
                        "stripe-webhook",
                        "billing.webhook.entitled",
                        format!(
                            "Stripe webhook {event_type} ({event_id}) activated {}",
                            target_tier.label()
                        ),
                    );
                }
            }
            "customer.subscription.deleted" => {
                billing.plan_tier = AccountTier::Solo;
                billing.subscription_status = SubscriptionBillingStatus::Canceled;
                billing.cancel_at_period_end = false;
                billing.last_event_created = event_created;
                billing.updated_at = Utc::now();
                self.ledger().save_org_billing(billing)?;
                let _ = self.apply_org_tier_transition(
                    &org_id,
                    AccountTier::Solo,
                    "stripe-webhook",
                    "billing.webhook.canceled",
                    format!("Stripe subscription canceled ({event_id}); reverted to Solo Maker"),
                );
            }
            "invoice.paid" => {
                let inv_id = obj
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or(event_id)
                    .to_string();
                let due = obj.get("amount_due").and_then(Value::as_i64).unwrap_or(0);
                let paid = obj
                    .get("amount_paid")
                    .and_then(Value::as_i64)
                    .unwrap_or(due);
                let currency = obj
                    .get("currency")
                    .and_then(Value::as_str)
                    .unwrap_or("usd")
                    .to_string();
                let _ = self.ledger().save_billing_invoice(BillingInvoiceRecord {
                    invoice_id: inv_id,
                    org_id: org_id.clone(),
                    stripe_subscription_id: sub_id.map(ToString::to_string),
                    plan_tier: billing.plan_tier,
                    billing_interval: billing.billing_interval,
                    status: "paid".to_string(),
                    amount_due_cents: due,
                    amount_paid_cents: paid,
                    currency,
                    description: Some(format!("{} recurring invoice", billing.plan_tier.label())),
                    hosted_invoice_url: obj
                        .get("hosted_invoice_url")
                        .and_then(Value::as_str)
                        .map(ToString::to_string),
                    period_start: obj
                        .get("period_start")
                        .and_then(Value::as_i64)
                        .and_then(|t| Utc.timestamp_opt(t, 0).single()),
                    period_end: obj
                        .get("period_end")
                        .and_then(Value::as_i64)
                        .and_then(|t| Utc.timestamp_opt(t, 0).single()),
                    created_at: Utc::now(),
                });
            }
            "invoice.payment_failed" => {
                billing.subscription_status = SubscriptionBillingStatus::PastDue;
                billing.updated_at = Utc::now();
                self.ledger().save_org_billing(billing)?;
            }
            _ => {}
        }

        Ok((false, event_type))
    }
}
