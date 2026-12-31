// [LAYER: DOMAIN]
//! DeepSeek provider module (`deepseek`).

use crate::domain::telemetry::providers::types::{
    IRankingProviderAdapter, RankingModelDescriptor, RankingProviderTier, RankingWireProtocol,
};
use crate::domain::telemetry::types::BillingKind;

#[derive(Debug, Default)]
pub struct DeepSeekRankingProvider;

impl DeepSeekRankingProvider {
    pub const fn new() -> Self {
        Self
    }
}

impl IRankingProviderAdapter for DeepSeekRankingProvider {
    fn id(&self) -> &'static str {
        "deepseek"
    }

    fn display_name(&self) -> &'static str {
        "DeepSeek"
    }

    fn monogram(&self) -> &'static str {
        "DS"
    }

    fn color_hex(&self) -> &'static str {
        "#5ac8fa"
    }

    fn tier(&self) -> RankingProviderTier {
        RankingProviderTier::Flagship
    }

    fn wire_protocol(&self) -> RankingWireProtocol {
        RankingWireProtocol::OpenAiChat
    }

    fn default_billing_kind(&self) -> BillingKind {
        BillingKind::Metered
    }

    fn best_for(&self) -> &'static str {
        "Value-leading frontier reasoning & low cost per verified ship"
    }

    fn billing_hint(&self) -> &'static str {
        "Low-cost per-token"
    }

    fn docs_url(&self) -> &'static str {
        "https://api-docs.deepseek.com"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["deepseek-ai"]
    }

    fn models(&self) -> Vec<RankingModelDescriptor> {
        vec![
            RankingModelDescriptor {
                id: "deepseek-v4-pro".to_string(),
                display_name: "DeepSeek V4 Pro".to_string(),
                role: "Flagship Reasoning".to_string(),
                summary: "High-value analytical reasoning for algorithms, compilers, and backend refactors.".to_string(),
                context_window_tokens: 128_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec!["deepseek-reasoner".to_string()],
            },
            RankingModelDescriptor {
                id: "deepseek-flash".to_string(),
                display_name: "DeepSeek Flash".to_string(),
                role: "Fast & Value".to_string(),
                summary: "Economical coding turns with crisp diff execution at a fraction of frontier API cost.".to_string(),
                context_window_tokens: 128_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec!["deepseek-chat".to_string()],
            },
        ]
    }
}

#[derive(Debug, Default)]
pub struct DeepSeekAnthropicRankingProvider;

impl DeepSeekAnthropicRankingProvider {
    pub const fn new() -> Self {
        Self
    }
}

impl IRankingProviderAdapter for DeepSeekAnthropicRankingProvider {
    fn id(&self) -> &'static str {
        "deepseek-anthropic"
    }
    fn display_name(&self) -> &'static str {
        "DeepSeek (Anthropic Wire)"
    }
    fn monogram(&self) -> &'static str {
        "DA"
    }
    fn color_hex(&self) -> &'static str {
        "#38bdf8"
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
        "DeepSeek V4/Chat over Anthropic Messages wire compatibility"
    }
    fn billing_hint(&self) -> &'static str {
        "Low-cost per-token"
    }
    fn docs_url(&self) -> &'static str {
        "https://platform.deepseek.com/api_keys"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["deepseek-claude"]
    }
    fn models(&self) -> Vec<RankingModelDescriptor> {
        DeepSeekRankingProvider::new().models()
    }
}
