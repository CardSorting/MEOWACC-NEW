// [LAYER: INFRASTRUCTURE]
//! Parameterized D1 SQL mirror statements & row decoders for MEOW/ACC organizations,
//! team seats, governance audit entries, user accounts, sessions, scoped API tokens,
//! and Stripe billing records (matching `0003`, `0004`, `0005`, and `0013` D1 migrations).

use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

use crate::domain::{
    AccountSettings, AccountTier, BillingCheckoutSession, BillingInterval, BillingInvoiceRecord,
    BillingWebhookEventRecord, CatalogEntry, LegalConsentRecord, OrgAuditEntry, OrgBillingRecord,
    ReleaseAuditEvent, ReleaseManifestRecord, ReleaseStatus, ScopedApiToken, SeatRole, SeatStatus,
    StoredOrgAccount, StoredUserAccount, SubscriptionBillingStatus, TeamSeat, UserSession,
};

fn enum_str<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(ToString::to_string))
        .unwrap_or_default()
}

fn parse_enum<T: DeserializeOwned>(row: &Value, key: &str) -> Option<T> {
    let raw = row.get(key)?.as_str()?;
    serde_json::from_value(Value::String(raw.to_string())).ok()
}

fn parse_json_col<T: DeserializeOwned>(row: &Value, key: &str) -> Option<T> {
    let raw = row.get(key)?.as_str()?;
    serde_json::from_str::<T>(raw).ok()
}

fn parse_rfc3339(row: &Value, key: &str) -> Option<DateTime<Utc>> {
    let raw = row.get(key)?.as_str()?;
    DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

fn parse_opt_bool(row: &Value, key: &str) -> Option<bool> {
    let val = row.get(key)?;
    if val.is_null() {
        return None;
    }
    if let Some(b) = val.as_bool() {
        return Some(b);
    }
    val.as_i64().map(|n| n != 0)
}

pub(crate) fn sql_save_org(org: &StoredOrgAccount) -> (String, Vec<Value>) {
    (
        "INSERT INTO org_accounts (
            org_id, name, tier, cost_center_code, accounting_category,
            monthly_budget_usd, seat_limit, finops_enabled, desk_key_sha256, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(org_id) DO UPDATE SET
            name = excluded.name,
            tier = excluded.tier,
            cost_center_code = excluded.cost_center_code,
            accounting_category = excluded.accounting_category,
            monthly_budget_usd = excluded.monthly_budget_usd,
            seat_limit = excluded.seat_limit,
            finops_enabled = excluded.finops_enabled,
            desk_key_sha256 = excluded.desk_key_sha256,
            created_at = excluded.created_at"
            .to_string(),
        vec![
            json!(org.org_id),
            json!(org.name),
            json!(enum_str(&org.tier)),
            json!(org.cost_center_code),
            json!(org.accounting_category),
            json!(org.monthly_budget_usd),
            json!(org.seat_limit),
            match org.finops_enabled {
                Some(true) => json!(1),
                Some(false) => json!(0),
                None => Value::Null,
            },
            json!(org.desk_key_sha256),
            json!(org.created_at.to_rfc3339()),
        ],
    )
}

pub(crate) fn parse_org_row(row: &Value) -> Option<StoredOrgAccount> {
    let org_id = row.get("org_id")?.as_str()?.to_string();
    let name = row.get("name")?.as_str()?.to_string();
    let tier = parse_enum::<AccountTier>(row, "tier").unwrap_or(AccountTier::Solo);
    let desk_key_sha256 = row.get("desk_key_sha256")?.as_str()?.to_string();
    Some(StoredOrgAccount {
        org_id,
        name,
        tier,
        cost_center_code: row
            .get("cost_center_code")
            .and_then(|v| v.as_str())
            .unwrap_or("R&D-6240")
            .to_string(),
        accounting_category: row
            .get("accounting_category")
            .and_then(|v| v.as_str())
            .unwrap_or("R&D Software Compute — OPEX")
            .to_string(),
        monthly_budget_usd: row
            .get("monthly_budget_usd")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        seat_limit: row
            .get("seat_limit")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize)
            .unwrap_or_else(|| tier.default_seat_limit()),
        finops_enabled: parse_opt_bool(row, "finops_enabled"),
        desk_key_sha256,
        created_at: parse_rfc3339(row, "created_at").unwrap_or_else(Utc::now),
    })
}

pub(crate) fn sql_save_seat(seat: &TeamSeat) -> (String, Vec<Value>) {
    (
        "INSERT INTO org_team_seats (
            seat_id, org_id, display_handle, role, department, status,
            monthly_budget_cap_usd, install_hash, created_at, last_active_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(seat_id) DO UPDATE SET
            org_id = excluded.org_id,
            display_handle = excluded.display_handle,
            role = excluded.role,
            department = excluded.department,
            status = excluded.status,
            monthly_budget_cap_usd = excluded.monthly_budget_cap_usd,
            install_hash = excluded.install_hash,
            created_at = excluded.created_at,
            last_active_ms = excluded.last_active_ms"
            .to_string(),
        vec![
            json!(seat.seat_id),
            json!(seat.org_id),
            json!(seat.display_handle),
            json!(enum_str(&seat.role)),
            json!(seat.department),
            json!(enum_str(&seat.status)),
            json!(seat.monthly_budget_cap_usd),
            json!(seat.install_hash),
            json!(seat.created_at.to_rfc3339()),
            json!(seat.last_active_ms),
        ],
    )
}

pub(crate) fn parse_seat_row(row: &Value) -> Option<TeamSeat> {
    let seat_id = row.get("seat_id")?.as_str()?.to_string();
    let org_id = row.get("org_id")?.as_str()?.to_string();
    let display_handle = row.get("display_handle")?.as_str()?.to_string();
    let install_hash = row.get("install_hash")?.as_str()?.to_string();
    Some(TeamSeat {
        seat_id,
        org_id,
        display_handle,
        role: parse_enum::<SeatRole>(row, "role").unwrap_or(SeatRole::Engineer),
        department: row
            .get("department")
            .and_then(|v| v.as_str())
            .unwrap_or("Engineering")
            .to_string(),
        status: parse_enum::<SeatStatus>(row, "status").unwrap_or(SeatStatus::Active),
        monthly_budget_cap_usd: row.get("monthly_budget_cap_usd").and_then(|v| v.as_f64()),
        install_hash,
        created_at: parse_rfc3339(row, "created_at").unwrap_or_else(Utc::now),
        last_active_ms: row.get("last_active_ms").and_then(|v| v.as_u64()),
    })
}

pub(crate) fn sql_record_org_audit(entry: &OrgAuditEntry) -> (String, Vec<Value>) {
    (
        "INSERT INTO org_audit_log (
            id, org_id, action, actor, detail, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
        ON CONFLICT(id) DO UPDATE SET
            org_id = excluded.org_id,
            action = excluded.action,
            actor = excluded.actor,
            detail = excluded.detail,
            created_at = excluded.created_at"
            .to_string(),
        vec![
            json!(entry.id),
            json!(entry.org_id),
            json!(entry.action),
            json!(entry.actor),
            json!(entry.detail),
            json!(entry.created_at.to_rfc3339()),
        ],
    )
}

pub(crate) fn parse_org_audit_row(row: &Value) -> Option<OrgAuditEntry> {
    Some(OrgAuditEntry {
        id: row.get("id")?.as_str()?.to_string(),
        org_id: row.get("org_id")?.as_str()?.to_string(),
        action: row.get("action")?.as_str()?.to_string(),
        actor: row.get("actor")?.as_str()?.to_string(),
        detail: row
            .get("detail")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        created_at: parse_rfc3339(row, "created_at").unwrap_or_else(Utc::now),
    })
}

pub(crate) fn sql_save_user(user: &StoredUserAccount) -> (String, Vec<Value>) {
    let org_ids_json = serde_json::to_string(&user.org_ids).unwrap_or_else(|_| "[]".to_string());
    let settings_json = serde_json::to_string(&user.settings).unwrap_or_else(|_| "{}".to_string());
    let legal_consent_json = user
        .legal_consent
        .as_ref()
        .and_then(|lc| serde_json::to_string(lc).ok());
    (
        "INSERT INTO user_accounts (
            account_id, email, display_name, password_hash, role,
            active_org_id, org_ids_json, settings_json, legal_consent_json,
            created_at, last_login_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
        ON CONFLICT(account_id) DO UPDATE SET
            email = excluded.email,
            display_name = excluded.display_name,
            password_hash = excluded.password_hash,
            role = excluded.role,
            active_org_id = excluded.active_org_id,
            org_ids_json = excluded.org_ids_json,
            settings_json = excluded.settings_json,
            legal_consent_json = excluded.legal_consent_json,
            created_at = excluded.created_at,
            last_login_at = excluded.last_login_at"
            .to_string(),
        vec![
            json!(user.account_id),
            json!(user.email),
            json!(user.display_name),
            json!(user.password_hash),
            json!(enum_str(&user.role)),
            json!(user.active_org_id),
            json!(org_ids_json),
            json!(settings_json),
            json!(legal_consent_json),
            json!(user.created_at.to_rfc3339()),
            json!(user.last_login_at.to_rfc3339()),
        ],
    )
}

pub(crate) fn parse_user_row(row: &Value) -> Option<StoredUserAccount> {
    let account_id = row.get("account_id")?.as_str()?.to_string();
    let email = row.get("email")?.as_str()?.to_string();
    let display_name = row.get("display_name")?.as_str()?.to_string();
    let password_hash = row.get("password_hash")?.as_str()?.to_string();
    let active_org_id = row.get("active_org_id")?.as_str()?.to_string();
    let org_ids = parse_json_col::<Vec<String>>(row, "org_ids_json")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec![active_org_id.clone()]);
    Some(StoredUserAccount {
        account_id,
        email,
        display_name,
        password_hash,
        role: parse_enum::<SeatRole>(row, "role").unwrap_or(SeatRole::Owner),
        active_org_id,
        org_ids,
        settings: parse_json_col::<AccountSettings>(row, "settings_json").unwrap_or_default(),
        legal_consent: parse_json_col::<LegalConsentRecord>(row, "legal_consent_json"),
        created_at: parse_rfc3339(row, "created_at").unwrap_or_else(Utc::now),
        last_login_at: parse_rfc3339(row, "last_login_at").unwrap_or_else(Utc::now),
    })
}

pub(crate) fn sql_save_session(session: &UserSession) -> (String, Vec<Value>) {
    (
        "INSERT INTO user_sessions (
            session_id, token_hash, account_id, active_org_id, role,
            device_label, created_at, expires_at, revoked_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
        ON CONFLICT(session_id) DO UPDATE SET
            token_hash = excluded.token_hash,
            account_id = excluded.account_id,
            active_org_id = excluded.active_org_id,
            role = excluded.role,
            device_label = excluded.device_label,
            created_at = excluded.created_at,
            expires_at = excluded.expires_at,
            revoked_at = excluded.revoked_at"
            .to_string(),
        vec![
            json!(session.session_id),
            json!(session.token_hash),
            json!(session.account_id),
            json!(session.active_org_id),
            json!(enum_str(&session.role)),
            json!(session.device_label),
            json!(session.created_at.to_rfc3339()),
            json!(session.expires_at.to_rfc3339()),
            json!(session.revoked_at.map(|dt| dt.to_rfc3339())),
        ],
    )
}

pub(crate) fn sql_revoke_session(
    account_id: &str,
    session_id: &str,
    revoked_at: DateTime<Utc>,
) -> (String, Vec<Value>) {
    (
        "UPDATE user_sessions SET revoked_at = ?1 WHERE session_id = ?2 AND account_id = ?3"
            .to_string(),
        vec![
            json!(revoked_at.to_rfc3339()),
            json!(session_id),
            json!(account_id),
        ],
    )
}

pub(crate) fn parse_session_row(row: &Value) -> Option<UserSession> {
    Some(UserSession {
        session_id: row.get("session_id")?.as_str()?.to_string(),
        token_hash: row.get("token_hash")?.as_str()?.to_string(),
        account_id: row.get("account_id")?.as_str()?.to_string(),
        active_org_id: row.get("active_org_id")?.as_str()?.to_string(),
        role: parse_enum::<SeatRole>(row, "role").unwrap_or(SeatRole::Owner),
        device_label: row
            .get("device_label")
            .and_then(|v| v.as_str())
            .unwrap_or("Web Browser")
            .to_string(),
        created_at: parse_rfc3339(row, "created_at").unwrap_or_else(Utc::now),
        expires_at: parse_rfc3339(row, "expires_at").unwrap_or_else(Utc::now),
        revoked_at: parse_rfc3339(row, "revoked_at"),
    })
}

pub(crate) fn sql_save_scoped_token(token: &ScopedApiToken) -> (String, Vec<Value>) {
    let scopes_json = serde_json::to_string(&token.scopes).unwrap_or_else(|_| "[]".to_string());
    (
        "INSERT INTO scoped_api_tokens (
            token_id, token_hash, account_id, org_id, label, role, scopes_json,
            bound_seat_id, bound_install_hash, created_at, expires_at, revoked_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
        ON CONFLICT(token_id) DO UPDATE SET
            token_hash = excluded.token_hash,
            account_id = excluded.account_id,
            org_id = excluded.org_id,
            label = excluded.label,
            role = excluded.role,
            scopes_json = excluded.scopes_json,
            bound_seat_id = excluded.bound_seat_id,
            bound_install_hash = excluded.bound_install_hash,
            created_at = excluded.created_at,
            expires_at = excluded.expires_at,
            revoked_at = excluded.revoked_at"
            .to_string(),
        vec![
            json!(token.token_id),
            json!(token.token_hash),
            json!(token.account_id),
            json!(token.org_id),
            json!(token.label),
            json!(enum_str(&token.role)),
            json!(scopes_json),
            json!(token.bound_seat_id),
            json!(token.bound_install_hash),
            json!(token.created_at.to_rfc3339()),
            json!(token.expires_at.map(|dt| dt.to_rfc3339())),
            json!(token.revoked_at.map(|dt| dt.to_rfc3339())),
        ],
    )
}

pub(crate) fn sql_revoke_scoped_token(
    org_id: &str,
    token_id: &str,
    revoked_at: DateTime<Utc>,
) -> (String, Vec<Value>) {
    (
        "UPDATE scoped_api_tokens SET revoked_at = ?1 WHERE token_id = ?2 AND org_id = ?3"
            .to_string(),
        vec![
            json!(revoked_at.to_rfc3339()),
            json!(token_id),
            json!(org_id),
        ],
    )
}

pub(crate) fn parse_scoped_token_row(row: &Value) -> Option<ScopedApiToken> {
    Some(ScopedApiToken {
        token_id: row.get("token_id")?.as_str()?.to_string(),
        token_hash: row.get("token_hash")?.as_str()?.to_string(),
        account_id: row.get("account_id")?.as_str()?.to_string(),
        org_id: row.get("org_id")?.as_str()?.to_string(),
        label: row.get("label")?.as_str()?.to_string(),
        role: parse_enum::<SeatRole>(row, "role").unwrap_or(SeatRole::Owner),
        scopes: parse_json_col::<Vec<String>>(row, "scopes_json").unwrap_or_default(),
        bound_seat_id: row
            .get("bound_seat_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        bound_install_hash: row
            .get("bound_install_hash")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        created_at: parse_rfc3339(row, "created_at").unwrap_or_else(Utc::now),
        expires_at: parse_rfc3339(row, "expires_at"),
        revoked_at: parse_rfc3339(row, "revoked_at"),
    })
}

pub(crate) fn sql_save_org_billing(record: &OrgBillingRecord) -> (String, Vec<Value>) {
    (
        "INSERT INTO org_billing (
            org_id, stripe_customer_id, stripe_subscription_id, stripe_price_id,
            plan_tier, billing_interval, subscription_status, current_period_end,
            cancel_at_period_end, promo_code, onboarding_completed, archetype,
            last_event_created, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
        ON CONFLICT(org_id) DO UPDATE SET
            stripe_customer_id = excluded.stripe_customer_id,
            stripe_subscription_id = excluded.stripe_subscription_id,
            stripe_price_id = excluded.stripe_price_id,
            plan_tier = excluded.plan_tier,
            billing_interval = excluded.billing_interval,
            subscription_status = excluded.subscription_status,
            current_period_end = excluded.current_period_end,
            cancel_at_period_end = excluded.cancel_at_period_end,
            promo_code = excluded.promo_code,
            onboarding_completed = excluded.onboarding_completed,
            archetype = excluded.archetype,
            last_event_created = excluded.last_event_created,
            updated_at = excluded.updated_at"
            .to_string(),
        vec![
            json!(record.org_id),
            json!(record.stripe_customer_id),
            json!(record.stripe_subscription_id),
            json!(record.stripe_price_id),
            json!(enum_str(&record.plan_tier)),
            json!(record.billing_interval.as_str()),
            json!(record.subscription_status.as_str()),
            json!(record.current_period_end.map(|dt| dt.to_rfc3339())),
            json!(if record.cancel_at_period_end { 1 } else { 0 }),
            json!(record.promo_code),
            json!(if record.onboarding_completed { 1 } else { 0 }),
            json!(record.archetype),
            json!(record.last_event_created),
            json!(record.updated_at.to_rfc3339()),
        ],
    )
}

pub(crate) fn parse_org_billing_row(row: &Value) -> Option<OrgBillingRecord> {
    Some(OrgBillingRecord {
        org_id: row.get("org_id")?.as_str()?.to_string(),
        stripe_customer_id: row
            .get("stripe_customer_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        stripe_subscription_id: row
            .get("stripe_subscription_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        stripe_price_id: row
            .get("stripe_price_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        plan_tier: parse_enum::<AccountTier>(row, "plan_tier").unwrap_or(AccountTier::Solo),
        billing_interval: parse_enum::<BillingInterval>(row, "billing_interval")
            .unwrap_or(BillingInterval::Monthly),
        subscription_status: parse_enum::<SubscriptionBillingStatus>(row, "subscription_status")
            .unwrap_or(SubscriptionBillingStatus::Free),
        current_period_end: parse_rfc3339(row, "current_period_end"),
        cancel_at_period_end: parse_opt_bool(row, "cancel_at_period_end").unwrap_or(false),
        promo_code: row
            .get("promo_code")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        onboarding_completed: parse_opt_bool(row, "onboarding_completed").unwrap_or(false),
        archetype: row
            .get("archetype")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        last_event_created: row.get("last_event_created").and_then(|v| v.as_i64()),
        updated_at: parse_rfc3339(row, "updated_at").unwrap_or_else(Utc::now),
    })
}

pub(crate) fn sql_save_checkout_session(session: &BillingCheckoutSession) -> (String, Vec<Value>) {
    (
        "INSERT INTO billing_checkout_sessions (
            session_id, org_id, target_tier, billing_interval, promo_code,
            base_amount_cents, discount_cents, final_amount_cents, currency,
            mode, status, checkout_url, success_url, cancel_url,
            created_at, completed_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
        ON CONFLICT(session_id) DO UPDATE SET
            org_id = excluded.org_id,
            target_tier = excluded.target_tier,
            billing_interval = excluded.billing_interval,
            promo_code = excluded.promo_code,
            base_amount_cents = excluded.base_amount_cents,
            discount_cents = excluded.discount_cents,
            final_amount_cents = excluded.final_amount_cents,
            currency = excluded.currency,
            mode = excluded.mode,
            status = excluded.status,
            checkout_url = excluded.checkout_url,
            success_url = excluded.success_url,
            cancel_url = excluded.cancel_url,
            created_at = excluded.created_at,
            completed_at = excluded.completed_at"
            .to_string(),
        vec![
            json!(session.session_id),
            json!(session.org_id),
            json!(enum_str(&session.target_tier)),
            json!(session.billing_interval.as_str()),
            json!(session.promo_code),
            json!(session.base_amount_cents),
            json!(session.discount_cents),
            json!(session.final_amount_cents),
            json!(session.currency),
            json!(session.mode),
            json!(session.status),
            json!(session.checkout_url),
            json!(session.success_url),
            json!(session.cancel_url),
            json!(session.created_at.to_rfc3339()),
            json!(session.completed_at.map(|dt| dt.to_rfc3339())),
        ],
    )
}

pub(crate) fn parse_checkout_session_row(row: &Value) -> Option<BillingCheckoutSession> {
    Some(BillingCheckoutSession {
        session_id: row.get("session_id")?.as_str()?.to_string(),
        org_id: row.get("org_id")?.as_str()?.to_string(),
        target_tier: parse_enum::<AccountTier>(row, "target_tier").unwrap_or(AccountTier::Solo),
        billing_interval: parse_enum::<BillingInterval>(row, "billing_interval")
            .unwrap_or(BillingInterval::Monthly),
        promo_code: row
            .get("promo_code")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        base_amount_cents: row
            .get("base_amount_cents")
            .and_then(|v| v.as_i64())
            .unwrap_or(0),
        discount_cents: row
            .get("discount_cents")
            .and_then(|v| v.as_i64())
            .unwrap_or(0),
        final_amount_cents: row
            .get("final_amount_cents")
            .and_then(|v| v.as_i64())
            .unwrap_or(0),
        currency: row
            .get("currency")
            .and_then(|v| v.as_str())
            .unwrap_or("usd")
            .to_string(),
        mode: row
            .get("mode")
            .and_then(|v| v.as_str())
            .unwrap_or("simulated")
            .to_string(),
        status: row
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("open")
            .to_string(),
        checkout_url: row
            .get("checkout_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        success_url: row
            .get("success_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        cancel_url: row
            .get("cancel_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        created_at: parse_rfc3339(row, "created_at").unwrap_or_else(Utc::now),
        completed_at: parse_rfc3339(row, "completed_at"),
    })
}

pub(crate) fn sql_save_billing_invoice(invoice: &BillingInvoiceRecord) -> (String, Vec<Value>) {
    (
        "INSERT INTO billing_invoices (
            invoice_id, org_id, stripe_subscription_id, plan_tier, billing_interval,
            status, amount_due_cents, amount_paid_cents, currency, description,
            hosted_invoice_url, period_start, period_end, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
        ON CONFLICT(invoice_id) DO UPDATE SET
            org_id = excluded.org_id,
            stripe_subscription_id = excluded.stripe_subscription_id,
            plan_tier = excluded.plan_tier,
            billing_interval = excluded.billing_interval,
            status = excluded.status,
            amount_due_cents = excluded.amount_due_cents,
            amount_paid_cents = excluded.amount_paid_cents,
            currency = excluded.currency,
            description = excluded.description,
            hosted_invoice_url = excluded.hosted_invoice_url,
            period_start = excluded.period_start,
            period_end = excluded.period_end,
            created_at = excluded.created_at"
            .to_string(),
        vec![
            json!(invoice.invoice_id),
            json!(invoice.org_id),
            json!(invoice.stripe_subscription_id),
            json!(enum_str(&invoice.plan_tier)),
            json!(invoice.billing_interval.as_str()),
            json!(invoice.status),
            json!(invoice.amount_due_cents),
            json!(invoice.amount_paid_cents),
            json!(invoice.currency),
            json!(invoice.description),
            json!(invoice.hosted_invoice_url),
            json!(invoice.period_start.map(|dt| dt.to_rfc3339())),
            json!(invoice.period_end.map(|dt| dt.to_rfc3339())),
            json!(invoice.created_at.to_rfc3339()),
        ],
    )
}

pub(crate) fn parse_billing_invoice_row(row: &Value) -> Option<BillingInvoiceRecord> {
    Some(BillingInvoiceRecord {
        invoice_id: row.get("invoice_id")?.as_str()?.to_string(),
        org_id: row.get("org_id")?.as_str()?.to_string(),
        stripe_subscription_id: row
            .get("stripe_subscription_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        plan_tier: parse_enum::<AccountTier>(row, "plan_tier").unwrap_or(AccountTier::Solo),
        billing_interval: parse_enum::<BillingInterval>(row, "billing_interval")
            .unwrap_or(BillingInterval::Monthly),
        status: row
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("open")
            .to_string(),
        amount_due_cents: row
            .get("amount_due_cents")
            .and_then(|v| v.as_i64())
            .unwrap_or(0),
        amount_paid_cents: row
            .get("amount_paid_cents")
            .and_then(|v| v.as_i64())
            .unwrap_or(0),
        currency: row
            .get("currency")
            .and_then(|v| v.as_str())
            .unwrap_or("usd")
            .to_string(),
        description: row
            .get("description")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        hosted_invoice_url: row
            .get("hosted_invoice_url")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        period_start: parse_rfc3339(row, "period_start"),
        period_end: parse_rfc3339(row, "period_end"),
        created_at: parse_rfc3339(row, "created_at").unwrap_or_else(Utc::now),
    })
}

pub(crate) fn sql_claim_webhook_event(event: &BillingWebhookEventRecord) -> (String, Vec<Value>) {
    (
        "INSERT INTO billing_webhook_events (
            event_id, event_type, livemode, org_id, outcome, detail, processed_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        ON CONFLICT(event_id) DO UPDATE SET
            event_type = excluded.event_type,
            livemode = excluded.livemode,
            org_id = COALESCE(excluded.org_id, billing_webhook_events.org_id),
            outcome = COALESCE(excluded.outcome, billing_webhook_events.outcome),
            detail = COALESCE(excluded.detail, billing_webhook_events.detail),
            processed_at = excluded.processed_at"
            .to_string(),
        vec![
            json!(event.event_id),
            json!(event.event_type),
            json!(if event.livemode { 1 } else { 0 }),
            json!(event.org_id),
            json!(event.outcome),
            json!(event.detail),
            json!(event.processed_at.to_rfc3339()),
        ],
    )
}

pub(crate) fn sql_release_webhook_claim(event_id: &str) -> (String, Vec<Value>) {
    (
        "DELETE FROM billing_webhook_events WHERE event_id = ?1".to_string(),
        vec![json!(event_id)],
    )
}

pub(crate) fn sql_update_webhook_outcome(
    event_id: &str,
    org_id: Option<&str>,
    outcome: &str,
    detail: Option<&str>,
) -> (String, Vec<Value>) {
    (
        "UPDATE billing_webhook_events
         SET org_id = ?1, outcome = ?2, detail = ?3
         WHERE event_id = ?4"
            .to_string(),
        vec![
            json!(org_id),
            json!(outcome),
            json!(detail),
            json!(event_id),
        ],
    )
}

pub(crate) fn parse_webhook_event_row(row: &Value) -> Option<BillingWebhookEventRecord> {
    Some(BillingWebhookEventRecord {
        event_id: row.get("event_id")?.as_str()?.to_string(),
        event_type: row.get("event_type")?.as_str()?.to_string(),
        livemode: parse_opt_bool(row, "livemode").unwrap_or(false),
        org_id: row
            .get("org_id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        outcome: row
            .get("outcome")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        detail: row
            .get("detail")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        processed_at: parse_rfc3339(row, "processed_at").unwrap_or_else(Utc::now),
    })
}

pub(crate) fn sql_upsert_catalog_entry(entry: &CatalogEntry) -> (String, Vec<Value>) {
    (
        "INSERT INTO catalog_releases (
            slug, catalog, name, line, status, platform, href, field, ink, icon, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, datetime('now'))
        ON CONFLICT(slug) DO UPDATE SET
            catalog = excluded.catalog,
            name = excluded.name,
            line = excluded.line,
            status = excluded.status,
            platform = excluded.platform,
            href = excluded.href,
            field = excluded.field,
            ink = excluded.ink,
            icon = excluded.icon,
            updated_at = datetime('now')"
            .to_string(),
        vec![
            json!(entry.slug),
            json!(entry.catalog),
            json!(entry.name),
            json!(entry.line),
            json!(enum_str(&entry.status)),
            json!(entry.platform),
            json!(entry.href),
            json!(entry.field),
            json!(entry.ink),
            json!(entry.icon),
        ],
    )
}

pub(crate) fn parse_catalog_row(row: &Value) -> Option<CatalogEntry> {
    let slug = row.get("slug")?.as_str()?.to_string();
    let status_raw = row
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("out-now");
    let status = match status_raw {
        "in-the-lab" | "InTheLab" | "in_the_lab" => ReleaseStatus::InTheLab,
        _ => ReleaseStatus::OutNow,
    };
    Some(CatalogEntry {
        catalog: row
            .get("catalog")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        slug,
        name: row
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        line: row
            .get("line")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        status,
        platform: row
            .get("platform")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        href: row
            .get("href")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        field: row
            .get("field")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        ink: row
            .get("ink")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        icon: row
            .get("icon")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

pub(crate) fn sql_save_manifest(record: &ReleaseManifestRecord) -> (String, Vec<Value>) {
    let payload_json = serde_json::to_string(&record.payload).unwrap_or_else(|_| "{}".to_string());
    (
        "INSERT INTO release_manifests (
            slug, tag, version, build, payload_json, source, fetched_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        ON CONFLICT(slug) DO UPDATE SET
            tag = excluded.tag,
            version = excluded.version,
            build = excluded.build,
            payload_json = excluded.payload_json,
            source = excluded.source,
            fetched_at = excluded.fetched_at"
            .to_string(),
        vec![
            json!(record.slug),
            json!(record.tag),
            json!(record.version),
            json!(record.build),
            json!(payload_json),
            json!(record.source),
            json!(record.fetched_at.to_rfc3339()),
        ],
    )
}

pub(crate) fn parse_manifest_row(row: &Value) -> Option<ReleaseManifestRecord> {
    let slug = row.get("slug")?.as_str()?.to_string();
    let payload = parse_json_col::<Value>(row, "payload_json").unwrap_or_else(|| json!({}));
    Some(ReleaseManifestRecord {
        slug,
        tag: row
            .get("tag")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        version: row
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        build: row.get("build").and_then(|v| v.as_u64()).unwrap_or(0),
        payload,
        source: row
            .get("source")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        fetched_at: parse_rfc3339(row, "fetched_at").unwrap_or_else(Utc::now),
    })
}

pub(crate) fn sql_record_audit_event(event: &ReleaseAuditEvent) -> (String, Vec<Value>) {
    (
        "INSERT INTO release_audit_log (
            id, slug, event_type, detail, request_id, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
        ON CONFLICT(id) DO UPDATE SET
            slug = excluded.slug,
            event_type = excluded.event_type,
            detail = excluded.detail,
            request_id = excluded.request_id,
            created_at = excluded.created_at"
            .to_string(),
        vec![
            json!(event.id),
            json!(event.slug),
            json!(event.event_type),
            json!(event.detail),
            json!(event.request_id),
            json!(event.created_at.to_rfc3339()),
        ],
    )
}

pub(crate) fn parse_audit_event_row(row: &Value) -> Option<ReleaseAuditEvent> {
    Some(ReleaseAuditEvent {
        id: row.get("id")?.as_str()?.to_string(),
        slug: row.get("slug")?.as_str()?.to_string(),
        event_type: row.get("event_type")?.as_str()?.to_string(),
        detail: row
            .get("detail")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        request_id: row
            .get("request_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        created_at: parse_rfc3339(row, "created_at").unwrap_or_else(Utc::now),
    })
}

pub(crate) fn sql_upsert_d1_mirror_checkpoint(
    node_id: &str,
    authoritative_seq: u64,
    mirrored_seq: u64,
    state_version: u64,
) -> (String, Vec<Value>) {
    (
        "INSERT INTO d1_mirror_checkpoints (
            node_id, authoritative_seq, mirrored_seq, state_version, updated_at
        ) VALUES (?1, ?2, ?3, ?4, datetime('now'))
        ON CONFLICT(node_id) DO UPDATE SET
            authoritative_seq = excluded.authoritative_seq,
            mirrored_seq = excluded.mirrored_seq,
            state_version = excluded.state_version,
            updated_at = datetime('now')"
            .to_string(),
        vec![
            json!(node_id),
            json!(authoritative_seq),
            json!(mirrored_seq),
            json!(state_version),
        ],
    )
}
