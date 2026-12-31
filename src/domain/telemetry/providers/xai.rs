// [LAYER: DOMAIN]
//! xAI Grok provider module (`xai`).

use crate::domain::telemetry::providers::types::{
    IRankingProviderAdapter, RankingModelDescriptor, RankingProviderTier, RankingWireProtocol,
};
use crate::domain::telemetry::types::BillingKind;

#[derive(Debug, Default)]
pub struct XaiRankingProvider;

impl XaiRankingProvider {
    pub const fn new() -> Self {
        Self
    }
}

impl IRankingProviderAdapter for XaiRankingProvider {
    fn id(&self) -> &'static str {
        "xai"
    }

    fn display_name(&self) -> &'static str {
        "xAI Grok"
    }

    fn monogram(&self) -> &'static str {
        "XA"
    }

    fn color_hex(&self) -> &'static str {
        "#ff2d8d"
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
        "High-speed coding & live technical triage"
    }

    fn billing_hint(&self) -> &'static str {
        "Pay-per-token"
    }

    fn docs_url(&self) -> &'static str {
        "https://docs.x.ai/docs/models"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["grok", "x-ai"]
    }

    fn models(&self) -> Vec<RankingModelDescriptor> {
        vec![
            RankingModelDescriptor {
                id: "grok-code-fast".to_string(),
                display_name: "Grok Code Fast".to_string(),
                role: "Fast Coding".to_string(),
                summary: "Low-latency agent coding model tuned for rapid iterative edits."
                    .to_string(),
                context_window_tokens: 256_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec![],
            },
            RankingModelDescriptor {
                id: "grok-4".to_string(),
                display_name: "Grok 4".to_string(),
                role: "Flagship".to_string(),
                summary:
                    "Frontier reasoning model for demanding technical debugging and synthesis."
                        .to_string(),
                context_window_tokens: 256_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec![],
            },
        ]
    }
}
