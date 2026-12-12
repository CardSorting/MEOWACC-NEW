// [LAYER: INFRASTRUCTURE]
//! Live Stripe Checkout / Subscription / Portal REST client and HMAC-SHA256 webhook signature
//! verifier ported from GALXAI's battle-tested billing architecture.

use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::Duration;

use chrono::Utc;
use serde::Deserialize;
use uuid::Uuid;

use crate::domain::{AccountTier, BillingInterval, StripeReadinessView, StudioError};
use crate::plumbing::{constant_time_eq, hmac_sha256};

const DEFAULT_STRIPE_API_BASE: &str = "https://api.stripe.com";
const WEBHOOK_TOLERANCE_SECS: i64 = 300;

fn shared_http() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

fn read_nonempty_env(keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Ok(val) = std::env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub fn is_strict_stripe_billing_active() -> bool {
    if let Some(raw) = read_nonempty_env(&[
        "MEOWACC_STRICT_STRIPE_BILLING",
        "MEOWACC_REQUIRE_STRIPE_BILLING",
    ]) {
        if matches!(raw.to_ascii_lowercase().as_str(), "1" | "true" | "yes") {
            return true;
        }
    }
    read_nonempty_env(&["STRIPE_SECRET_KEY", "MEOWACC_STRIPE_SECRET_KEY"])
        .as_deref()
        .is_some_and(|s| s.starts_with("sk_live_"))
}

pub fn stripe_readiness_view() -> StripeReadinessView {
    let secret = read_nonempty_env(&["STRIPE_SECRET_KEY", "MEOWACC_STRIPE_SECRET_KEY"]);
    let publishable =
        read_nonempty_env(&["STRIPE_PUBLISHABLE_KEY", "MEOWACC_STRIPE_PUBLISHABLE_KEY"]);
    let configured = secret.is_some();
    let mode = match secret.as_deref() {
        Some(k) if k.starts_with("sk_live_") => "live".to_string(),
        Some(_) => "test".to_string(),
        None => "simulated".to_string(),
    };
    StripeReadinessView {
        configured,
        mode,
        publishable_key_present: publishable.is_some(),
    }
}

pub fn read_stripe_webhook_secret() -> Option<String> {
    read_nonempty_env(&["STRIPE_WEBHOOK_SECRET", "MEOWACC_STRIPE_WEBHOOK_SECRET"])
}

pub fn resolve_price_id_from_env(tier: AccountTier, interval: BillingInterval) -> Option<String> {
    match (tier, interval) {
        (AccountTier::Solo, _) => None,
        (AccountTier::Studio, BillingInterval::Monthly) => read_nonempty_env(&[
            "MEOWACC_STRIPE_PRICE_STUDIO_MONTHLY",
            "STRIPE_PRICE_STUDIO_MONTHLY",
        ]),
        (AccountTier::Studio, BillingInterval::Annual) => read_nonempty_env(&[
            "MEOWACC_STRIPE_PRICE_STUDIO_ANNUAL",
            "STRIPE_PRICE_STUDIO_ANNUAL",
        ]),
        (AccountTier::Enterprise, BillingInterval::Monthly) => read_nonempty_env(&[
            "MEOWACC_STRIPE_PRICE_ENTERPRISE_MONTHLY",
            "STRIPE_PRICE_ENTERPRISE_MONTHLY",
        ]),
        (AccountTier::Enterprise, BillingInterval::Annual) => read_nonempty_env(&[
            "MEOWACC_STRIPE_PRICE_ENTERPRISE_ANNUAL",
            "STRIPE_PRICE_ENTERPRISE_ANNUAL",
        ]),
    }
}

pub fn resolve_tier_from_price_id_env(price_id: &str) -> Option<(AccountTier, BillingInterval)> {
    let clean = price_id.trim();
    if clean.is_empty() {
        return None;
    }
    for tier in [AccountTier::Studio, AccountTier::Enterprise] {
        for interval in [BillingInterval::Monthly, BillingInterval::Annual] {
            if resolve_price_id_from_env(tier, interval).as_deref() == Some(clean) {
                return Some((tier, interval));
            }
        }
    }
    None
}

/// Verifies a `Stripe-Signature` header (`t=<unix>,v1=<hex>`) with 5-minute replay tolerance
/// and constant-time HMAC-SHA256 verification.
pub fn verify_stripe_webhook_signature(
    header_value: &str,
    raw_body: &[u8],
    webhook_secret: &str,
) -> Result<i64, StudioError> {
    let mut timestamp: Option<i64> = None;
    let mut signatures: Vec<String> = Vec::new();

    for part in header_value.split(',') {
        let Some((k, v)) = part.trim().split_once('=') else {
            continue;
        };
        match k.trim() {
            "t" => {
                if let Ok(ts) = v.trim().parse::<i64>() {
                    timestamp = Some(ts);
                }
            }
            "v1" => {
                let sig = v.trim().to_ascii_lowercase();
                if sig.len() == 64 && sig.bytes().all(|b| b.is_ascii_hexdigit()) {
                    signatures.push(sig);
                }
            }
            _ => {}
        }
    }

    let ts = timestamp.ok_or(StudioError::Unauthorized)?;
    if signatures.is_empty() {
        return Err(StudioError::Unauthorized);
    }

    let now = Utc::now().timestamp();
    if (now - ts).abs() > WEBHOOK_TOLERANCE_SECS {
        return Err(StudioError::Unauthorized);
    }

    let mut signed_payload = Vec::with_capacity(32 + raw_body.len());
    signed_payload.extend_from_slice(ts.to_string().as_bytes());
    signed_payload.push(b'.');
    signed_payload.extend_from_slice(raw_body);

    let expected = hex::encode(hmac_sha256(webhook_secret.as_bytes(), &signed_payload));
    let matched = signatures
        .iter()
        .any(|candidate| constant_time_eq(candidate.as_bytes(), expected.as_bytes()));
    if !matched {
        return Err(StudioError::Unauthorized);
    }
    Ok(ts)
}

#[derive(Debug, Clone, Deserialize)]
pub struct StripeCheckoutSessionResp {
    pub id: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub payment_status: Option<String>,
    #[serde(default)]
    pub customer: Option<String>,
    #[serde(default)]
    pub subscription: Option<serde_json::Value>,
    #[serde(default)]
    pub metadata: BTreeMap<String, String>,
}

impl StripeCheckoutSessionResp {
    pub fn subscription_id(&self) -> Option<String> {
        match self.subscription.as_ref()? {
            serde_json::Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
            serde_json::Value::Object(map) => map
                .get("id")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct StripePortalSessionResp {
    pub id: String,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
struct StripeErrorEnvelope {
    error: Option<StripeErrorDetail>,
}

#[derive(Debug, Clone, Deserialize)]
struct StripeErrorDetail {
    message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct StripeBillingClient {
    http: reqwest::Client,
    api_base: String,
    secret_key: String,
    pub mode: String,
}

impl StripeBillingClient {
    pub fn from_env_opt() -> Option<Self> {
        let secret_key = read_nonempty_env(&["STRIPE_SECRET_KEY", "MEOWACC_STRIPE_SECRET_KEY"])?;
        let api_base = read_nonempty_env(&["STRIPE_API_BASE", "MEOWACC_STRIPE_API_BASE"])
            .unwrap_or_else(|| DEFAULT_STRIPE_API_BASE.to_string());
        let mode = if secret_key.starts_with("sk_live_") {
            "live".to_string()
        } else {
            "test".to_string()
        };
        Some(Self {
            http: shared_http().clone(),
            api_base: api_base.trim_end_matches('/').to_string(),
            secret_key,
            mode,
        })
    }

    async fn post_form<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        params: &[(String, String)],
        idempotency_key: Option<&str>,
    ) -> Result<T, StudioError> {
        let url = format!("{}{path}", self.api_base);
        let mut req = self
            .http
            .post(&url)
            .bearer_auth(&self.secret_key)
            .form(params);
        if let Some(key) = idempotency_key {
            req = req.header("Idempotency-Key", key);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| StudioError::UpstreamError(format!("stripe request failed: {e}")))?;
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            let msg = serde_json::from_str::<StripeErrorEnvelope>(&text)
                .ok()
                .and_then(|e| e.error.and_then(|d| d.message))
                .unwrap_or_else(|| format!("stripe HTTP {status}"));
            return Err(StudioError::UpstreamError(msg));
        }
        serde_json::from_str::<T>(&text)
            .map_err(|e| StudioError::Internal(format!("stripe decode failed: {e}")))
    }

    async fn get_json<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T, StudioError> {
        let url = format!("{}{path}", self.api_base);
        let resp = self
            .http
            .get(&url)
            .bearer_auth(&self.secret_key)
            .send()
            .await
            .map_err(|e| StudioError::UpstreamError(format!("stripe GET failed: {e}")))?;
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            let msg = serde_json::from_str::<StripeErrorEnvelope>(&text)
                .ok()
                .and_then(|e| e.error.and_then(|d| d.message))
                .unwrap_or_else(|| format!("stripe HTTP {status}"));
            return Err(StudioError::UpstreamError(msg));
        }
        serde_json::from_str::<T>(&text)
            .map_err(|e| StudioError::Internal(format!("stripe decode failed: {e}")))
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create_subscription_checkout(
        &self,
        org_id: &str,
        customer_id: Option<&str>,
        customer_email: Option<&str>,
        tier: AccountTier,
        interval: BillingInterval,
        price_id: &str,
        success_url: &str,
        cancel_url: &str,
    ) -> Result<StripeCheckoutSessionResp, StudioError> {
        let mut params = vec![
            ("mode".to_string(), "subscription".to_string()),
            ("success_url".to_string(), success_url.to_string()),
            ("cancel_url".to_string(), cancel_url.to_string()),
            ("client_reference_id".to_string(), org_id.to_string()),
            ("allow_promotion_codes".to_string(), "true".to_string()),
            ("line_items[0][price]".to_string(), price_id.to_string()),
            ("line_items[0][quantity]".to_string(), "1".to_string()),
            ("metadata[org_id]".to_string(), org_id.to_string()),
            (
                "metadata[tier]".to_string(),
                format!("{tier:?}").to_ascii_lowercase(),
            ),
            (
                "metadata[interval]".to_string(),
                interval.as_str().to_string(),
            ),
            (
                "subscription_data[metadata][org_id]".to_string(),
                org_id.to_string(),
            ),
            (
                "subscription_data[metadata][tier]".to_string(),
                format!("{tier:?}").to_ascii_lowercase(),
            ),
            (
                "subscription_data[metadata][interval]".to_string(),
                interval.as_str().to_string(),
            ),
        ];
        if let Some(cid) = customer_id {
            params.push(("customer".to_string(), cid.to_string()));
        } else if let Some(email) = customer_email {
            params.push(("customer_email".to_string(), email.to_string()));
        }
        let idem = format!("meow_chk_{org_id}_{}", Uuid::new_v4().simple());
        self.post_form("/v1/checkout/sessions", &params, Some(&idem))
            .await
    }

    pub async fn retrieve_checkout_session(
        &self,
        session_id: &str,
    ) -> Result<StripeCheckoutSessionResp, StudioError> {
        self.get_json(&format!(
            "/v1/checkout/sessions/{session_id}?expand[]=subscription"
        ))
        .await
    }

    pub async fn create_portal_session(
        &self,
        customer_id: &str,
        return_url: &str,
    ) -> Result<StripePortalSessionResp, StudioError> {
        let params = vec![
            ("customer".to_string(), customer_id.to_string()),
            ("return_url".to_string(), return_url.to_string()),
        ];
        self.post_form("/v1/billing_portal/sessions", &params, None)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stripe_signature_verification_validates_and_rejects_tampering() {
        let secret = "whsec_test_meowacc_secret";
        let payload = br#"{"id":"evt_123","type":"checkout.session.completed"}"#;
        let ts = Utc::now().timestamp();
        let mut signed = format!("{ts}.").into_bytes();
        signed.extend_from_slice(payload);
        let sig = hex::encode(hmac_sha256(secret.as_bytes(), &signed));
        let header = format!("t={ts},v1={sig}");

        assert_eq!(
            verify_stripe_webhook_signature(&header, payload, secret).unwrap(),
            ts
        );
        assert!(verify_stripe_webhook_signature(&header, b"tampered", secret).is_err());

        let stale_ts = ts - 600;
        let stale_header = format!("t={stale_ts},v1={sig}");
        assert!(verify_stripe_webhook_signature(&stale_header, payload, secret).is_err());
    }
}
