// [LAYER: DOMAIN]
//! Pure provider & model descriptor contracts and placeholder guards (leaf module — zero cycles).

use serde::{Deserialize, Serialize};

use crate::domain::telemetry::types::BillingKind;

const FORBIDDEN_PLACEHOLDER_PROVIDERS: &[&str] = &[
    "synthetic-lab",
    "scripted",
    "test",
    "mock",
    "demo",
    "placeholder",
];

const FORBIDDEN_PLACEHOLDER_MODEL_PREFIXES: &[&str] = &[
    "token-mill",
    "prefix-drifter",
    "flight-test-",
    "dummy-",
    "fake-",
];

pub fn is_placeholder_provider_or_model(provider: &str, model: &str) -> bool {
    let p = provider.trim().to_ascii_lowercase();
    let m = model.trim().to_ascii_lowercase();
    if FORBIDDEN_PLACEHOLDER_PROVIDERS.contains(&p.as_str()) {
        return true;
    }
    if m.is_empty() || m == "test" || m == "m" || m == "mock" {
        return true;
    }
    FORBIDDEN_PLACEHOLDER_MODEL_PREFIXES
        .iter()
        .any(|prefix| m.starts_with(prefix))
}

/// Workflow tier for grouping providers across rankings filters and directories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RankingProviderTier {
    #[default]
    Flagship,
    SubscriptionHub,
    FastRouter,
    LocalCustom,
}

impl RankingProviderTier {
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Flagship => "flagship",
            Self::SubscriptionHub => "subscription_hub",
            Self::FastRouter => "fast_router",
            Self::LocalCustom => "local_custom",
        }
    }

    #[inline]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Flagship => "Direct Model Labs",
            Self::SubscriptionHub => "Subscription Engines",
            Self::FastRouter => "Fast & Multi-Model Hubs",
            Self::LocalCustom => "Local & Self-Hosted",
        }
    }
}

/// Wire dialect spoken by a provider when executing `HEAV3NS-MICRO` coding turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RankingWireProtocol {
    OpenAiResponses,
    OpenAiCodex,
    #[default]
    OpenAiChat,
    AnthropicMessages,
    GeminiNative,
    LocalOpenAi,
    CustomOpenAi,
}

impl RankingWireProtocol {
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OpenAiResponses => "open_ai_responses",
            Self::OpenAiCodex => "open_ai_codex",
            Self::OpenAiChat => "open_ai_chat",
            Self::AnthropicMessages => "anthropic_messages",
            Self::GeminiNative => "gemini_native",
            Self::LocalOpenAi => "local_open_ai",
            Self::CustomOpenAi => "custom_open_ai",
        }
    }
}

/// Authoritative catalog metadata for a single model under a registered provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankingModelDescriptor {
    pub id: String,
    pub display_name: String,
    pub role: String,
    pub summary: String,
    pub context_window_tokens: u32,
    pub default_billing_kind: BillingKind,
    #[serde(default)]
    pub aliases: Vec<String>,
}

/// Public descriptor for a provider registered in `RankingProviderFactory`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankingProviderDescriptor {
    pub id: String,
    pub display_name: String,
    pub monogram: String,
    pub color_hex: String,
    pub tier: RankingProviderTier,
    pub wire_protocol: RankingWireProtocol,
    pub default_billing_kind: BillingKind,
    pub is_local: bool,
    pub best_for: String,
    pub billing_hint: String,
    pub docs_url: String,
    pub aliases: Vec<String>,
    pub models: Vec<RankingModelDescriptor>,
}

/// Resolved provider + model metadata returned by `RankingProviderFactory::resolve_model`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedRankingModel {
    pub provider_id: String,
    pub provider_display_name: String,
    pub provider_monogram: String,
    pub provider_color: String,
    pub provider_tier: RankingProviderTier,
    pub wire_protocol: RankingWireProtocol,
    pub is_local: bool,
    pub default_billing_kind: BillingKind,
    pub model_id: String,
    pub model_display_name: String,
    pub model_role: String,
    pub model_summary: String,
    pub context_window_tokens: u32,
    pub is_catalog_model: bool,
}

/// Uniform factory contract implemented by every ranking provider module (`DOMAIN`).
pub trait IRankingProviderAdapter: Send + Sync {
    /// Canonical lowercase provider identifier (e.g. `"openai"`, `"openai-codex"`, `"anthropic"`).
    fn id(&self) -> &'static str;

    /// Human-readable display name (e.g. `"OpenAI"`, `"OpenAI Codex"`, `"Anthropic Claude"`).
    fn display_name(&self) -> &'static str;

    /// 2-character brand monogram for high-density tables and charts.
    fn monogram(&self) -> &'static str;

    /// Deterministic hex color for market share bars and cross-route identity.
    fn color_hex(&self) -> &'static str;

    /// Provider workflow tier.
    fn tier(&self) -> RankingProviderTier;

    /// Primary wire dialect used for agent turns.
    fn wire_protocol(&self) -> RankingWireProtocol;

    /// Default billing classification when a receipt does not specify one explicitly.
    fn default_billing_kind(&self) -> BillingKind;

    /// Whether inference runs locally on user-owned hardware.
    fn is_local(&self) -> bool {
        false
    }

    /// Concise scannable strength for directory cards.
    fn best_for(&self) -> &'static str;

    /// Plain-English billing cue (`"Pay-per-token"`, `"Subscription"`, `"Free local"`, etc.).
    fn billing_hint(&self) -> &'static str;

    /// Official documentation or API key URL.
    fn docs_url(&self) -> &'static str;

    /// Known provider ID aliases normalized to `self.id()` (lowercase).
    fn aliases(&self) -> &'static [&'static str] {
        &[]
    }

    /// Built-in curated coding/agent models associated with this provider.
    fn models(&self) -> Vec<RankingModelDescriptor>;

    /// Normalizes a raw model slug (trimming whitespace and matching registered aliases).
    fn normalize_model_id(&self, raw_model: &str) -> String {
        let trimmed = raw_model.trim();
        let lower = trimmed.to_ascii_lowercase();
        for model in self.models() {
            if model.id.eq_ignore_ascii_case(&lower)
                || model
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(&lower))
            {
                return model.id;
            }
        }
        trimmed.to_string()
    }

    /// Resolves a model descriptor (synthesizing a clean custom entry when not in the built-in list).
    fn describe_model(&self, model_id: &str) -> (RankingModelDescriptor, bool) {
        let normalized = self.normalize_model_id(model_id);
        if let Some(found) = self
            .models()
            .into_iter()
            .find(|m| m.id.eq_ignore_ascii_case(&normalized))
        {
            return (found, true);
        }
        (
            RankingModelDescriptor {
                id: normalized.clone(),
                display_name: humanize_model_slug(&normalized),
                role: if self.is_local() {
                    "Local Model".to_string()
                } else {
                    "Observed Model".to_string()
                },
                summary: format!(
                    "Measured directly from HEAV3NS-MICRO turns routed through {}.",
                    self.display_name()
                ),
                context_window_tokens: 128_000,
                default_billing_kind: self.default_billing_kind(),
                aliases: Vec::new(),
            },
            false,
        )
    }

    /// Exports the full public provider descriptor.
    fn descriptor(&self) -> RankingProviderDescriptor {
        RankingProviderDescriptor {
            id: self.id().to_string(),
            display_name: self.display_name().to_string(),
            monogram: self.monogram().to_string(),
            color_hex: self.color_hex().to_string(),
            tier: self.tier(),
            wire_protocol: self.wire_protocol(),
            default_billing_kind: self.default_billing_kind(),
            is_local: self.is_local(),
            best_for: self.best_for().to_string(),
            billing_hint: self.billing_hint().to_string(),
            docs_url: self.docs_url().to_string(),
            aliases: self.aliases().iter().map(|s| (*s).to_string()).collect(),
            models: self.models(),
        }
    }
}

/// Converts a raw slug like `"gpt-6-luna-pro"` into `"GPT-6 Luna Pro"` for custom models.
pub fn humanize_model_slug(slug: &str) -> String {
    let trimmed = slug.trim();
    if trimmed.is_empty() {
        return "Unknown Model".to_string();
    }
    trimmed
        .split(['-', '_', '/'])
        .filter(|part| !part.is_empty())
        .map(|part| match part.to_ascii_lowercase().as_str() {
            "gpt" => "GPT".to_string(),
            "o3" | "o4" => part.to_ascii_lowercase(),
            "ai" | "xl" | "pro" | "mini" | "max" if part.len() <= 2 => part.to_ascii_uppercase(),
            _ => {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => {
                        let mut out = first.to_uppercase().to_string();
                        out.push_str(chars.as_str());
                        out
                    }
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
