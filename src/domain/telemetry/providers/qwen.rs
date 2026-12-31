// [LAYER: DOMAIN]
//! Alibaba Qwen & Model Studio provider family (6 modules matching HEAV3NS-MICRO 1:1).

use crate::domain::telemetry::providers::types::{
    IRankingProviderAdapter, RankingModelDescriptor, RankingProviderTier, RankingWireProtocol,
};
use crate::domain::telemetry::types::BillingKind;

#[derive(Debug, Clone, Copy)]
pub struct QwenRankingProvider {
    id: &'static str,
    display_name: &'static str,
    monogram: &'static str,
    color_hex: &'static str,
    tier: RankingProviderTier,
    wire_protocol: RankingWireProtocol,
    default_billing_kind: BillingKind,
    best_for: &'static str,
    billing_hint: &'static str,
    docs_url: &'static str,
    aliases: &'static [&'static str],
}

impl QwenRankingProvider {
    pub const fn all() -> &'static [Self] {
        &[
            Self {
                id: "qwen",
                display_name: "Alibaba Qwen (DashScope)",
                monogram: "QW",
                color_hex: "#6366f1",
                tier: RankingProviderTier::Flagship,
                wire_protocol: RankingWireProtocol::OpenAiChat,
                default_billing_kind: BillingKind::Metered,
                best_for: "Frontier Qwen 3.8 coding, multilingual repos & high context value",
                billing_hint: "Pay-per-token",
                docs_url: "https://bailian.console.aliyun.com",
                aliases: &["dashscope", "alibaba", "aliyun", "tongyi"],
            },
            Self {
                id: "qwen-anthropic",
                display_name: "Qwen (Anthropic Wire)",
                monogram: "QA",
                color_hex: "#818cf8",
                tier: RankingProviderTier::Flagship,
                wire_protocol: RankingWireProtocol::AnthropicMessages,
                default_billing_kind: BillingKind::Metered,
                best_for: "Qwen 3.8 models routed via Anthropic Messages wire format",
                billing_hint: "Pay-per-token",
                docs_url: "https://bailian.console.aliyun.com",
                aliases: &["dashscope-anthropic"],
            },
            Self {
                id: "modelstudio-token-plan",
                display_name: "Alibaba Cloud Model Studio",
                monogram: "MS",
                color_hex: "#4f46e5",
                tier: RankingProviderTier::SubscriptionHub,
                wire_protocol: RankingWireProtocol::OpenAiChat,
                default_billing_kind: BillingKind::Subscription,
                best_for: "Model Studio subscription token plan for Qwen 3.8 Max",
                billing_hint: "Subscription",
                docs_url: "https://modelstudio.console.alibabacloud.com/",
                aliases: &[
                    "modelstudio",
                    "alibaba-token-plan",
                    "dashscope-token-plan",
                    "modelstudio_token_plan",
                ],
            },
            Self {
                id: "modelstudio-token-plan-anthropic",
                display_name: "Model Studio (Token Plan, Anthropic)",
                monogram: "MA",
                color_hex: "#4338ca",
                tier: RankingProviderTier::SubscriptionHub,
                wire_protocol: RankingWireProtocol::AnthropicMessages,
                default_billing_kind: BillingKind::Subscription,
                best_for: "Model Studio token plan over Anthropic Messages wire",
                billing_hint: "Subscription",
                docs_url: "https://modelstudio.console.alibabacloud.com/",
                aliases: &[
                    "alibaba-token-plan-anthropic",
                    "modelstudio_token_plan_anthropic",
                ],
            },
            Self {
                id: "modelstudio-coding-plan",
                display_name: "Model Studio (Coding Plan)",
                monogram: "MC",
                color_hex: "#7c3aed",
                tier: RankingProviderTier::SubscriptionHub,
                wire_protocol: RankingWireProtocol::OpenAiChat,
                default_billing_kind: BillingKind::Subscription,
                best_for: "Dedicated Alibaba Model Studio coding subscription tier",
                billing_hint: "Subscription",
                docs_url: "https://modelstudio.console.alibabacloud.com/",
                aliases: &[
                    "alibaba-coding-plan",
                    "dashscope-coding-plan",
                    "modelstudio_coding_plan",
                ],
            },
            Self {
                id: "modelstudio-coding-plan-anthropic",
                display_name: "Model Studio (Coding Plan, Anthropic)",
                monogram: "MK",
                color_hex: "#6d28d9",
                tier: RankingProviderTier::SubscriptionHub,
                wire_protocol: RankingWireProtocol::AnthropicMessages,
                default_billing_kind: BillingKind::Subscription,
                best_for: "Model Studio coding subscription over Anthropic Messages wire",
                billing_hint: "Subscription",
                docs_url: "https://modelstudio.console.alibabacloud.com/",
                aliases: &[
                    "alibaba-coding-plan-anthropic",
                    "modelstudio_coding_plan_anthropic",
                ],
            },
        ]
    }
}

impl IRankingProviderAdapter for QwenRankingProvider {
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
        self.wire_protocol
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
        let b = self.default_billing_kind;
        vec![
            RankingModelDescriptor {
                id: "qwen3.8-max-prime".to_string(),
                display_name: "Qwen 3.8 Max Prime".to_string(),
                role: "Flagship Coding".to_string(),
                summary: "Top-tier Qwen 3.8 coding and multi-file architecture specialist."
                    .to_string(),
                context_window_tokens: 262_144,
                default_billing_kind: b,
                aliases: vec!["qwen3.8-max".to_string()],
            },
            RankingModelDescriptor {
                id: "qwen3.8-max-0902".to_string(),
                display_name: "Qwen 3.8 Max (0902)".to_string(),
                role: "Balanced Frontier".to_string(),
                summary: "Pinned Qwen 3.8 Max snapshot for deterministic engineering sessions."
                    .to_string(),
                context_window_tokens: 262_144,
                default_billing_kind: b,
                aliases: vec![],
            },
            RankingModelDescriptor {
                id: "qwen3.8-flash".to_string(),
                display_name: "Qwen 3.8 Flash".to_string(),
                role: "Fast & Light".to_string(),
                summary: "Low-latency high-throughput Qwen coding assistant.".to_string(),
                context_window_tokens: 262_144,
                default_billing_kind: b,
                aliases: vec![],
            },
        ]
    }
}
