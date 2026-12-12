// [LAYER: UI]
//! CLI inspector for MEOW/ACC subscription tiers, native HEAV3NS-CODE limits, and live Stripe
//! configuration readiness (`meowacc tiers`, `meowacc billing status`), ported from GALXAI.

use serde_json::json;

use crate::domain::{list_billing_plans, AccountTier};
use crate::infrastructure::stripe_readiness_with_probe;

fn load_dotenv_defaults_if_unset() {
    let Ok(raw) = std::fs::read_to_string(".env") else {
        return;
    };
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let cleaned = trimmed.strip_prefix("export ").unwrap_or(trimmed).trim();
        let Some((k, v)) = cleaned.split_once('=') else {
            continue;
        };
        let key = k.trim();
        if key.is_empty() || std::env::var_os(key).is_some() {
            continue;
        }
        let mut val = v.trim().to_string();
        if (val.starts_with('"') && val.ends_with('"') && val.len() >= 2)
            || (val.starts_with('\'') && val.ends_with('\'') && val.len() >= 2)
        {
            val = val[1..val.len() - 1].to_string();
        }
        if !val.is_empty() {
            std::env::set_var(key, val);
        }
    }
}

fn env_present(keys: &[&str]) -> bool {
    keys.iter().any(|k| {
        std::env::var(k)
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
    })
}

pub async fn run_billing_cli(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    load_dotenv_defaults_if_unset();
    let json_mode = args.iter().any(|a| a == "--json");
    let probe_live = args.iter().any(|a| a == "--probe");
    let check_stripe = args.iter().any(|a| a == "--check-stripe")
        || matches!(args.first().map(String::as_str), Some("status"));

    if matches!(
        args.first().map(String::as_str),
        Some("--help" | "-h" | "help")
    ) {
        println!(
            "Usage:\n  meowacc tiers [--json] [--check-stripe] [--probe]\n  meowacc billing tiers [--json] [--check-stripe] [--probe]\n  meowacc billing status [--json] [--probe]"
        );
        return Ok(());
    }

    let plans = list_billing_plans();
    let stripe_info = if check_stripe {
        let readiness = stripe_readiness_with_probe(probe_live).await;
        Some(json!({
            "readiness": readiness,
            "env_presence": {
                "STRIPE_SECRET_KEY": env_present(&["STRIPE_SECRET_KEY", "MEOWACC_STRIPE_SECRET_KEY"]),
                "STRIPE_PUBLISHABLE_KEY": env_present(&["STRIPE_PUBLISHABLE_KEY", "MEOWACC_STRIPE_PUBLISHABLE_KEY"]),
                "STRIPE_WEBHOOK_SECRET": env_present(&["STRIPE_WEBHOOK_SECRET", "MEOWACC_STRIPE_WEBHOOK_SECRET"]),
                "STRIPE_PRICE_STUDIO_MONTHLY": env_present(&["STRIPE_PRICE_STUDIO_MONTHLY", "MEOWACC_STRIPE_PRICE_STUDIO_MONTHLY"]),
                "STRIPE_PRICE_STUDIO_ANNUAL": env_present(&["STRIPE_PRICE_STUDIO_ANNUAL", "MEOWACC_STRIPE_PRICE_STUDIO_ANNUAL"]),
                "STRIPE_PRICE_ENTERPRISE_MONTHLY": env_present(&["STRIPE_PRICE_ENTERPRISE_MONTHLY", "MEOWACC_STRIPE_PRICE_ENTERPRISE_MONTHLY"]),
                "STRIPE_PRICE_ENTERPRISE_ANNUAL": env_present(&["STRIPE_PRICE_ENTERPRISE_ANNUAL", "MEOWACC_STRIPE_PRICE_ENTERPRISE_ANNUAL"]),
                "STRIPE_BILLING_PORTAL_CONFIG_ID": env_present(&["STRIPE_BILLING_PORTAL_CONFIG_ID", "MEOWACC_STRIPE_BILLING_PORTAL_CONFIG_ID"]),
            }
        }))
    } else {
        None
    };

    if json_mode {
        let out = if let Some(st) = stripe_info {
            json!({ "tiers": plans, "stripe": st })
        } else {
            json!({ "tiers": plans })
        };
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }

    println!("MEOW/ACC Workspace & HEAV3NS-CODE Subscription Tiers:");
    for plan in &plans {
        let price_label = match plan.tier {
            AccountTier::Solo => "$0/mo".to_string(),
            _ => format!(
                "${}/mo (${}/yr)",
                plan.monthly_price_cents / 100,
                plan.annual_total_cents / 100
            ),
        };
        println!(
            "  - {:13} ({:10}) | {:18} | seats={:<3} windows={:<2} | swarm={} critical_review={} | BYOK markup=0%",
            plan.name,
            plan.code,
            price_label,
            plan.native_permissions.seat_limit,
            plan.native_permissions.max_concurrent_workspaces,
            plan.native_permissions.agent_swarm_enabled,
            plan.native_permissions.critical_review_enabled,
        );
    }

    if let Some(st) = stripe_info {
        println!("\nStripe Billing & Provisioning Readiness (keys redacted):");
        if let Some(r) = st.get("readiness") {
            println!(
                "  mode:               {}",
                r["mode"].as_str().unwrap_or("simulated")
            );
            println!("  configured:         {}", r["configured"]);
            println!("  strict_billing:     {}", r["strict_stripe_billing"]);
            println!("  portal_configured:  {}", r["billing_portal_configured"]);
            println!("  webhook_configured: {}", r["webhook_secret_configured"]);
            if let Some(acct) = r["platform_account_id"].as_str() {
                println!("  platform_account:   {acct}");
            }
        }
        if let Some(map) = st.get("env_presence").and_then(|v| v.as_object()) {
            for (k, v) in map {
                let mark = if v.as_bool() == Some(true) {
                    "SET"
                } else {
                    "MISSING"
                };
                println!("  {k:<34} {mark}");
            }
        }
    }

    Ok(())
}
