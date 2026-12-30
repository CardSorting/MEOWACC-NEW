// [LAYER: UI]
//! Fail-closed production rollout environment validation for Cloudflare deployments.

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

    if let Some(internal) = lookup("MEOWACC_INTERNAL_SECRET")
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
    {
        if is_placeholder_secret(&internal) {
            return Err(
                "MEOWACC_INTERNAL_SECRET must not be a sample/placeholder secret (>= 16 chars)"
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
    fn production_rollout_rejects_placeholder_internal_secret() {
        let mut env = HashMap::<&str, String>::new();
        env.insert("MEOWACC_INTERNAL_SECRET", "short".to_string());
        let err = validate_production_rollout_with(false, false, |k| env.get(k).cloned())
            .expect_err("short MEOWACC_INTERNAL_SECRET must fail closed");
        assert!(err.contains("MEOWACC_INTERNAL_SECRET"));

        env.insert(
            "MEOWACC_INTERNAL_SECRET",
            "prod-meowacc-internal-secret-999".to_string(),
        );
        validate_production_rollout_with(false, false, |k| env.get(k).cloned())
            .expect("strong internal secret passes");

        // Local mode always passes
        env.insert("MEOWACC_INTERNAL_SECRET", "short".to_string());
        validate_production_rollout_with(true, false, |k| env.get(k).cloned())
            .expect("local mode allows dev defaults");
    }
}
