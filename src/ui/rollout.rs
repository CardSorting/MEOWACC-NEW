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

fn env_nonempty_with(keys: &[&str], lookup: &impl Fn(&str) -> Option<String>) -> Option<String> {
    keys.iter()
        .filter_map(|k| lookup(k))
        .map(|v| v.trim().to_string())
        .find(|v| !v.is_empty())
}

pub fn validate_production_rollout_env(local: bool, use_mock: bool) -> Result<(), String> {
    validate_production_rollout_with(local, use_mock, |k| std::env::var(k).ok())
}

fn validate_production_rollout_with(
    local: bool,
    use_mock: bool,
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<(), String> {
    if local || use_mock {
        return Ok(());
    }

    let stripe_secret =
        env_nonempty_with(&["STRIPE_SECRET_KEY", "MEOWACC_STRIPE_SECRET_KEY"], &lookup);
    let is_live_stripe = stripe_secret
        .as_deref()
        .is_some_and(|s| s.starts_with("sk_live_") || s.starts_with("rk_live_"));

    if is_live_stripe {
        let pk = env_nonempty_with(
            &["STRIPE_PUBLISHABLE_KEY", "MEOWACC_STRIPE_PUBLISHABLE_KEY"],
            &lookup,
        )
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

        if env_nonempty_with(
            &["STRIPE_WEBHOOK_SECRET", "MEOWACC_STRIPE_WEBHOOK_SECRET"],
            &lookup,
        )
        .is_none()
        {
            return Err(
                "STRIPE_WEBHOOK_SECRET (or MEOWACC_STRIPE_WEBHOOK_SECRET) is required when sk_live_ is configured"
                    .to_string(),
            );
        }

        let internal =
            env_nonempty_with(&["MEOWACC_INTERNAL_SECRET"], &lookup).ok_or_else(|| {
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
    use std::collections::HashMap;

    use super::validate_production_rollout_with;

    #[test]
    fn live_stripe_requires_pk_live_webhook_and_strong_internal_secret() {
        let mut env = HashMap::<&str, String>::new();
        env.insert(
            "STRIPE_SECRET_KEY",
            "sk_live_dummy_rollout_check".to_string(),
        );
        env.insert("STRIPE_PUBLISHABLE_KEY", "pk_test_mismatched".to_string());
        env.insert(
            "STRIPE_WEBHOOK_SECRET",
            "whsec_dummy_live_secret".to_string(),
        );
        env.insert(
            "MEOWACC_INTERNAL_SECRET",
            "prod-meowacc-internal-secret-999".to_string(),
        );

        let pk_err = validate_production_rollout_with(false, false, |k| env.get(k).cloned())
            .expect_err("sk_live_ + pk_test_ must fail closed");
        assert!(pk_err.contains("pk_live_"));

        env.insert(
            "STRIPE_PUBLISHABLE_KEY",
            "pk_live_dummy_rollout_check".to_string(),
        );
        env.remove("STRIPE_WEBHOOK_SECRET");
        let wh_err = validate_production_rollout_with(false, false, |k| env.get(k).cloned())
            .expect_err("sk_live_ without STRIPE_WEBHOOK_SECRET must fail closed");
        assert!(wh_err.contains("STRIPE_WEBHOOK_SECRET"));

        env.insert(
            "STRIPE_WEBHOOK_SECRET",
            "whsec_dummy_live_secret".to_string(),
        );
        env.insert("MEOWACC_INTERNAL_SECRET", "short".to_string());
        let int_err = validate_production_rollout_with(false, false, |k| env.get(k).cloned())
            .expect_err("short MEOWACC_INTERNAL_SECRET must fail closed");
        assert!(int_err.contains("MEOWACC_INTERNAL_SECRET"));

        env.insert(
            "MEOWACC_INTERNAL_SECRET",
            "prod-meowacc-internal-secret-999".to_string(),
        );
        validate_production_rollout_with(false, false, |k| env.get(k).cloned())
            .expect("valid live Stripe config must pass");

        // Local mode always passes
        env.remove("STRIPE_WEBHOOK_SECRET");
        validate_production_rollout_with(true, false, |k| env.get(k).cloned())
            .expect("local mode allows dev defaults");
    }
}
