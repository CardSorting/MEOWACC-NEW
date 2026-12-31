// [LAYER: DOMAIN]
//! Coding gateways & subscription routers (4 modules matching HEAV3NS-MICRO 1:1).

use crate::domain::telemetry::providers::types::{
    IRankingProviderAdapter, RankingModelDescriptor, RankingProviderTier, RankingWireProtocol,
};
use crate::domain::telemetry::types::BillingKind;

#[derive(Debug, Clone, Copy)]
pub struct CodingGatewayRankingProvider {
    id: &'static str,
    display_name: &'static str,
    monogram: &'static str,
    color_hex: &'static str,
    tier: RankingProviderTier,
    default_billing_kind: BillingKind,
    best_for: &'static str,
    billing_hint: &'static str,
    docs_url: &'static str,
    aliases: &'static [&'static str],
    default_model: &'static str,
    default_model_label: &'static str,
}

impl CodingGatewayRankingProvider {
    pub const fn all() -> &'static [Self] {
        &[
            Self {
                id: "codewhale",
                display_name: "Codewhale",
                monogram: "CW",
                color_hex: "#0ea5e9",
                tier: RankingProviderTier::FastRouter,
                default_billing_kind: BillingKind::Metered,
                best_for: "Codewhale multi-dialect sovereign coding router",
                billing_hint: "Pay-per-token",
                docs_url: "https://codewhale.net",
                aliases: &[
                    "codewhale-api",
                    "codewhale_api",
                    "cw-api",
                    "codewhale-cloud",
                ],
                default_model: "deepseek/deepseek-v4-pro",
                default_model_label: "DeepSeek V4 Pro (Codewhale)",
            },
            Self {
                id: "opencode",
                display_name: "OpenCode Zen",
                monogram: "OZ",
                color_hex: "#2dd4bf",
                tier: RankingProviderTier::FastRouter,
                default_billing_kind: BillingKind::Metered,
                best_for: "OpenCode Zen curated frontier coding endpoints",
                billing_hint: "Pay-per-token",
                docs_url: "https://opencode.ai/zen",
                aliases: &["opencode-zen", "opencode_zen", "zen"],
                default_model: "claude-sonnet-4.6",
                default_model_label: "Claude Sonnet 4.6 (Zen)",
            },
            Self {
                id: "opencode-go",
                display_name: "OpenCode Go",
                monogram: "OG",
                color_hex: "#14b8a6",
                tier: RankingProviderTier::SubscriptionHub,
                default_billing_kind: BillingKind::Subscription,
                best_for: "OpenCode Go flat-rate coding subscription transport",
                billing_hint: "Subscription",
                docs_url: "https://opencode.ai/auth",
                aliases: &["opencode_go", "opencodego"],
                default_model: "deepseek-v4-pro",
                default_model_label: "DeepSeek V4 Pro (OpenCode Go)",
            },
            Self {
                id: "cline-pass",
                display_name: "Cline Pass",
                monogram: "CP",
                color_hex: "#60a5fa",
                tier: RankingProviderTier::SubscriptionHub,
                default_billing_kind: BillingKind::Subscription,
                best_for: "Cline Pass unified coding subscription credits",
                billing_hint: "Subscription",
                docs_url: "https://app.cline.bot",
                aliases: &["cline", "clinepass", "cline_pass"],
                default_model: "anthropic/claude-sonnet-5.5",
                default_model_label: "Claude 5.5 Sonnet (Cline Pass)",
            },
        ]
    }
}

impl IRankingProviderAdapter for CodingGatewayRankingProvider {
    fn id(&self) -> &'static str {
        self.id
    }
    fn display_name(&self) -> &'static str {
        self.display_name
    }
    fn monogram(&self) -> &'static str {
        self.monogram
    }
    fn color_hex(&self) -> &'static str {
        self.color_hex
    }
    fn tier(&self) -> RankingProviderTier {
        self.tier
    }
    fn wire_protocol(&self) -> RankingWireProtocol {
        RankingWireProtocol::OpenAiChat
    }
    fn default_billing_kind(&self) -> BillingKind {
        self.default_billing_kind
    }
    fn best_for(&self) -> &'static str {
        self.best_for
    }
    fn billing_hint(&self) -> &'static str {
        self.billing_hint
    }
    fn docs_url(&self) -> &'static str {
        self.docs_url
    }
    fn aliases(&self) -> &'static [&'static str] {
        self.aliases
    }
    fn models(&self) -> Vec<RankingModelDescriptor> {
        vec![RankingModelDescriptor {
            id: self.default_model.to_string(),
            display_name: self.default_model_label.to_string(),
            role: "Gateway Default".to_string(),
            summary: format!("Default coding route on {}.", self.display_name),
            context_window_tokens: 200_000,
            default_billing_kind: self.default_billing_kind,
            aliases: vec![],
        }]
    }
}
