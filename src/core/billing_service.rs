// [LAYER: CORE]
//! Subscription billing, Stripe Checkout / Portal / Subscription orchestration, promo evaluation,
//! duplicate-subscription & seat-capacity guards, active Stripe reconciliation, and hardened
//! out-of-order idempotent Stripe webhook state machine ported from GALXAI.

use chrono::{DateTime, Duration, TimeZone, Utc};
use serde_json::Value;
use uuid::Uuid;

use crate::core::StudioService;
use crate::domain::{
    apply_promo_discount_cents, billing_plan_for_tier, estimate_ide_tco_savings,
    list_billing_plans, list_workspace_archetypes, parse_plan_code_or_tier, resolve_promo_code,
    tier_rank, AccountTier, AuthPrincipal, BillingCheckoutSession, BillingInterval,
    BillingInvoiceRecord, BillingPlansResponse, BillingSessionUrlResponse,
    BillingWebhookEventRecord, ChangeSubscriptionPlanRequest, CompleteOnboardingRequest,
    CreatePortalSessionRequest, CreateSeatRequest, OnboardingStage, OnboardingStatusResponse,
    OrgAuditEntry, OrgBillingRecord, OrgBillingSummary, SeatRole, SeatStatus, StripeReadinessView,
    StudioError, SubscribePlanRequest, SubscribePlanResponse, SubscriptionBillingStatus,
};
use crate::infrastructure::{
    is_strict_stripe_billing_active, read_billing_portal_config_id, read_stripe_webhook_secret,
    resolve_price_id_from_env, resolve_tier_from_price_id_env, stripe_readiness_view,
    stripe_readiness_with_probe, verify_stripe_webhook_signature, StripeBillingClient,
    StripeSubscriptionResp,
};

fn period_duration(interval: BillingInterval) -> Duration {
    match interval {
        BillingInterval::Monthly => Duration::days(30),
        BillingInterval::Annual => Duration::days(365),
    }
}

fn is_no_such_customer_err(err: &StudioError) -> bool {
    err.to_string()
        .to_ascii_lowercase()
        .contains("no such customer")
}

fn is_no_such_subscription_err(err: &StudioError) -> bool {
    err.to_string()
        .to_ascii_lowercase()
        .contains("no such subscription")
}

fn sub_priority(status: SubscriptionBillingStatus) -> u8 {
    match status {
        SubscriptionBillingStatus::Active => 4,
        SubscriptionBillingStatus::Trialing => 3,
        SubscriptionBillingStatus::PastDue => 2,
        SubscriptionBillingStatus::Incomplete => 1,
        SubscriptionBillingStatus::Paused
        | SubscriptionBillingStatus::Unpaid
        | SubscriptionBillingStatus::Canceled
        | SubscriptionBillingStatus::Free
        | SubscriptionBillingStatus::Unsubscribed => 0,
    }
}

fn unix_to_utc(ts: Option<i64>) -> Option<DateTime<Utc>> {
    ts.and_then(|s| Utc.timestamp_opt(s, 0).single())
}

fn is_stale_subscription_event(existing_ts: Option<i64>, incoming_ts: Option<i64>) -> bool {
    matches!((existing_ts, incoming_ts), (Some(prev), Some(curr)) if curr < prev)
}

fn record_event_timestamp(target: &mut OrgBillingRecord, ts: Option<i64>) {
    if let Some(t) = ts {
        target.last_event_created = Some(target.last_event_created.map_or(t, |prev| prev.max(t)));
    }
}

fn extract_invoice_subscription_id(obj: &Value) -> Option<&str> {
    obj.get("subscription")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            obj.get("parent")
                .and_then(|p| p.get("subscription_details"))
                .and_then(|sd| sd.get("subscription"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
}

fn extract_subscription_period_end(obj: &Value) -> Option<DateTime<Utc>> {
    let raw = obj
        .get("current_period_end")
        .and_then(Value::as_i64)
        .or_else(|| {
            obj.get("items")
                .and_then(|i| i.get("data"))
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(|item| item.get("current_period_end"))
                .and_then(Value::as_i64)
        });
    unix_to_utc(raw)
}

impl StudioService {
    pub fn billing_plans_catalog(&self) -> BillingPlansResponse {
        BillingPlansResponse {
            plans: list_billing_plans(),
            tco_benchmark_example: estimate_ide_tco_savings(AccountTier::Studio, 10, true),
            stripe: stripe_readiness_view().redacted(),
        }
    }

    pub async fn stripe_readiness_report(&self, probe_live: bool) -> StripeReadinessView {
        stripe_readiness_with_probe(probe_live).await
    }

    pub fn list_all_org_billing_records(&self) -> Vec<OrgBillingRecord> {
        self.ledger().list_all_org_billing()
    }

    pub fn list_billing_webhook_events(
        &self,
        org_id: Option<&str>,
        limit: usize,
    ) -> Vec<BillingWebhookEventRecord> {
        self.ledger().list_webhook_events(org_id, limit)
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
            finops_enabled: org.finops_enabled,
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
        let skip_finops = req.skip_finops || req.finops_enabled == Some(false);
        if skip_finops {
            org.finops_enabled = false;
            org.monthly_budget_usd = 0.0;
            if org.tier == AccountTier::Solo && org.cost_center_code.trim().is_empty() {
                org.cost_center_code = "PERSONAL".to_string();
            }
            if org.tier == AccountTier::Solo {
                for mut seat in self.ledger().list_seats(&org.org_id) {
                    if seat.role == SeatRole::Owner && seat.monthly_budget_cap_usd.is_some() {
                        seat.monthly_budget_cap_usd = None;
                        let _ = self.ledger().save_seat(seat);
                    }
                }
            }
        } else {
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
                if !budget.is_finite() || !(0.0..=10_000_000.0).contains(&budget) {
                    return Err(StudioError::BadRequest(
                        "monthly_budget_usd must be a non-negative finite number".to_string(),
                    ));
                }
                org.monthly_budget_usd = budget;
            }
            if let Some(explicit_finops) = req.finops_enabled {
                org.finops_enabled = explicit_finops;
            } else if org.tier == AccountTier::Solo {
                org.finops_enabled = org.monthly_budget_usd > 0.0
                    || (!org.cost_center_code.is_empty()
                        && !org.cost_center_code.eq_ignore_ascii_case("PERSONAL"));
            } else {
                org.finops_enabled = true;
            }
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
        if matches!(target_tier, AccountTier::Studio | AccountTier::Enterprise) {
            org.finops_enabled = true;
            if org.cost_center_code.eq_ignore_ascii_case("PERSONAL") {
                org.cost_center_code = target_tier.default_cost_center_code().to_string();
            }
            if org.monthly_budget_usd <= 0.0 {
                org.monthly_budget_usd = match target_tier {
                    AccountTier::Studio => 1_200.0,
                    AccountTier::Enterprise => 12_000.0,
                    AccountTier::Solo | AccountTier::Native => 0.0,
                };
            }
        }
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

    fn apply_stripe_subscription_record(
        rec: &mut OrgBillingRecord,
        sub: &StripeSubscriptionResp,
        hint_tier: Option<AccountTier>,
        hint_interval: Option<BillingInterval>,
        fallback_tier: AccountTier,
    ) -> AccountTier {
        let price_id = sub
            .first_item()
            .and_then(|item| item.price.as_ref())
            .map(|p| p.id.clone());
        let from_price = price_id.as_deref().and_then(resolve_tier_from_price_id_env);
        let from_meta_tier = sub
            .metadata
            .get("plan_tier")
            .or_else(|| sub.metadata.get("tier"))
            .or_else(|| sub.metadata.get("plan_code"))
            .and_then(|s| parse_plan_code_or_tier(s));
        let from_meta_interval = sub
            .metadata
            .get("billing_interval")
            .or_else(|| sub.metadata.get("interval"))
            .and_then(|s| BillingInterval::parse(s));

        let status = SubscriptionBillingStatus::parse(&sub.status);
        let resolved_tier = from_price
            .map(|(t, _)| t)
            .or(from_meta_tier)
            .or(hint_tier)
            .unwrap_or(fallback_tier);
        let resolved_interval = from_price
            .map(|(_, i)| i)
            .or(from_meta_interval)
            .or(hint_interval)
            .unwrap_or(rec.billing_interval);

        if let Some(ref cid) = sub.customer {
            if !cid.trim().is_empty() {
                rec.stripe_customer_id = Some(cid.clone());
            }
        }
        rec.stripe_subscription_id = Some(sub.id.clone());
        if price_id.is_some() {
            rec.stripe_price_id = price_id;
        }
        rec.billing_interval = resolved_interval;
        rec.subscription_status = status;
        rec.current_period_end = unix_to_utc(sub.effective_period_end());
        rec.cancel_at_period_end = sub.cancel_at_period_end;
        record_event_timestamp(rec, sub.created);
        let effective_tier = if status.is_paid_entitled() {
            resolved_tier
        } else {
            AccountTier::Solo
        };
        rec.plan_tier = effective_tier;
        rec.updated_at = Utc::now();
        effective_tier
    }

    pub async fn sync_customer_invoices_live(
        &self,
        org_id: &str,
        fallback_tier: AccountTier,
        fallback_interval: BillingInterval,
    ) -> Vec<BillingInvoiceRecord> {
        let billing = self.resolve_org_billing(org_id, fallback_tier);
        if let (Some(stripe), Some(cid)) = (
            StripeBillingClient::from_env_opt(),
            billing
                .stripe_customer_id
                .as_deref()
                .filter(|c| c.starts_with("cus_") && !c.starts_with("cus_sim_")),
        ) {
            if let Ok(list) = stripe.list_customer_invoices(cid, 25).await {
                for item in list.data {
                    let created_at = unix_to_utc(Some(item.created)).unwrap_or_else(Utc::now);
                    let stripe_sub_id = item.effective_subscription_id();
                    let _ = self.ledger().save_billing_invoice(BillingInvoiceRecord {
                        invoice_id: item.id,
                        org_id: org_id.to_string(),
                        stripe_subscription_id: stripe_sub_id,
                        plan_tier: billing.plan_tier,
                        billing_interval: fallback_interval,
                        status: item.status.unwrap_or_else(|| "open".to_string()),
                        amount_due_cents: item.amount_due,
                        amount_paid_cents: item.amount_paid,
                        currency: if item.currency.trim().is_empty() {
                            "usd".to_string()
                        } else {
                            item.currency
                        },
                        description: item.description.or_else(|| {
                            Some(format!("{} Stripe invoice", billing.plan_tier.label()))
                        }),
                        hosted_invoice_url: item.hosted_invoice_url,
                        period_start: unix_to_utc(item.period_start),
                        period_end: unix_to_utc(item.period_end),
                        created_at,
                    });
                }
            }
        }
        self.ledger().list_billing_invoices(org_id, 25)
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
            stripe: stripe_readiness_view().redacted(),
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
    /// - Studio / Enterprise creates a live Stripe Checkout Session (with duplicate-subscription
    ///   prevention & idempotent customer self-healing) or a first-class interactive `/checkout`
    ///   session locally when Stripe isn't configured.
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
            if rec
                .stripe_subscription_id
                .as_deref()
                .is_some_and(|s| s.starts_with("sub_") && !s.starts_with("sub_sim_"))
                && rec.subscription_status.is_paid_entitled()
                && is_strict_stripe_billing_active()
            {
                return Err(StudioError::Conflict(
                    "Active Stripe subscription detected; cancel at period end via the Billing Portal to downgrade to Solo Maker"
                        .to_string(),
                ));
            }
            rec.plan_tier = AccountTier::Solo;
            rec.billing_interval = req.interval;
            rec.subscription_status = SubscriptionBillingStatus::Free;
            rec.cancel_at_period_end = false;
            if req.skip_finops {
                rec.onboarding_completed = true;
                if rec.archetype.is_none() {
                    rec.archetype = Some("solo_hacker".to_string());
                }
            }
            rec.updated_at = Utc::now();
            self.ledger().save_org_billing(rec)?;
            if req.skip_finops {
                let mut updated_org = self.ledger().get_org(&org.org_id)?;
                updated_org.finops_enabled = false;
                updated_org.monthly_budget_usd = 0.0;
                if updated_org.cost_center_code.trim().is_empty()
                    || updated_org
                        .cost_center_code
                        .eq_ignore_ascii_case("R&D-6240")
                {
                    updated_org.cost_center_code = "PERSONAL".to_string();
                }
                self.ledger().save_org(updated_org)?;
                for mut seat in self.ledger().list_seats(&org.org_id) {
                    if seat.role == SeatRole::Owner && seat.monthly_budget_cap_usd.is_some() {
                        seat.monthly_budget_cap_usd = None;
                        let _ = self.ledger().save_seat(seat);
                    }
                }
            }
            self.apply_org_tier_transition(
                &org.org_id,
                AccountTier::Solo,
                &principal.email,
                "billing.plan.activated_free",
                if req.skip_finops {
                    "Activated Solo Maker ($0/mo, 1 seat, 0% BYOK markup; FinOps optional/skipped)"
                        .to_string()
                } else {
                    "Activated Solo Maker ($0/mo, 1 seat, 0% BYOK markup)".to_string()
                },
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

        let mut existing_billing = self.resolve_org_billing(&org.org_id, org.tier);

        // Live Stripe Checkout flow with GALXAI duplicate-subscription guard & customer self-healing
        if let (Some(stripe), Some(price_id)) = (
            StripeBillingClient::from_env_opt(),
            resolve_price_id_from_env(target_tier, interval),
        ) {
            if let Some(sub_id) = existing_billing
                .stripe_subscription_id
                .clone()
                .filter(|s| s.starts_with("sub_") && !s.starts_with("sub_sim_"))
            {
                match stripe.retrieve_subscription(&sub_id).await {
                    Ok(sub) => {
                        if SubscriptionBillingStatus::parse(&sub.status).is_paid_entitled() {
                            return Err(StudioError::Conflict(
                                "Workspace already has an active Stripe subscription; switch plans or intervals directly without creating a duplicate subscription"
                                    .to_string(),
                            ));
                        }
                    }
                    Err(err) if is_no_such_subscription_err(&err) => {
                        existing_billing.stripe_subscription_id = None;
                        existing_billing.stripe_price_id = None;
                        existing_billing.updated_at = Utc::now();
                        let _ = self.ledger().save_org_billing(existing_billing.clone());
                    }
                    Err(_) if existing_billing.subscription_status.is_paid_entitled() => {
                        return Err(StudioError::Conflict(
                            "Workspace already has an active Stripe subscription; switch plans or intervals directly without creating a duplicate subscription"
                                .to_string(),
                        ));
                    }
                    Err(_) => {}
                }
            }

            let bucket = Utc::now().timestamp() / 60;
            let customer_id = if let Some(cid) = existing_billing
                .stripe_customer_id
                .clone()
                .filter(|c| c.starts_with("cus_") && !c.starts_with("cus_sim_"))
            {
                cid
            } else {
                let cust_idem = format!("cust_{}_{bucket}", org.org_id);
                let cust = stripe
                    .create_customer_idempotent(
                        Some(&principal.email),
                        Some(&org.name),
                        &org.org_id,
                        Some(&cust_idem),
                    )
                    .await?;
                existing_billing.stripe_customer_id = Some(cust.id.clone());
                existing_billing.updated_at = Utc::now();
                let _ = self.ledger().save_org_billing(existing_billing.clone());
                cust.id
            };

            let tier_slug = format!("{target_tier:?}").to_ascii_lowercase();
            let sess_idem = format!(
                "subchk_{}_{}_{}_{bucket}",
                org.org_id,
                tier_slug,
                interval.as_str()
            );
            let live_sess = match stripe
                .create_subscription_checkout(
                    &org.org_id,
                    Some(&customer_id),
                    Some(&principal.email),
                    target_tier,
                    interval,
                    &price_id,
                    &safe_success_url,
                    &safe_cancel_url,
                    Some(&sess_idem),
                )
                .await
            {
                Ok(s) => s,
                Err(err) if is_no_such_customer_err(&err) => {
                    let replace_idem = format!("cust_re_{}_{customer_id}_{bucket}", org.org_id);
                    let cust = stripe
                        .create_customer_idempotent(
                            Some(&principal.email),
                            Some(&org.name),
                            &org.org_id,
                            Some(&replace_idem),
                        )
                        .await?;
                    existing_billing.stripe_customer_id = Some(cust.id.clone());
                    existing_billing.updated_at = Utc::now();
                    let _ = self.ledger().save_org_billing(existing_billing.clone());
                    stripe
                        .create_subscription_checkout(
                            &org.org_id,
                            Some(&cust.id),
                            Some(&principal.email),
                            target_tier,
                            interval,
                            &price_id,
                            &safe_success_url,
                            &safe_cancel_url,
                            Some(&format!("{sess_idem}_r")),
                        )
                        .await?
                }
                Err(err) => return Err(err),
            };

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
                "Live Stripe Checkout is required (configure STRIPE_SECRET_KEY and STRIPE_PRICE_* env vars)"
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
    /// Supports retrieving live `cs_...` sessions directly from Stripe even after container restarts
    /// with fail-closed org ownership verification.
    pub async fn sync_checkout_session_for_org(
        &self,
        principal: &AuthPrincipal,
        session_id: &str,
    ) -> Result<OrgBillingSummary, StudioError> {
        let clean_sid = session_id.trim();
        let org = self.ledger().get_org(&principal.active_org_id)?;
        let local_session_opt = self.ledger().get_checkout_session(clean_sid);

        if let Some(ref local) = local_session_opt {
            if local.org_id != org.org_id {
                return Err(StudioError::Forbidden(
                    "checkout session belongs to another organization".to_string(),
                ));
            }
            if local.status == "complete" {
                return self.get_org_billing_summary(&org.org_id);
            }
        }

        let is_simulated = local_session_opt
            .as_ref()
            .is_some_and(|s| s.mode == "simulated");

        if !is_simulated {
            if let Some(stripe) = StripeBillingClient::from_env_opt() {
                let remote = stripe.retrieve_checkout_session(clean_sid).await?;
                let mut billing = self.resolve_org_billing(&org.org_id, org.tier);

                let meta_org = remote
                    .metadata
                    .get("org_id")
                    .map(String::as_str)
                    .or(remote.client_reference_id.as_deref())
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let matches_org = meta_org == Some(org.org_id.as_str())
                    || (meta_org.is_none()
                        && remote
                            .customer
                            .as_deref()
                            .is_some_and(|c| billing.stripe_customer_id.as_deref() == Some(c)));
                if !matches_org {
                    return Err(StudioError::Forbidden(
                        "Stripe Checkout Session does not belong to this workspace".to_string(),
                    ));
                }
                if let Some(ref mode) = remote.mode {
                    if mode != "subscription" {
                        return Err(StudioError::BadRequest(format!(
                            "Checkout Session '{}' is mode '{}', expected 'subscription'",
                            remote.id, mode
                        )));
                    }
                }

                let hint_tier = remote
                    .metadata
                    .get("plan_tier")
                    .or_else(|| remote.metadata.get("tier"))
                    .or_else(|| remote.metadata.get("plan_code"))
                    .and_then(|s| parse_plan_code_or_tier(s))
                    .or_else(|| local_session_opt.as_ref().map(|s| s.target_tier));
                let hint_interval = remote
                    .metadata
                    .get("billing_interval")
                    .or_else(|| remote.metadata.get("interval"))
                    .and_then(|s| BillingInterval::parse(s))
                    .or_else(|| local_session_opt.as_ref().map(|s| s.billing_interval));

                let expanded_sub = if let Some(sub) = remote.expanded_subscription() {
                    Some(sub)
                } else if let Some(sub_id) = remote.subscription_id() {
                    Some(stripe.retrieve_subscription(&sub_id).await?)
                } else {
                    None
                };

                let effective_tier = if let Some(ref sub) = expanded_sub {
                    if let Some(ref cid) = remote.customer {
                        if !cid.trim().is_empty() {
                            billing.stripe_customer_id = Some(cid.clone());
                        }
                    }
                    let eff = Self::apply_stripe_subscription_record(
                        &mut billing,
                        sub,
                        hint_tier,
                        hint_interval,
                        org.tier,
                    );
                    self.ledger().save_org_billing(billing.clone())?;
                    eff
                } else {
                    let paid_or_complete = remote.status.as_deref() == Some("complete")
                        && matches!(
                            remote.payment_status.as_deref(),
                            Some("paid" | "no_payment_required")
                        );
                    if !paid_or_complete {
                        return Err(StudioError::Conflict(
                            "Checkout session has not completed payment yet".to_string(),
                        ));
                    }
                    let tier = hint_tier.unwrap_or(org.tier);
                    let interval = hint_interval.unwrap_or(billing.billing_interval);
                    if let Some(ref cid) = remote.customer {
                        billing.stripe_customer_id = Some(cid.clone());
                    }
                    if let Some(sid) = remote.subscription_id() {
                        billing.stripe_subscription_id = Some(sid);
                    }
                    billing.plan_tier = tier;
                    billing.billing_interval = interval;
                    billing.subscription_status = SubscriptionBillingStatus::Active;
                    billing.cancel_at_period_end = false;
                    billing.updated_at = Utc::now();
                    self.ledger().save_org_billing(billing.clone())?;
                    tier
                };

                if let Some(mut local) = local_session_opt {
                    local.status = "complete".to_string();
                    local.completed_at = Some(Utc::now());
                    let _ = self.ledger().save_checkout_session(local);
                }

                let plan = billing_plan_for_tier(effective_tier);
                self.apply_org_tier_transition(
                    &org.org_id,
                    effective_tier,
                    &principal.email,
                    "billing.checkout.completed",
                    format!(
                        "Synced live Stripe Checkout session {} -> {} ({})",
                        remote.id,
                        plan.name,
                        billing.billing_interval.as_str()
                    ),
                )?;
                let _ = self
                    .sync_customer_invoices_live(
                        &org.org_id,
                        effective_tier,
                        billing.billing_interval,
                    )
                    .await;
                return self.get_org_billing_summary(&org.org_id);
            }
        }

        // Simulated checkout fallback path
        let mut session = local_session_opt.ok_or_else(|| {
            StudioError::NotFound(format!("checkout session '{clean_sid}' not found"))
        })?;
        let now = Utc::now();
        let period_end = now + period_duration(session.billing_interval);
        let customer_id = format!("cus_sim_{}", &principal.active_org_id);
        let subscription_id = format!("sub_sim_{}", Uuid::new_v4().simple());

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
    /// Calls Stripe Subscriptions API with smart proration (`always_invoice` on upgrades or
    /// monthly→annual, `create_prorations` on downgrades) when a live Stripe subscription exists.
    pub async fn change_org_subscription_plan(
        &self,
        principal: &AuthPrincipal,
        req: ChangeSubscriptionPlanRequest,
    ) -> Result<OrgBillingSummary, StudioError> {
        let target_tier = parse_plan_code_or_tier(&req.plan)
            .ok_or_else(|| StudioError::BadRequest(format!("unknown plan '{}'", req.plan)))?;
        let org = self.ledger().get_org(&principal.active_org_id)?;
        self.enforce_seat_capacity_for_tier(&org.org_id, target_tier)?;

        let mut billing = self.resolve_org_billing(&org.org_id, org.tier);
        let plan = billing_plan_for_tier(target_tier);

        // Live Stripe subscription in-place update path
        if let Some(stripe) = StripeBillingClient::from_env_opt() {
            let live_sub_id = if let Some(id) = billing
                .stripe_subscription_id
                .clone()
                .filter(|s| s.starts_with("sub_") && !s.starts_with("sub_sim_"))
            {
                Some(id)
            } else if let Some(cid) = billing
                .stripe_customer_id
                .as_deref()
                .filter(|c| c.starts_with("cus_") && !c.starts_with("cus_sim_"))
            {
                stripe
                    .list_customer_subscriptions(cid, 10)
                    .await
                    .ok()
                    .and_then(|list| {
                        list.data
                            .into_iter()
                            .find(|s| {
                                SubscriptionBillingStatus::parse(&s.status).is_paid_entitled()
                            })
                            .map(|s| s.id)
                    })
            } else {
                None
            };

            if let Some(sub_id) = live_sub_id {
                if target_tier == AccountTier::Solo {
                    return Err(StudioError::BadRequest(
                        "Solo Maker cannot be switched via in-place Stripe price update; use the Billing Portal to cancel at period end"
                            .to_string(),
                    ));
                }
                let target_price_id = resolve_price_id_from_env(target_tier, req.interval)
                    .ok_or_else(|| {
                        StudioError::BadRequest(format!(
                            "Stripe recurring Price ID for '{}' ({}) is not configured",
                            plan.code,
                            req.interval.as_str()
                        ))
                    })?;
                let current_sub = stripe.retrieve_subscription(&sub_id).await?;
                let current_status = SubscriptionBillingStatus::parse(&current_sub.status);
                if !current_status.is_paid_entitled() {
                    return Err(StudioError::Conflict(format!(
                        "Current subscription '{}' is '{}'; start a new Checkout Session to subscribe",
                        current_sub.id, current_sub.status
                    )));
                }
                let first_item = current_sub.first_item().ok_or_else(|| {
                    StudioError::Internal("Stripe subscription missing item".to_string())
                })?;
                let current_price = first_item.price.as_ref().map(|p| p.id.as_str());
                let updated_sub = if current_price == Some(target_price_id.as_str())
                    && !current_sub.cancel_at_period_end
                {
                    current_sub
                } else {
                    let item_id = first_item.id.as_deref().ok_or_else(|| {
                        StudioError::Internal("Stripe subscription item missing id".to_string())
                    })?;
                    let (current_tier, current_interval) = current_price
                        .and_then(resolve_tier_from_price_id_env)
                        .unwrap_or((billing.plan_tier, billing.billing_interval));
                    let proration_behavior = if tier_rank(target_tier) > tier_rank(current_tier)
                        || (tier_rank(target_tier) == tier_rank(current_tier)
                            && req.interval == BillingInterval::Annual
                            && current_interval == BillingInterval::Monthly)
                    {
                        "always_invoice"
                    } else {
                        "create_prorations"
                    };
                    let tier_slug = format!("{target_tier:?}").to_ascii_lowercase();
                    let idem = format!(
                        "sub_chg_{}_{}_{}_{}",
                        org.org_id,
                        tier_slug,
                        req.interval.as_str(),
                        Utc::now().timestamp() / 5
                    );
                    stripe
                        .update_subscription_price(
                            &current_sub.id,
                            item_id,
                            &target_price_id,
                            &org.org_id,
                            target_tier,
                            req.interval,
                            proration_behavior,
                            Some(&idem),
                        )
                        .await?
                };
                let eff = Self::apply_stripe_subscription_record(
                    &mut billing,
                    &updated_sub,
                    Some(target_tier),
                    Some(req.interval),
                    org.tier,
                );
                self.ledger().save_org_billing(billing.clone())?;
                self.apply_org_tier_transition(
                    &org.org_id,
                    eff,
                    &principal.email,
                    "billing.subscription.changed",
                    format!(
                        "Updated live Stripe subscription {} -> {} ({})",
                        updated_sub.id,
                        plan.name,
                        req.interval.as_str()
                    ),
                )?;
                let _ = self
                    .sync_customer_invoices_live(&org.org_id, eff, req.interval)
                    .await;
                return self.get_org_billing_summary(&org.org_id);
            } else if is_strict_stripe_billing_active() && target_tier != AccountTier::Solo {
                return Err(StudioError::BadRequest(
                    "No active Stripe subscription found for this workspace; start Checkout first"
                        .to_string(),
                ));
            }
        }

        // Local / simulated fallback plan switch
        let now = Utc::now();
        let period_end = now + period_duration(req.interval);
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

    /// Active Stripe subscription & invoice reconciliation (`POST /api/billing/sync`),
    /// ported directly from GALXAI's `sync_live_subscription_impl`.
    pub async fn sync_live_subscription_for_org(
        &self,
        principal: &AuthPrincipal,
    ) -> Result<OrgBillingSummary, StudioError> {
        let org = self.ledger().get_org(&principal.active_org_id)?;
        let mut billing = self.resolve_org_billing(&org.org_id, org.tier);

        if let (Some(stripe), Some(cid)) = (
            StripeBillingClient::from_env_opt(),
            billing
                .stripe_customer_id
                .clone()
                .filter(|c| c.starts_with("cus_") && !c.starts_with("cus_sim_")),
        ) {
            let subs = stripe.list_customer_subscriptions(&cid, 10).await?;
            let best = subs.data.into_iter().max_by_key(|s| {
                let st = SubscriptionBillingStatus::parse(&s.status);
                (sub_priority(st), s.effective_period_end().unwrap_or(0))
            });
            let eff = if let Some(sub) = best {
                let e = Self::apply_stripe_subscription_record(
                    &mut billing,
                    &sub,
                    None,
                    None,
                    org.tier,
                );
                self.ledger().save_org_billing(billing.clone())?;
                e
            } else if billing
                .stripe_subscription_id
                .as_deref()
                .is_some_and(|s| s.starts_with("sub_") && !s.starts_with("sub_sim_"))
            {
                billing.stripe_subscription_id = None;
                billing.stripe_price_id = None;
                billing.subscription_status = SubscriptionBillingStatus::Canceled;
                billing.cancel_at_period_end = false;
                billing.plan_tier = AccountTier::Solo;
                billing.updated_at = Utc::now();
                self.ledger().save_org_billing(billing.clone())?;
                AccountTier::Solo
            } else if billing.subscription_status.is_paid_entitled() {
                billing.plan_tier
            } else {
                AccountTier::Solo
            };

            if eff != org.tier {
                self.apply_org_tier_transition(
                    &org.org_id,
                    eff,
                    &principal.email,
                    "billing.subscription.synced",
                    format!(
                        "Reconciled live Stripe subscription state -> {} ({})",
                        eff.label(),
                        billing.subscription_status.as_str()
                    ),
                )?;
            }
            let _ = self
                .sync_customer_invoices_live(&org.org_id, eff, billing.billing_interval)
                .await;
        }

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

        if let Some(stripe) = StripeBillingClient::from_env_opt() {
            if let Some(customer_id) = billing
                .stripe_customer_id
                .as_deref()
                .filter(|c| c.starts_with("cus_") && !c.starts_with("cus_sim_"))
            {
                let portal_cfg = read_billing_portal_config_id();
                let portal = stripe
                    .create_portal_session_with_options(
                        customer_id,
                        &safe_return_url,
                        portal_cfg.as_deref(),
                        req.flow.as_deref(),
                        billing
                            .stripe_subscription_id
                            .as_deref()
                            .filter(|s| s.starts_with("sub_") && !s.starts_with("sub_sim_")),
                    )
                    .await?;
                return Ok(BillingSessionUrlResponse {
                    url: portal.url,
                    session_id: portal.id,
                    mode: stripe.mode,
                    summary: None,
                });
            }
            if is_strict_stripe_billing_active() {
                return Err(StudioError::BadRequest(
                    "No Stripe customer is linked to this workspace yet; upgrade to a paid plan first"
                        .to_string(),
                ));
            }
        } else if is_strict_stripe_billing_active() {
            return Err(StudioError::UpstreamError(
                "Stripe Billing Portal requires STRIPE_SECRET_KEY in strict billing mode"
                    .to_string(),
            ));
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

    /// Handles verified, idempotent, monotonic Stripe webhooks covering all 11 GALXAI platform
    /// subscription lifecycle events with out-of-order protection and claim rollback on write error.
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
                org_id: None,
                outcome: Some("processing".to_string()),
                detail: None,
                processed_at: Utc::now(),
            })?;
        if !claimed {
            return Ok((true, event_type));
        }

        let res = self.apply_stripe_webhook_event(&envelope, event_id, &event_type, event_created);
        match res {
            Ok((org_id_opt, outcome, detail)) => {
                let _ = self
                    .ledger()
                    .update_webhook_event_outcome(event_id, org_id_opt, outcome, detail);
                Ok((false, event_type))
            }
            Err(err) => {
                let _ = self.ledger().release_webhook_event_claim(event_id);
                Err(err)
            }
        }
    }

    fn apply_stripe_webhook_event(
        &self,
        envelope: &Value,
        event_id: &str,
        event_type: &str,
        event_created: Option<i64>,
    ) -> Result<(Option<String>, String, Option<String>), StudioError> {
        let obj = envelope
            .get("data")
            .and_then(|d| d.get("object"))
            .unwrap_or(&Value::Null);
        let meta = obj.get("metadata");
        let meta_org = meta
            .and_then(|m| m.get("org_id"))
            .and_then(Value::as_str)
            .or_else(|| obj.get("client_reference_id").and_then(Value::as_str))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let customer_id = obj
            .get("customer")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let sub_id = if event_type.starts_with("customer.subscription.") {
            obj.get("id").and_then(Value::as_str)
        } else if event_type.starts_with("invoice.") {
            extract_invoice_subscription_id(obj)
        } else {
            obj.get("subscription").and_then(Value::as_str)
        }
        .map(str::trim)
        .filter(|s| !s.is_empty());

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
            return Ok((
                None,
                "ignored".to_string(),
                Some("could not resolve org_id from metadata, subscription, or customer".into()),
            ));
        };
        let Ok(org) = self.ledger().get_org(&org_id) else {
            return Ok((
                Some(org_id),
                "ignored".to_string(),
                Some("organization not found in ledger".to_string()),
            ));
        };

        let mut billing = self.resolve_org_billing(&org_id, org.tier);

        let price_id = obj
            .get("items")
            .and_then(|i| i.get("data"))
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(|item| item.get("price"))
            .and_then(|p| p.get("id"))
            .and_then(Value::as_str);

        let meta_tier = meta
            .and_then(|m| m.get("plan_tier").or_else(|| m.get("tier")))
            .and_then(Value::as_str)
            .and_then(parse_plan_code_or_tier)
            .or_else(|| {
                price_id
                    .and_then(resolve_tier_from_price_id_env)
                    .map(|(t, _)| t)
            });
        let meta_interval = meta
            .and_then(|m| m.get("billing_interval").or_else(|| m.get("interval")))
            .and_then(Value::as_str)
            .and_then(BillingInterval::parse)
            .or_else(|| {
                price_id
                    .and_then(resolve_tier_from_price_id_env)
                    .map(|(_, i)| i)
            });

        match event_type {
            "checkout.session.completed" | "checkout.session.async_payment_succeeded" => {
                if let Some(mode) = obj.get("mode").and_then(Value::as_str) {
                    if mode != "subscription" {
                        return Ok((
                            Some(org_id),
                            "ignored".to_string(),
                            Some(format!("non-subscription checkout mode '{mode}'")),
                        ));
                    }
                }
                if is_stale_subscription_event(billing.last_event_created, event_created) {
                    return Ok((
                        Some(org_id),
                        "ignored".to_string(),
                        Some("ignored stale checkout session event".to_string()),
                    ));
                }
                if billing.subscription_status == SubscriptionBillingStatus::Canceled
                    && sub_id.is_some()
                    && sub_id == billing.stripe_subscription_id.as_deref()
                {
                    return Ok((
                        Some(org_id),
                        "ignored".to_string(),
                        Some("ignored delayed checkout event for already-canceled sub".to_string()),
                    ));
                }
                let target_tier = meta_tier.unwrap_or(AccountTier::Studio);
                let interval = meta_interval.unwrap_or(billing.billing_interval);
                let payment_status = obj.get("payment_status").and_then(Value::as_str);

                if let Some(cid) = customer_id {
                    billing.stripe_customer_id = Some(cid.to_string());
                }
                if let Some(sid) = sub_id {
                    billing.stripe_subscription_id = Some(sid.to_string());
                }
                billing.billing_interval = interval;
                billing.cancel_at_period_end = false;

                let detail = if event_type == "checkout.session.completed"
                    && payment_status == Some("unpaid")
                {
                    billing.subscription_status = SubscriptionBillingStatus::Incomplete;
                    record_event_timestamp(&mut billing, event_created);
                    billing.updated_at = Utc::now();
                    self.ledger().save_org_billing(billing)?;
                    "checkout session completed awaiting async payment settlement".to_string()
                } else {
                    billing.plan_tier = target_tier;
                    billing.subscription_status = SubscriptionBillingStatus::Active;
                    record_event_timestamp(&mut billing, event_created);
                    billing.updated_at = Utc::now();
                    self.ledger().save_org_billing(billing)?;
                    let _ = self.apply_org_tier_transition(
                        &org_id,
                        target_tier,
                        "stripe-webhook",
                        "billing.webhook.entitled",
                        format!(
                            "Stripe webhook {event_type} ({event_id}) activated {} ({})",
                            target_tier.label(),
                            interval.as_str()
                        ),
                    );
                    format!("activated {} ({})", target_tier.label(), interval.as_str())
                };
                Ok((Some(org_id), "applied".to_string(), Some(detail)))
            }
            "checkout.session.async_payment_failed" => {
                if obj.get("mode").and_then(Value::as_str) != Some("subscription") {
                    return Ok((
                        Some(org_id),
                        "ignored".to_string(),
                        Some("non-subscription async payment failure".to_string()),
                    ));
                }
                if is_stale_subscription_event(billing.last_event_created, event_created) {
                    return Ok((
                        Some(org_id),
                        "ignored".to_string(),
                        Some("ignored stale async payment failure".to_string()),
                    ));
                }
                if let Some(ref active_id) = billing.stripe_subscription_id {
                    if sub_id != Some(active_id.as_str()) {
                        return Ok((
                            Some(org_id),
                            "ignored".to_string(),
                            Some("ignored async payment failure for non-active sub".to_string()),
                        ));
                    }
                }
                if let Some(cid) = customer_id {
                    billing.stripe_customer_id = Some(cid.to_string());
                }
                billing.subscription_status = SubscriptionBillingStatus::Unpaid;
                billing.plan_tier = AccountTier::Solo;
                record_event_timestamp(&mut billing, event_created);
                billing.updated_at = Utc::now();
                self.ledger().save_org_billing(billing)?;
                let _ = self.apply_org_tier_transition(
                    &org_id,
                    AccountTier::Solo,
                    "stripe-webhook",
                    "billing.webhook.async_payment_failed",
                    format!("Async payment failed ({event_id}); reverted to Solo Maker"),
                );
                Ok((
                    Some(org_id),
                    "applied".to_string(),
                    Some("async checkout payment failed; downgraded to unpaid/solo".to_string()),
                ))
            }
            "customer.subscription.created"
            | "customer.subscription.updated"
            | "customer.subscription.paused"
            | "customer.subscription.resumed" => {
                if is_stale_subscription_event(billing.last_event_created, event_created) {
                    return Ok((
                        Some(org_id),
                        "ignored".to_string(),
                        Some("ignored out-of-order subscription event".to_string()),
                    ));
                }
                let mut status = obj
                    .get("status")
                    .and_then(Value::as_str)
                    .map(SubscriptionBillingStatus::parse)
                    .unwrap_or(SubscriptionBillingStatus::Active);
                if event_type == "customer.subscription.paused" {
                    status = SubscriptionBillingStatus::Paused;
                }
                if billing
                    .last_event_created
                    .is_some_and(|prev| event_created.is_some_and(|curr| curr == prev))
                    && event_type == "customer.subscription.created"
                    && billing.subscription_status.is_paid_entitled()
                    && !status.is_paid_entitled()
                    && sub_id == billing.stripe_subscription_id.as_deref()
                {
                    return Ok((
                        Some(org_id),
                        "ignored".to_string(),
                        Some(
                            "ignored same-second non-entitled subscription.created over active sub"
                                .to_string(),
                        ),
                    ));
                }
                if billing.subscription_status == SubscriptionBillingStatus::Canceled
                    && event_type != "customer.subscription.created"
                    && billing.stripe_subscription_id.is_some()
                    && sub_id == billing.stripe_subscription_id.as_deref()
                {
                    return Ok((
                        Some(org_id),
                        "ignored".to_string(),
                        Some("ignored delayed update for already-canceled subscription".into()),
                    ));
                }
                if let (Some(active_id), Some(inc_id)) =
                    (billing.stripe_subscription_id.as_deref(), sub_id)
                {
                    if active_id != inc_id
                        && billing.subscription_status.is_paid_entitled()
                        && !status.is_paid_entitled()
                    {
                        return Ok((
                            Some(org_id),
                            "ignored".to_string(),
                            Some(format!(
                                "ignored non-entitled update for secondary subscription '{inc_id}'"
                            )),
                        ));
                    }
                }
                let target_tier = meta_tier.unwrap_or(billing.plan_tier);
                let interval = meta_interval.unwrap_or(billing.billing_interval);
                let effective_tier = if status.is_paid_entitled() {
                    target_tier
                } else {
                    AccountTier::Solo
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
                billing.plan_tier = effective_tier;
                billing.billing_interval = interval;
                billing.subscription_status = status;
                billing.cancel_at_period_end = obj
                    .get("cancel_at_period_end")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if let Some(end) = extract_subscription_period_end(obj) {
                    billing.current_period_end = Some(end);
                }
                record_event_timestamp(&mut billing, event_created);
                billing.updated_at = Utc::now();
                self.ledger().save_org_billing(billing)?;
                let _ = self.apply_org_tier_transition(
                    &org_id,
                    effective_tier,
                    "stripe-webhook",
                    "billing.webhook.subscription",
                    format!(
                        "Stripe webhook {event_type} ({event_id}) status={} tier={}",
                        status.as_str(),
                        effective_tier.label()
                    ),
                );
                Ok((
                    Some(org_id),
                    "applied".to_string(),
                    Some(format!(
                        "subscription status={} tier={}",
                        status.as_str(),
                        effective_tier.label()
                    )),
                ))
            }
            "customer.subscription.deleted" => {
                if is_stale_subscription_event(billing.last_event_created, event_created) {
                    return Ok((
                        Some(org_id),
                        "ignored".to_string(),
                        Some("ignored out-of-order subscription.deleted".to_string()),
                    ));
                }
                if let (Some(active_id), Some(inc_del_id)) =
                    (billing.stripe_subscription_id.as_deref(), sub_id)
                {
                    if active_id != inc_del_id && billing.subscription_status.is_paid_entitled() {
                        return Ok((
                            Some(org_id),
                            "ignored".to_string(),
                            Some(format!(
                                "ignored stale subscription.deleted for '{inc_del_id}' (active: '{active_id}')"
                            )),
                        ));
                    }
                }
                billing.plan_tier = AccountTier::Solo;
                billing.subscription_status = SubscriptionBillingStatus::Canceled;
                billing.cancel_at_period_end = false;
                record_event_timestamp(&mut billing, event_created);
                billing.updated_at = Utc::now();
                self.ledger().save_org_billing(billing)?;
                let _ = self.apply_org_tier_transition(
                    &org_id,
                    AccountTier::Solo,
                    "stripe-webhook",
                    "billing.webhook.canceled",
                    format!("Stripe subscription canceled ({event_id}); reverted to Solo Maker"),
                );
                Ok((
                    Some(org_id),
                    "applied".to_string(),
                    Some("subscription canceled; downgraded to Solo Maker".to_string()),
                ))
            }
            "invoice.paid" | "invoice.payment_succeeded" => {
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
                    period_start: unix_to_utc(obj.get("period_start").and_then(Value::as_i64)),
                    period_end: unix_to_utc(obj.get("period_end").and_then(Value::as_i64)),
                    created_at: Utc::now(),
                });
                let matches_active =
                    sub_id.is_some() && sub_id == billing.stripe_subscription_id.as_deref();
                if matches_active
                    && matches!(
                        billing.subscription_status,
                        SubscriptionBillingStatus::PastDue | SubscriptionBillingStatus::Incomplete
                    )
                {
                    billing.subscription_status = SubscriptionBillingStatus::Active;
                    billing.updated_at = Utc::now();
                    self.ledger().save_org_billing(billing)?;
                }
                Ok((
                    Some(org_id),
                    "applied".to_string(),
                    Some("recorded paid Stripe invoice".to_string()),
                ))
            }
            "invoice.payment_failed" => {
                let matches_active = billing.stripe_subscription_id.is_none()
                    || sub_id.is_none()
                    || sub_id == billing.stripe_subscription_id.as_deref();
                if !matches_active {
                    return Ok((
                        Some(org_id),
                        "ignored".to_string(),
                        Some("ignored invoice.payment_failed for non-active subscription".into()),
                    ));
                }
                billing.subscription_status = SubscriptionBillingStatus::PastDue;
                billing.updated_at = Utc::now();
                self.ledger().save_org_billing(billing)?;
                let _ = self.ledger().record_org_audit(OrgAuditEntry {
                    id: format!("aud_{}", Uuid::new_v4().simple()),
                    org_id: org_id.clone(),
                    action: "billing.invoice.payment_failed".to_string(),
                    actor: "stripe-webhook".to_string(),
                    detail: format!(
                        "Stripe invoice payment failed ({event_id}); workspace marked past_due"
                    ),
                    created_at: Utc::now(),
                });
                Ok((
                    Some(org_id),
                    "applied".to_string(),
                    Some("marked subscription past_due after invoice failure".to_string()),
                ))
            }
            _ => Ok((
                Some(org_id),
                "ignored".to_string(),
                Some(format!("unhandled Stripe event type '{event_type}'")),
            )),
        }
    }
}
