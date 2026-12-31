// [LAYER: DOMAIN]
//! Google Gemini provider module (`gemini`).

use crate::domain::telemetry::providers::types::{
    IRankingProviderAdapter, RankingModelDescriptor, RankingProviderTier, RankingWireProtocol,
};
use crate::domain::telemetry::types::BillingKind;

#[derive(Debug, Default)]
pub struct GeminiRankingProvider;

impl GeminiRankingProvider {
    pub const fn new() -> Self {
        Self
    }
}

impl IRankingProviderAdapter for GeminiRankingProvider {
    fn id(&self) -> &'static str {
        "gemini"
    }

    fn display_name(&self) -> &'static str {
        "Google Gemini"
    }

    fn monogram(&self) -> &'static str {
        "GG"
    }

    fn color_hex(&self) -> &'static str {
        "#a9b9ff"
    }

    fn tier(&self) -> RankingProviderTier {
        RankingProviderTier::Flagship
    }

    fn wire_protocol(&self) -> RankingWireProtocol {
        RankingWireProtocol::GeminiNative
    }

    fn default_billing_kind(&self) -> BillingKind {
        BillingKind::Metered
    }

    fn best_for(&self) -> &'static str {
        "Long-context repository comprehension & multimodal code reviews"
    }

    fn billing_hint(&self) -> &'static str {
        "Pay-per-token"
    }

    fn docs_url(&self) -> &'static str {
        "https://ai.google.dev/gemini-api/docs/models"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["google", "google-gemini", "google-ai", "vertex"]
    }

    fn models(&self) -> Vec<RankingModelDescriptor> {
        vec![
            RankingModelDescriptor {
                id: "gemini-4-neon".to_string(),
                display_name: "Gemini 4 Neon".to_string(),
                role: "Balanced".to_string(),
                summary: "Large-context coding assistant balancing repository breadth with snappy latency.".to_string(),
                context_window_tokens: 1_000_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec![],
            },
            RankingModelDescriptor {
                id: "gemini-4-carbon".to_string(),
                display_name: "Gemini 4 Carbon".to_string(),
                role: "Flagship".to_string(),
                summary: "Heavyweight deep-reasoning tier for multi-file migrations and complex specs.".to_string(),
                context_window_tokens: 1_000_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec![],
            },
            RankingModelDescriptor {
                id: "gemini-4-hydrogen".to_string(),
                display_name: "Gemini 4 Hydrogen".to_string(),
                role: "Fastest".to_string(),
                summary: "Low-cost, low-TTFT engine for high-frequency edits and test loops.".to_string(),
                context_window_tokens: 1_000_000,
                default_billing_kind: BillingKind::Metered,
                aliases: vec![],
            },
        ]
    }
}
