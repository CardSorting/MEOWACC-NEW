// [LAYER: UI]
//! Fail-closed production rollout environment validation for live Stripe & Cloudflare deployments,
//! ported from GALXAI's `main_rollout.rs`.

fn is_placeholder_secret(raw: &str) -> bool {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    trimmed.len() < 16
        || lower.starts_with("meowacc-local-dev-")
        || lower.starts_with("replace-with-")
        || matches!(
            lower.as_str(),
            "dev-master-secret" | "changeme" | "change-me" | "test-secret"
        )
}

fn env_nonempty(keys: &[&str]) -> Option<String> {
    keys.iter()
        .filter_map(|k| std::env::var(k).ok())
        .map(|v| v.trim().to_string())
        .find(|v| !v.is_empty())
}

pub fn validate_production_rollout_env(local: bool, use_mock: bool) -> Result<(), String> {
    if local || use_mock {
        return Ok(());
    }

    let stripe_secret = env_nonempty(&["STRIPE_SECRET_KEY", "MEOWACC_STRIPE_SECRET_KEY"]);
    let is_live_stripe = stripe_secret
        .as_deref()
        .is_some_and(|s| s.starts_with("sk_live_") || s.starts_with("rk_live_"));

    if is_live_stripe {
        let pk = env_nonempty(&["STRIPE_PUBLISHABLE_KEY", "MEOWACC_STRIPE_PUBLISHABLE_KEY"])
            .ok_or_else(|| {
                "STRIPE_PUBLISHABLE_KEY (pk_live_...) is required when sk_live_ is configured"
                    .to_string()
            })?;
        if !pk.starts_with("pk_live_") {
            return Err(
                "STRIPE_PUBLISHABLE_KEY must start with pk_live_ when sk_live_ is configured"
                    .to_string(),
            );
        }

        if env_nonempty(&["STRIPE_WEBHOOK_SECRET", "MEOWACC_STRIPE_WEBHOOK_SECRET"]).is_none() {
            return Err(
                "STRIPE_WEBHOOK_SECRET (or MEOWACC_STRIPE_WEBHOOK_SECRET) is required when sk_live_ is configured"
                    .to_string(),
            );
        }

        let internal = env_nonempty(&["MEOWACC_INTERNAL_SECRET"]).ok_or_else(|| {
            "MEOWACC_INTERNAL_SECRET (>= 16 chars) is required when sk_live_ is configured"
                .to_string()
        })?;
        if is_placeholder_secret(&internal) {
            return Err(
                "MEOWACC_INTERNAL_SECRET must not be a sample/placeholder secret (>= 16 chars) in live Stripe mode"
                    .to_string(),
            );
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_production_rollout_env;

    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn live_stripe_requires_pk_live_webhook_and_strong_internal_secret() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev_sk = std::env::var("STRIPE_SECRET_KEY").ok();
        let prev_pk = std::env::var("STRIPE_PUBLISHABLE_KEY").ok();
        let prev_wh = std::env::var("STRIPE_WEBHOOK_SECRET").ok();
        let prev_int = std::env::var("MEOWACC_INTERNAL_SECRET").ok();

        std::env::set_var("STRIPE_SECRET_KEY", "sk_live_dummy_rollout_check");
        std::env::set_var("STRIPE_PUBLISHABLE_KEY", "pk_test_mismatched");
        std::env::set_var("STRIPE_WEBHOOK_SECRET", "whsec_dummy_live_secret");
        std::env::set_var(
            "MEOWACC_INTERNAL_SECRET",
            "prod-meowacc-internal-secret-999",
        );

        let pk_err = validate_production_rollout_env(false, false)
            .expect_err("sk_live_ + pk_test_ must fail closed");
        assert!(pk_err.contains("pk_live_"));

        std::env::set_var("STRIPE_PUBLISHABLE_KEY", "pk_live_dummy_rollout_check");
        std::env::remove_var("STRIPE_WEBHOOK_SECRET");
        let wh_err = validate_production_rollout_env(false, false)
            .expect_err("sk_live_ without STRIPE_WEBHOOK_SECRET must fail closed");
        assert!(wh_err.contains("STRIPE_WEBHOOK_SECRET"));

        std::env::set_var("STRIPE_WEBHOOK_SECRET", "whsec_dummy_live_secret");
        std::env::set_var("MEOWACC_INTERNAL_SECRET", "short");
        let int_err = validate_production_rollout_env(false, false)
            .expect_err("short MEOWACC_INTERNAL_SECRET must fail closed");
        assert!(int_err.contains("MEOWACC_INTERNAL_SECRET"));

        std::env::set_var(
            "MEOWACC_INTERNAL_SECRET",
            "prod-meowacc-internal-secret-999",
        );
        validate_production_rollout_env(false, false).expect("valid live Stripe config must pass");

        // Local mode always passes
        std::env::remove_var("STRIPE_WEBHOOK_SECRET");
        validate_production_rollout_env(true, false).expect("local mode allows dev defaults");

        match prev_sk {
            Some(v) => std::env::set_var("STRIPE_SECRET_KEY", v),
            None => std::env::remove_var("STRIPE_SECRET_KEY"),
        }
        match prev_pk {
            Some(v) => std::env::set_var("STRIPE_PUBLISHABLE_KEY", v),
            None => std::env::remove_var("STRIPE_PUBLISHABLE_KEY"),
        }
        match prev_wh {
            Some(v) => std::env::set_var("STRIPE_WEBHOOK_SECRET", v),
            None => std::env::remove_var("STRIPE_WEBHOOK_SECRET"),
        }
        match prev_int {
            Some(v) => std::env::set_var("MEOWACC_INTERNAL_SECRET", v),
            None => std::env::remove_var("MEOWACC_INTERNAL_SECRET"),
        }
    }
}
