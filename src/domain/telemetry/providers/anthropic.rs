// [LAYER: DOMAIN]
//! Anthropic Claude provider module (`anthropic`).

use crate::domain::telemetry::providers::types::{
    IRankingProviderAdapter, RankingModelDescriptor, RankingProviderTier, RankingWireProtocol,
};
use crate::domain::telemetry::types::BillingKind;

#[derive(Debug, Default)]
pub struct AnthropicRankingProvider;

impl AnthropicRankingProvider {
    pub const fn new() -> Self {
        Self
    }
}

impl IRankingProviderAdapter for AnthropicRankingProvider {
    fn id(&self) -> &'static str {
        "anthropic"
    }

    fn display_name(&self) -> &'static str {
        "Anthropic Claude"
    }

    fn monogram(&self) -> &'static str {
        "CL"
    }

    fn color_hex(&self) -> &'static str {
        "#30d158"
    }

    fn tier(&self) -> RankingProviderTier {
        RankingProviderTier::Flagship
    }

    fn wire_protocol(&self) -> RankingWireProtocol {
        RankingWireProtocol::AnthropicMessages
    }

    fn default_billing_kind(&self) -> BillingKind {
        BillingKind::Metered
    }

    fn best_for(&self) -> &'static str {
        "High verified-ship rate, clean surgical edits & prompt cache efficiency"
    }

    fn billing_hint(&self) -> &'static str {
        "Pay-per-token"
    }

    fn docs_url(&self) -> &'static str {
        "https://docs.anthropic.com/en/docs/about-claude/models"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["claude", "anthropic-api"]
    }

    fn models(&self) -> Vec<RankingModelDescriptor> {
        vec![
            RankingModelDescriptor {
                id: "claude-sonnet-5.5".to_string(),
                display_name: "Claude 5.5 Sonnet".to_string(),
                role: "Balanced Shipper".to_string(),
                summary: "High first-try verification rate with disciplined diff hygiene and low wasted tokens.".to_string(),
                context_window_tokens: 200_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec!["claude-sonnet-5-5".to_string()],
            },
            RankingModelDescriptor {
                id: "claude-opus-5.5".to_string(),
                display_name: "Claude 5.5 Opus".to_string(),
                role: "Flagship Architect".to_string(),
                summary: "Deep systems reasoning for multi-crate refactors and invariant-heavy debugging.".to_string(),
                context_window_tokens: 200_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec!["claude-opus-5-5".to_string()],
            },
            RankingModelDescriptor {
                id: "claude-haiku-5.5".to_string(),
                display_name: "Claude 5.5 Haiku".to_string(),
                role: "Fastest".to_string(),
                summary: "Sub-second lightweight coding assistant for quick edits, triage, and commit prep.".to_string(),
                context_window_tokens: 200_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec!["claude-haiku-5-5".to_string()],
            },
        ]
    }
}

#[derive(Debug, Default)]
pub struct ClaudeSubscriptionRankingProvider;

impl ClaudeSubscriptionRankingProvider {
    pub const fn new() -> Self {
        Self
    }
}

impl IRankingProviderAdapter for ClaudeSubscriptionRankingProvider {
    fn id(&self) -> &'static str {
        "claude-subscription-directsdk-experimental"
    }
    fn display_name(&self) -> &'static str {
        "Claude Subscription"
    }
    fn monogram(&self) -> &'static str {
        "CS"
    }
    fn color_hex(&self) -> &'static str {
        "#4ade80"
    }
    fn tier(&self) -> RankingProviderTier {
        RankingProviderTier::SubscriptionHub
    }
    fn wire_protocol(&self) -> RankingWireProtocol {
        RankingWireProtocol::AnthropicMessages
    }
    fn default_billing_kind(&self) -> BillingKind {
        BillingKind::Subscription
    }
    fn best_for(&self) -> &'static str {
        "Claude Max/Pro OAuth subscription-backed coding sessions"
    }
    fn billing_hint(&self) -> &'static str {
        "Subscription"
    }
    fn docs_url(&self) -> &'static str {
        "https://claude.ai/settings"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["claude-subscription", "claude-max", "claude-code"]
    }
    fn models(&self) -> Vec<RankingModelDescriptor> {
        vec![RankingModelDescriptor {
            id: "claude-sonnet-5.5".to_string(),
            display_name: "Claude 5.5 Sonnet (Sub)".to_string(),
            role: "Subscription Shipper".to_string(),
            summary: "Subscription-backed Sonnet 5.5 coding loop.".to_string(),
            context_window_tokens: 1_000_000,
            default_billing_kind: BillingKind::Subscription,
            aliases: vec!["claude-sonnet-5-5".to_string()],
        }]
    }
}
