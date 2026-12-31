// [LAYER: DOMAIN]
//! Local & self-hosted provider modules (`ollama`, `litellm`, and fallback `custom`).

use crate::domain::telemetry::providers::types::{
    IRankingProviderAdapter, RankingModelDescriptor, RankingProviderTier, RankingWireProtocol,
};
use crate::domain::telemetry::types::BillingKind;

#[derive(Debug, Default)]
pub struct OllamaRankingProvider;

impl OllamaRankingProvider {
    pub const fn new() -> Self {
        Self
    }
}

impl IRankingProviderAdapter for OllamaRankingProvider {
    fn id(&self) -> &'static str {
        "ollama"
    }

    fn display_name(&self) -> &'static str {
        "Local Ollama"
    }

    fn monogram(&self) -> &'static str {
        "OL"
    }

    fn color_hex(&self) -> &'static str {
        "#34d399"
    }

    fn tier(&self) -> RankingProviderTier {
        RankingProviderTier::LocalCustom
    }

    fn wire_protocol(&self) -> RankingWireProtocol {
        RankingWireProtocol::LocalOpenAi
    }

    fn default_billing_kind(&self) -> BillingKind {
        BillingKind::LocalNoBill
    }

    fn is_local(&self) -> bool {
        true
    }

    fn best_for(&self) -> &'static str {
        "100% private $0/token local Apple Silicon & workstation coding"
    }

    fn billing_hint(&self) -> &'static str {
        "Free local ($0.00)"
    }

    fn docs_url(&self) -> &'static str {
        "https://ollama.com/library"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["local", "ollama-local"]
    }

    fn models(&self) -> Vec<RankingModelDescriptor> {
        vec![
            RankingModelDescriptor {
                id: "gemma4".to_string(),
                display_name: "Gemma 4 Local".to_string(),
                role: "Local Balanced".to_string(),
                summary: "Private on-device coding assistant with zero per-token API fees."
                    .to_string(),
                context_window_tokens: 128_000,
                default_billing_kind: BillingKind::LocalNoBill,
                aliases: vec![],
            },
            RankingModelDescriptor {
                id: "qwen3.8:27b-q4_K_M".to_string(),
                display_name: "Qwen 3.8 27B (Q4)".to_string(),
                role: "Local Deep".to_string(),
                summary:
                    "Quantized 27B open weights for multi-file local refactoring on Apple Silicon."
                        .to_string(),
                context_window_tokens: 128_000,
                default_billing_kind: BillingKind::LocalNoBill,
                aliases: vec!["qwen3".to_string()],
            },
        ]
    }
}

#[derive(Debug, Default)]
pub struct LiteLlmRankingProvider;

impl LiteLlmRankingProvider {
    pub const fn new() -> Self {
        Self
    }
}

impl IRankingProviderAdapter for LiteLlmRankingProvider {
    fn id(&self) -> &'static str {
        "litellm"
    }

    fn display_name(&self) -> &'static str {
        "LiteLLM Proxy"
    }

    fn monogram(&self) -> &'static str {
        "LL"
    }

    fn color_hex(&self) -> &'static str {
        "#94a3b8"
    }

    fn tier(&self) -> RankingProviderTier {
        RankingProviderTier::LocalCustom
    }

    fn wire_protocol(&self) -> RankingWireProtocol {
        RankingWireProtocol::CustomOpenAi
    }

    fn default_billing_kind(&self) -> BillingKind {
        BillingKind::Unknown
    }

    fn best_for(&self) -> &'static str {
        "Self-hosted enterprise gateway & internal model routing"
    }

    fn billing_hint(&self) -> &'static str {
        "Self-hosted proxy"
    }

    fn docs_url(&self) -> &'static str {
        "https://docs.litellm.ai"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["lite-llm", "proxy"]
    }

    fn models(&self) -> Vec<RankingModelDescriptor> {
        vec![]
    }
}

#[derive(Debug, Default)]
pub struct CustomRankingProvider;

impl CustomRankingProvider {
    pub const fn new() -> Self {
        Self
    }
}

impl IRankingProviderAdapter for CustomRankingProvider {
    fn id(&self) -> &'static str {
        "custom"
    }

    fn display_name(&self) -> &'static str {
        "Custom Endpoint"
    }

    fn monogram(&self) -> &'static str {
        "CU"
    }

    fn color_hex(&self) -> &'static str {
        "#cbd5e1"
    }

    fn tier(&self) -> RankingProviderTier {
        RankingProviderTier::LocalCustom
    }

    fn wire_protocol(&self) -> RankingWireProtocol {
        RankingWireProtocol::CustomOpenAi
    }

    fn default_billing_kind(&self) -> BillingKind {
        BillingKind::Unknown
    }

    fn best_for(&self) -> &'static str {
        "Any verified custom OpenAI-compatible or private endpoint"
    }

    fn billing_hint(&self) -> &'static str {
        "Custom"
    }

    fn docs_url(&self) -> &'static str {
        "https://meowacc.com/rankings"
    }

    fn models(&self) -> Vec<RankingModelDescriptor> {
        vec![]
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LocalRuntimeRankingProvider {
    id: &'static str,
    display_name: &'static str,
    monogram: &'static str,
    color_hex: &'static str,
    best_for: &'static str,
    billing_hint: &'static str,
    docs_url: &'static str,
    aliases: &'static [&'static str],
    default_model: Option<(&'static str, &'static str)>,
}

impl LocalRuntimeRankingProvider {
    pub const fn all() -> &'static [Self] {
        &[
            Self {
                id: "vllm",
                display_name: "vLLM (Local)",
                monogram: "VL",
                color_hex: "#2dd4bf",
                best_for: "High-throughput local PagedAttention GPU server ($0.00)",
                billing_hint: "Free local ($0.00)",
                docs_url: "https://docs.vllm.ai",
                aliases: &["vllm-local"],
                default_model: None,
            },
            Self {
                id: "sglang",
                display_name: "SGLang (Local)",
                monogram: "SG",
                color_hex: "#22c55e",
                best_for: "RadixAttention prefix-cached local GPU serving ($0.00)",
                billing_hint: "Free local ($0.00)",
                docs_url: "https://docs.sglang.ai",
                aliases: &["sglang-local"],
                default_model: None,
            },
            Self {
                id: "lmstudio",
                display_name: "LM Studio (Local)",
                monogram: "LM",
                color_hex: "#4ade80",
                best_for: "Desktop GGUF/MLX local workstation inference ($0.00)",
                billing_hint: "Free local ($0.00)",
                docs_url: "https://lmstudio.ai",
                aliases: &["lm-studio", "mlx", "llama.cpp"],
                default_model: None,
            },
            Self {
                id: "apple-playground",
                display_name: "On-Device Playground",
                monogram: "AP",
                color_hex: "#a3e635",
                best_for: "Native macOS Apple Intelligence Foundation Models ($0.00)",
                billing_hint: "Free on-device",
                docs_url: "https://developer.apple.com/documentation/foundationmodels",
                aliases: &["apple", "apple-foundation", "foundation-models"],
                default_model: Some(("apple-foundation-local", "Apple Foundation Local")),
            },
        ]
    }
}

impl IRankingProviderAdapter for LocalRuntimeRankingProvider {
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
        RankingProviderTier::LocalCustom
    }
    fn wire_protocol(&self) -> RankingWireProtocol {
        RankingWireProtocol::LocalOpenAi
    }
    fn default_billing_kind(&self) -> BillingKind {
        BillingKind::LocalNoBill
    }
    fn is_local(&self) -> bool {
        true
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
        match self.default_model {
            Some((id, label)) => vec![RankingModelDescriptor {
                id: id.to_string(),
                display_name: label.to_string(),
                role: "Local Default".to_string(),
                summary: format!("{} on {}.", label, self.display_name),
                context_window_tokens: 65_536,
                default_billing_kind: BillingKind::LocalNoBill,
                aliases: vec![],
            }],
            None => vec![],
        }
    }
}
