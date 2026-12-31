// [LAYER: DOMAIN]
//! Canonical `RankingProviderFactory`: registers and resolves ALL 66 per-provider ranking
//! modules (matching `HEAV3NS-MICRO`'s `ProviderFactory` 1:1), normalizes provider & model
//! aliases, blocks placeholder fixtures, and exposes the authoritative provider/model catalog.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use crate::domain::telemetry::providers::anthropic::{
    AnthropicRankingProvider, ClaudeSubscriptionRankingProvider,
};
use crate::domain::telemetry::providers::coding_gateways::CodingGatewayRankingProvider;
use crate::domain::telemetry::providers::deepseek::{
    DeepSeekAnthropicRankingProvider, DeepSeekRankingProvider,
};
use crate::domain::telemetry::providers::frontier_labs::FrontierLabRankingProvider;
use crate::domain::telemetry::providers::gemini::GeminiRankingProvider;
use crate::domain::telemetry::providers::hubs::{
    CerebrasRankingProvider, CloudHubRankingProvider, FireworksRankingProvider,
    GroqRankingProvider, OpenRouterRankingProvider, TogetherRankingProvider,
};
use crate::domain::telemetry::providers::local::{
    CustomRankingProvider, LiteLlmRankingProvider, LocalRuntimeRankingProvider,
    OllamaRankingProvider,
};
use crate::domain::telemetry::providers::mistral::MistralRankingProvider;
use crate::domain::telemetry::providers::openai::{
    OpenAiCodexRankingProvider, OpenAiRankingProvider,
};
use crate::domain::telemetry::providers::qwen::QwenRankingProvider;
use crate::domain::telemetry::providers::types::is_placeholder_provider_or_model;
use crate::domain::telemetry::providers::types::{
    IRankingProviderAdapter, RankingProviderDescriptor, RankingProviderTier, ResolvedRankingModel,
};
use crate::domain::telemetry::providers::xai::XaiRankingProvider;

fn normalize_lookup_key(raw: &str) -> String {
    let trimmed = raw.trim();
    if !trimmed.contains('-') && !trimmed.contains('_') && !trimmed.contains('/') {
        let mut camel_kebab = String::with_capacity(trimmed.len() + 4);
        let mut prev_lower = false;
        for ch in trimmed.chars() {
            if ch.is_ascii_uppercase() && prev_lower {
                camel_kebab.push('-');
            }
            camel_kebab.push(ch.to_ascii_lowercase());
            prev_lower = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        }
        if camel_kebab != trimmed.to_ascii_lowercase() {
            return camel_kebab;
        }
    }
    trimmed.to_ascii_lowercase().replace('_', "-")
}

/// Factory managing all 66 ranking provider adapters and their model catalogs (1:1 with HEAV3NS-MICRO).
#[derive(Clone)]
pub struct RankingProviderFactory {
    adapters: HashMap<&'static str, Arc<dyn IRankingProviderAdapter>>,
    aliases: HashMap<String, &'static str>,
    order: Vec<&'static str>,
}

impl Default for RankingProviderFactory {
    fn default() -> Self {
        Self::new()
    }
}

impl RankingProviderFactory {
    /// Constructs a factory pre-populated with all 66 built-in ranking provider modules.
    pub fn new() -> Self {
        let mut factory = Self {
            adapters: HashMap::new(),
            aliases: HashMap::new(),
            order: Vec::new(),
        };
        factory.register(Arc::new(OpenAiRankingProvider::new()));
        factory.register(Arc::new(OpenAiCodexRankingProvider::new()));
        factory.register(Arc::new(AnthropicRankingProvider::new()));
        factory.register(Arc::new(ClaudeSubscriptionRankingProvider::new()));
        factory.register(Arc::new(GeminiRankingProvider::new()));
        factory.register(Arc::new(DeepSeekRankingProvider::new()));
        factory.register(Arc::new(DeepSeekAnthropicRankingProvider::new()));
        factory.register(Arc::new(XaiRankingProvider::new()));
        factory.register(Arc::new(MistralRankingProvider::new()));
        for qwen in QwenRankingProvider::all() {
            factory.register(Arc::new(*qwen));
        }
        for lab in FrontierLabRankingProvider::all() {
            factory.register(Arc::new(*lab));
        }
        factory.register(Arc::new(OpenRouterRankingProvider::new()));
        factory.register(Arc::new(GroqRankingProvider::new()));
        factory.register(Arc::new(CerebrasRankingProvider::new()));
        factory.register(Arc::new(TogetherRankingProvider::new()));
        factory.register(Arc::new(FireworksRankingProvider::new()));
        for gw in CodingGatewayRankingProvider::all() {
            factory.register(Arc::new(*gw));
        }
        for hub in CloudHubRankingProvider::all() {
            factory.register(Arc::new(*hub));
        }
        factory.register(Arc::new(OllamaRankingProvider::new()));
        for local_rt in LocalRuntimeRankingProvider::all() {
            factory.register(Arc::new(*local_rt));
        }
        factory.register(Arc::new(LiteLlmRankingProvider::new()));
        factory.register(Arc::new(CustomRankingProvider::new()));
        factory
    }

    /// Registers a provider adapter under its canonical ID and aliases.
    pub fn register(&mut self, adapter: Arc<dyn IRankingProviderAdapter>) {
        let id = adapter.id();
        if !self.adapters.contains_key(id) {
            self.order.push(id);
        }
        self.aliases.insert(id.to_ascii_lowercase(), id);
        self.aliases.insert(normalize_lookup_key(id), id);
        for alias in adapter.aliases() {
            self.aliases.insert(alias.to_ascii_lowercase(), id);
            self.aliases.insert(normalize_lookup_key(alias), id);
        }
        self.adapters.insert(id, adapter);
    }

    /// Normalizes a raw provider slug to its canonical factory ID when known, or preserves
    /// a sanitized lowercase slug for custom/unknown real providers.
    pub fn normalize_provider_id(&self, raw_provider: &str) -> String {
        let trimmed = raw_provider.trim();
        if trimmed.is_empty() {
            return "custom".to_string();
        }
        let lower = trimmed.to_ascii_lowercase();
        if let Some(canonical) = self.aliases.get(&lower) {
            return (*canonical).to_string();
        }
        let kebab = normalize_lookup_key(trimmed);
        if let Some(canonical) = self.aliases.get(&kebab) {
            return (*canonical).to_string();
        }
        lower
    }

    /// Resolves a provider adapter by normalized ID or alias, falling back to `"custom"`.
    pub fn create(&self, raw_provider: &str) -> Arc<dyn IRankingProviderAdapter> {
        let normalized = self.normalize_provider_id(raw_provider);
        self.adapters
            .get(normalized.as_str())
            .or_else(|| self.adapters.get("custom"))
            .expect("custom ranking provider must always be registered")
            .clone()
    }

    /// Returns whether `raw_provider` resolves to a built-in (non-custom) registered provider.
    pub fn is_registered(&self, raw_provider: &str) -> bool {
        let normalized = self.normalize_provider_id(raw_provider);
        normalized != "custom" && self.adapters.contains_key(normalized.as_str())
    }

    /// Fail-closed check blocking synthetic/placeholder providers and models.
    pub fn is_placeholder(&self, raw_provider: &str, raw_model: &str) -> bool {
        is_placeholder_provider_or_model(raw_provider, raw_model)
    }

    /// Resolves full canonical provider + model metadata for telemetry ingestion and ranking output.
    pub fn resolve_model(&self, raw_provider: &str, raw_model: &str) -> ResolvedRankingModel {
        let normalized_provider = self.normalize_provider_id(raw_provider);
        let adapter = self.create(&normalized_provider);
        let is_known_provider = self.adapters.contains_key(normalized_provider.as_str());
        let (model_desc, is_catalog_model) = adapter.describe_model(raw_model);

        let effective_provider_id = if is_known_provider {
            adapter.id().to_string()
        } else {
            normalized_provider.clone()
        };
        let effective_display_name = if is_known_provider {
            adapter.display_name().to_string()
        } else {
            crate::domain::telemetry::providers::types::humanize_model_slug(&effective_provider_id)
        };
        let effective_monogram = if is_known_provider {
            adapter.monogram().to_string()
        } else {
            effective_provider_id
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(2)
                .collect::<String>()
                .to_ascii_uppercase()
        };

        ResolvedRankingModel {
            provider_id: effective_provider_id,
            provider_display_name: effective_display_name,
            provider_monogram: if effective_monogram.is_empty() {
                "CU".to_string()
            } else {
                effective_monogram
            },
            provider_color: adapter.color_hex().to_string(),
            provider_tier: adapter.tier(),
            wire_protocol: adapter.wire_protocol(),
            is_local: adapter.is_local(),
            default_billing_kind: model_desc.default_billing_kind,
            model_id: model_desc.id,
            model_display_name: model_desc.display_name,
            model_role: model_desc.role,
            model_summary: model_desc.summary,
            context_window_tokens: model_desc.context_window_tokens,
            is_catalog_model,
        }
    }

    /// Lists all registered provider descriptors in canonical display order.
    pub fn catalog(&self) -> Vec<RankingProviderDescriptor> {
        self.order
            .iter()
            .filter_map(|id| self.adapters.get(id))
            .map(|adapter| adapter.descriptor())
            .collect()
    }

    /// Lists registered provider descriptors belonging to a specific workflow tier.
    pub fn catalog_for_tier(&self, tier: RankingProviderTier) -> Vec<RankingProviderDescriptor> {
        self.catalog()
            .into_iter()
            .filter(|desc| desc.tier == tier)
            .collect()
    }

    /// Returns total number of registered provider modules.
    pub fn registered_count(&self) -> usize {
        self.adapters.len()
    }

    /// Returns registered provider IDs in canonical display order.
    pub fn registered_ids(&self) -> Vec<&'static str> {
        self.order.clone()
    }
}

/// Process-wide immutable singleton factory for zero-allocation hot-path resolution.
pub fn global_ranking_provider_factory() -> &'static RankingProviderFactory {
    static FACTORY: OnceLock<RankingProviderFactory> = OnceLock::new();
    FACTORY.get_or_init(RankingProviderFactory::new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::telemetry::types::BillingKind;

    #[test]
    fn factory_registers_all_66_heav3ns_micro_providers_and_resolves_aliases() {
        let factory = RankingProviderFactory::new();
        assert_eq!(factory.registered_count(), 66);

        assert_eq!(factory.create("openai").id(), "openai");
        assert_eq!(factory.create("codex").id(), "openai-codex");
        assert_eq!(factory.create("claude").id(), "anthropic");
        assert_eq!(
            factory.create("claude-max").id(),
            "claude-subscription-directsdk-experimental"
        );
        assert_eq!(factory.create("google").id(), "gemini");
        assert_eq!(factory.create("deepseek-ai").id(), "deepseek");
        assert_eq!(factory.create("deepseek-claude").id(), "deepseek-anthropic");
        assert_eq!(factory.create("grok").id(), "xai");
        assert_eq!(factory.create("mistral-ai").id(), "mistral");
        assert_eq!(factory.create("dashscope").id(), "qwen");
        assert_eq!(factory.create("kimi").id(), "moonshot");
        assert_eq!(factory.create("zhipu").id(), "zai");
        assert_eq!(factory.create("open-router").id(), "openrouter");
        assert_eq!(factory.create("clinePass").id(), "cline-pass");
        assert_eq!(factory.create("siliconflowCN").id(), "siliconflow-CN");
        assert_eq!(factory.create("lmstudio").id(), "lmstudio");
        assert_eq!(factory.create("vllm").id(), "vllm");
        assert_eq!(factory.create("sglang").id(), "sglang");
        assert_eq!(factory.create("apple").id(), "apple-playground");
        assert_eq!(factory.create("ollama").id(), "ollama");
        assert_eq!(factory.create("litellm").id(), "litellm");
        assert_eq!(factory.create("some-private-lab").id(), "custom");
    }

    #[test]
    fn factory_resolves_heav3ns_models_and_preserves_custom_providers() {
        let factory = RankingProviderFactory::new();

        let sonnet = factory.resolve_model("claude", "claude-sonnet-5-5");
        assert_eq!(sonnet.provider_id, "anthropic");
        assert_eq!(sonnet.model_id, "claude-sonnet-5.5");
        assert_eq!(sonnet.model_display_name, "Claude 5.5 Sonnet");
        assert!(sonnet.is_catalog_model);
        assert_eq!(sonnet.provider_monogram, "CL");

        let codex = factory.resolve_model("openai-codex", "gpt-6-luna");
        assert_eq!(codex.provider_id, "openai-codex");
        assert_eq!(codex.provider_tier, RankingProviderTier::SubscriptionHub);
        assert_eq!(codex.default_billing_kind, BillingKind::Subscription);
        assert!(codex.is_catalog_model);

        let local = factory.resolve_model("ollama", "gemma4");
        assert!(local.is_local);
        assert_eq!(local.default_billing_kind, BillingKind::LocalNoBill);

        let kimi = factory.resolve_model("kimi", "kimi-k2.7-code");
        assert_eq!(kimi.provider_id, "moonshot");
        assert_eq!(kimi.provider_display_name, "Moonshot Kimi");
        assert_eq!(kimi.provider_monogram, "KM");
        assert!(kimi.is_catalog_model);

        // Unknown real provider preserves its slug instead of collapsing to "custom"
        let custom = factory.resolve_model("acme-ai", "acme-v1");
        assert_eq!(custom.provider_id, "acme-ai");
        assert_eq!(custom.provider_display_name, "Acme AI");
        assert_eq!(custom.provider_monogram, "AC");
        assert!(!custom.is_catalog_model);
    }

    #[test]
    fn factory_rejects_placeholders() {
        let factory = RankingProviderFactory::new();
        assert!(factory.is_placeholder("synthetic-lab", "token-mill-9x-loop"));
        assert!(factory.is_placeholder("scripted", "flight-test-1"));
        assert!(!factory.is_placeholder("openai", "gpt-6-luna"));
    }
}
