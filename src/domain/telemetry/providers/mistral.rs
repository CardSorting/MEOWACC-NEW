// [LAYER: DOMAIN]
//! Mistral provider module (`mistral`).

use crate::domain::telemetry::providers::types::{
    IRankingProviderAdapter, RankingModelDescriptor, RankingProviderTier, RankingWireProtocol,
};
use crate::domain::telemetry::types::BillingKind;

#[derive(Debug, Default)]
pub struct MistralRankingProvider;

impl MistralRankingProvider {
    pub const fn new() -> Self {
        Self
    }
}

impl IRankingProviderAdapter for MistralRankingProvider {
    fn id(&self) -> &'static str {
        "mistral"
    }

    fn display_name(&self) -> &'static str {
        "Mistral AI"
    }

    fn monogram(&self) -> &'static str {
        "MI"
    }

    fn color_hex(&self) -> &'static str {
        "#ff7f50"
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
        "Dedicated Devstral/Codestral code-native completion & European hosting"
    }

    fn billing_hint(&self) -> &'static str {
        "Pay-per-token"
    }

    fn docs_url(&self) -> &'static str {
        "https://docs.mistral.ai/getting-started/models/models_overview/"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["mistral-ai", "mistralai"]
    }

    fn models(&self) -> Vec<RankingModelDescriptor> {
        vec![
            RankingModelDescriptor {
                id: "devstral-2".to_string(),
                display_name: "Devstral 2".to_string(),
                role: "Agentic Coding".to_string(),
                summary: "Purpose-built software engineering model tuned for repository editing and verification.".to_string(),
                context_window_tokens: 256_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec!["devstral-latest".to_string()],
            },
            RankingModelDescriptor {
                id: "codestral-latest".to_string(),
                display_name: "Codestral".to_string(),
                role: "Fast Code".to_string(),
                summary: "Snappy code completion and fill-in-the-middle edits across 80+ languages.".to_string(),
                context_window_tokens: 256_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec![],
            },
        ]
    }
}
