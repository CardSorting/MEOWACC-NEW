// [LAYER: DOMAIN]
//! OpenAI Direct API (`openai`) and OpenAI Codex Subscription (`openai-codex`) provider modules.

use crate::domain::telemetry::providers::types::{
    IRankingProviderAdapter, RankingModelDescriptor, RankingProviderTier, RankingWireProtocol,
};
use crate::domain::telemetry::types::BillingKind;

#[derive(Debug, Default)]
pub struct OpenAiRankingProvider;

impl OpenAiRankingProvider {
    pub const fn new() -> Self {
        Self
    }
}

impl IRankingProviderAdapter for OpenAiRankingProvider {
    fn id(&self) -> &'static str {
        "openai"
    }

    fn display_name(&self) -> &'static str {
        "OpenAI"
    }

    fn monogram(&self) -> &'static str {
        "OA"
    }

    fn color_hex(&self) -> &'static str {
        "#3a5ee0"
    }

    fn tier(&self) -> RankingProviderTier {
        RankingProviderTier::Flagship
    }

    fn wire_protocol(&self) -> RankingWireProtocol {
        RankingWireProtocol::OpenAiResponses
    }

    fn default_billing_kind(&self) -> BillingKind {
        BillingKind::Metered
    }

    fn best_for(&self) -> &'static str {
        "Flagship multi-file coding, Responses API caching & fast iteration"
    }

    fn billing_hint(&self) -> &'static str {
        "Pay-per-token"
    }

    fn docs_url(&self) -> &'static str {
        "https://platform.openai.com/docs/models"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["openai-api", "openai_api"]
    }

    fn models(&self) -> Vec<RankingModelDescriptor> {
        vec![
            RankingModelDescriptor {
                id: "gpt-6-luna".to_string(),
                display_name: "GPT-6 Luna".to_string(),
                role: "Balanced Frontier".to_string(),
                summary: "Low-latency structured tool calling and steady prefix cache reuse across coding loops.".to_string(),
                context_window_tokens: 400_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec!["gpt6-luna".to_string()],
            },
            RankingModelDescriptor {
                id: "gpt-6-luna-pro".to_string(),
                display_name: "GPT-6 Luna Pro".to_string(),
                role: "Deep Reasoning".to_string(),
                summary: "High-effort architectural synthesis and verification-heavy refactors.".to_string(),
                context_window_tokens: 400_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec![],
            },
            RankingModelDescriptor {
                id: "gpt-6.3-astra".to_string(),
                display_name: "GPT-6.3 Astra".to_string(),
                role: "Agentic Coding".to_string(),
                summary: "High-precision parallel tool fan-out tuned for long multi-step repository engineering.".to_string(),
                context_window_tokens: 400_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec!["gpt-6.2-astra".to_string()],
            },
            RankingModelDescriptor {
                id: "gpt-5.6-terra".to_string(),
                display_name: "GPT-5.6 Terra".to_string(),
                role: "High-Volume Workhorse".to_string(),
                summary: "Fast, reliable everyday coding workhorse with tight edit discipline and low wall-clock TTFT.".to_string(),
                context_window_tokens: 256_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec![],
            },
            RankingModelDescriptor {
                id: "gpt-4o".to_string(),
                display_name: "GPT-4o".to_string(),
                role: "Fast Generalist".to_string(),
                summary: "Responsive multimodal generalist used for quick triage, docs, and lightweight code edits.".to_string(),
                context_window_tokens: 128_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec!["gpt-4o-latest".to_string()],
            },
        ]
    }
}

#[derive(Debug, Default)]
pub struct OpenAiCodexRankingProvider;

impl OpenAiCodexRankingProvider {
    pub const fn new() -> Self {
        Self
    }
}

impl IRankingProviderAdapter for OpenAiCodexRankingProvider {
    fn id(&self) -> &'static str {
        "openai-codex"
    }

    fn display_name(&self) -> &'static str {
        "OpenAI Codex"
    }

    fn monogram(&self) -> &'static str {
        "CX"
    }

    fn color_hex(&self) -> &'static str {
        "#ffb340"
    }

    fn tier(&self) -> RankingProviderTier {
        RankingProviderTier::SubscriptionHub
    }

    fn wire_protocol(&self) -> RankingWireProtocol {
        RankingWireProtocol::OpenAiCodex
    }

    fn default_billing_kind(&self) -> BillingKind {
        BillingKind::Subscription
    }

    fn best_for(&self) -> &'static str {
        "ChatGPT/Codex OAuth subscription-backed agent execution"
    }

    fn billing_hint(&self) -> &'static str {
        "Subscription"
    }

    fn docs_url(&self) -> &'static str {
        "https://platform.openai.com/docs/codex"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["codex", "openai_codex", "chatgpt-codex"]
    }

    fn models(&self) -> Vec<RankingModelDescriptor> {
        vec![
            RankingModelDescriptor {
                id: "gpt-6-luna".to_string(),
                display_name: "GPT-6 Luna (Codex)".to_string(),
                role: "Subscription Frontier".to_string(),
                summary: "Subscription-routed Luna execution via the Codex OAuth transport."
                    .to_string(),
                context_window_tokens: 400_000,
                default_billing_kind: BillingKind::Subscription,
                aliases: vec![],
            },
            RankingModelDescriptor {
                id: "gpt-6-luna-pro".to_string(),
                display_name: "GPT-6 Luna Pro (Codex)".to_string(),
                role: "Subscription Deep".to_string(),
                summary: "Extended-horizon coding turns routed over Codex subscription quotas."
                    .to_string(),
                context_window_tokens: 400_000,
                default_billing_kind: BillingKind::Subscription,
                aliases: vec![],
            },
            RankingModelDescriptor {
                id: "gpt-5.6-terra".to_string(),
                display_name: "GPT-5.6 Terra (Codex)".to_string(),
                role: "Subscription Workhorse".to_string(),
                summary:
                    "Subscription-backed Terra turns for iterative terminal and test execution."
                        .to_string(),
                context_window_tokens: 256_000,
                default_billing_kind: BillingKind::Subscription,
                aliases: vec![],
            },
        ]
    }
}
