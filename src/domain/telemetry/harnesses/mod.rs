// [LAYER: DOMAIN]
//! Canonical AI Coding Harness Factory for MEOW/ACC Ecosystem Telemetry.
//!
//! Mirrors `providers::RankingProviderFactory` (`IRankingHarnessAdapter` +
//! `RankingHarnessFactory` + granular family submodules) and embeds auto-identification
//! fingerprints (`client_signatures`, `extension_ids`, `tool_fingerprints`, `env_markers`,
//! `match_priority`) directly on every adapter so adding a harness to the Factory
//! automatically wires its auto-classifier, provider inference, MCP setup, and UI pages.

pub mod ai_ides;
pub mod classifier;
pub mod cli_agents;
pub mod cloud_custom;
pub mod factory;
pub mod ide_extensions;
pub mod native;
pub mod provider_classifier;

use serde::{Deserialize, Serialize};

pub use self::classifier::{
    classify_harness, extract_os_and_arch, extract_semver_from_token, HarnessCandidateMatch,
    HarnessClassification, HarnessClassificationSignals, HarnessClassificationSource,
};
pub use self::factory::{
    global_ranking_harness_factory, is_placeholder_harness, RankingHarnessFactory,
};
pub use self::provider_classifier::{
    classify_provider_and_model, infer_billing_kind, sanitize_api_host, ProviderClassification,
    ProviderClassificationSignals, ProviderClassificationSource,
};

/// Ecosystem category for grouping AI coding harnesses across `/harnesses` filters & charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HarnessCategory {
    #[default]
    NativeRuntime,
    CliAgent,
    AiIde,
    IdeExtension,
    CloudAgent,
    CustomMcp,
}

impl HarnessCategory {
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NativeRuntime => "native_runtime",
            Self::CliAgent => "cli_agent",
            Self::AiIde => "ai_ide",
            Self::IdeExtension => "ide_extension",
            Self::CloudAgent => "cloud_agent",
            Self::CustomMcp => "custom_mcp",
        }
    }

    #[inline]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::NativeRuntime => "Native Runtime",
            Self::CliAgent => "CLI Agent",
            Self::AiIde => "AI IDE",
            Self::IdeExtension => "IDE Extension",
            Self::CloudAgent => "Cloud Agent",
            Self::CustomMcp => "Custom MCP",
        }
    }
}

/// Telemetry transport protocol used by a harness to sync with MEOW/ACC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HarnessSyncTransport {
    NativeGlxbV3,
    #[default]
    McpStreamableHttp,
    McpStdioBridge,
}

impl HarnessSyncTransport {
    #[inline]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::NativeGlxbV3 => "Native GLXB v3",
            Self::McpStreamableHttp => "MCP Streamable HTTP",
            Self::McpStdioBridge => "MCP Stdio Bridge",
        }
    }
}

/// How a harness selects and connects to upstream AI inference providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HarnessProviderStrategy {
    /// Connects to 65+ direct APIs, subscription engines, routers, and local models.
    #[default]
    MultiProviderRouter,
    /// Defaults to a single flagship lab (e.g., Anthropic / OpenAI / Google) with enterprise cloud or BYOK options.
    LabFirstByok,
    /// Built primarily for user-supplied API keys (BYOK) and sovereign local runtimes (Ollama / vLLM / LM Studio).
    ByokAndLocal,
    /// Hosted cloud agent managing its own model routing pool.
    CloudManaged,
}

impl HarnessProviderStrategy {
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MultiProviderRouter => "multi_provider_router",
            Self::LabFirstByok => "lab_first_byok",
            Self::ByokAndLocal => "byok_and_local",
            Self::CloudManaged => "cloud_managed",
        }
    }

    #[inline]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::MultiProviderRouter => "Multi-Provider Router",
            Self::LabFirstByok => "Lab-First + BYOK",
            Self::ByokAndLocal => "BYOK + Local Sovereign",
            Self::CloudManaged => "Cloud Managed",
        }
    }
}

/// Static specification backing a single harness adapter, including all auto-classifier
/// fingerprints so the Factory is the single source of truth for harness identification.
#[derive(Debug, Clone, Copy)]
pub struct HarnessStaticSpec {
    pub id: &'static str,
    pub display_name: &'static str,
    pub monogram: &'static str,
    pub color_hex: &'static str,
    pub category: HarnessCategory,
    pub sync_transport: HarnessSyncTransport,
    pub provider_strategy: HarnessProviderStrategy,
    pub native_providers: &'static [&'static str],
    pub supports_byok: bool,
    pub supports_local_models: bool,
    pub config_path: &'static str,
    pub summary: &'static str,
    pub aliases: &'static [&'static str],
    /// Higher priority (0–100) wins when compound client strings contain multiple needles
    /// (e.g. `rooveterinaryinc.roo-cline` priority 96 beats `cline` 90 and `vscode` 20).
    pub match_priority: u8,
    /// Substring needles matched against MCP `clientInfo.{name,title,websiteUrl}`,
    /// `User-Agent`, `Sec-CH-UA`, `X-Title`, `Origin`, `Referer`, and `runtime_version`.
    pub client_signatures: &'static [&'static str],
    /// Exact VS Code / OpenVSX / JetBrains publisher extension IDs (`publisher.extension`).
    pub extension_ids: &'static [&'static str],
    /// Canonical structural tool names emitted by this harness (`dag.tool_summaries` / `tools_used`).
    pub tool_fingerprints: &'static [&'static str],
    /// Non-secret environment variable NAMES whose presence identifies this harness in the stdio bridge.
    pub env_markers: &'static [&'static str],
}

/// Generic spec-backed adapter reusable across all granular per-harness submodules.
#[derive(Debug, Clone, Copy)]
pub struct StaticHarnessAdapter {
    pub spec: HarnessStaticSpec,
}

impl StaticHarnessAdapter {
    #[inline]
    pub const fn new(spec: HarnessStaticSpec) -> Self {
        Self { spec }
    }
}

/// Public descriptor for a harness registered in `RankingHarnessFactory`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankingHarnessDescriptor {
    pub id: String,
    pub display_name: String,
    pub monogram: String,
    pub color_hex: String,
    pub category: String,
    pub category_slug: String,
    pub sync_transport: String,
    pub provider_strategy: String,
    pub provider_strategy_label: String,
    pub native_providers: Vec<String>,
    pub supports_byok: bool,
    pub supports_local_models: bool,
    pub config_path: String,
    pub summary: String,
    pub aliases: Vec<String>,
    pub match_priority: u8,
    pub client_signatures: Vec<String>,
    pub extension_ids: Vec<String>,
    pub tool_fingerprints: Vec<String>,
    pub env_markers: Vec<String>,
}

/// Resolved harness metadata returned for any observed or custom harness slug.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedHarness {
    pub id: String,
    pub display_name: String,
    pub monogram: String,
    pub color_hex: String,
    pub category: String,
    pub category_slug: String,
    pub sync_transport: String,
    pub provider_strategy: String,
    pub provider_strategy_label: String,
    pub native_providers: Vec<String>,
    pub supports_byok: bool,
    pub supports_local_models: bool,
    pub config_path: String,
    pub summary: String,
    pub is_registered: bool,
}

/// Formal adapter contract implemented by each granular harness module.
pub trait IRankingHarnessAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn aliases(&self) -> &'static [&'static str];
    fn default_provider(&self) -> Option<&'static str> {
        None
    }
    fn match_priority(&self) -> u8 {
        50
    }
    fn client_signatures(&self) -> &'static [&'static str] {
        &[]
    }
    fn extension_ids(&self) -> &'static [&'static str] {
        &[]
    }
    fn tool_fingerprints(&self) -> &'static [&'static str] {
        &[]
    }
    fn env_markers(&self) -> &'static [&'static str] {
        &[]
    }
    fn descriptor(&self) -> RankingHarnessDescriptor;
}

impl IRankingHarnessAdapter for StaticHarnessAdapter {
    fn id(&self) -> &'static str {
        self.spec.id
    }

    fn aliases(&self) -> &'static [&'static str] {
        self.spec.aliases
    }

    fn default_provider(&self) -> Option<&'static str> {
        self.spec.native_providers.first().copied()
    }

    fn match_priority(&self) -> u8 {
        self.spec.match_priority
    }

    fn client_signatures(&self) -> &'static [&'static str] {
        self.spec.client_signatures
    }

    fn extension_ids(&self) -> &'static [&'static str] {
        self.spec.extension_ids
    }

    fn tool_fingerprints(&self) -> &'static [&'static str] {
        self.spec.tool_fingerprints
    }

    fn env_markers(&self) -> &'static [&'static str] {
        self.spec.env_markers
    }

    fn descriptor(&self) -> RankingHarnessDescriptor {
        descriptor_from_spec(self.spec)
    }
}

/// Helper converting a `HarnessStaticSpec` into a `RankingHarnessDescriptor`.
pub fn descriptor_from_spec(spec: HarnessStaticSpec) -> RankingHarnessDescriptor {
    RankingHarnessDescriptor {
        id: spec.id.to_string(),
        display_name: spec.display_name.to_string(),
        monogram: spec.monogram.to_string(),
        color_hex: spec.color_hex.to_string(),
        category: spec.category.display_label().to_string(),
        category_slug: spec.category.as_str().to_string(),
        sync_transport: spec.sync_transport.display_label().to_string(),
        provider_strategy: spec.provider_strategy.as_str().to_string(),
        provider_strategy_label: spec.provider_strategy.display_label().to_string(),
        native_providers: spec
            .native_providers
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        supports_byok: spec.supports_byok,
        supports_local_models: spec.supports_local_models,
        config_path: spec.config_path.to_string(),
        summary: spec.summary.to_string(),
        aliases: spec.aliases.iter().map(|s| (*s).to_string()).collect(),
        match_priority: spec.match_priority,
        client_signatures: spec
            .client_signatures
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        extension_ids: spec
            .extension_ids
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        tool_fingerprints: spec
            .tool_fingerprints
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        env_markers: spec.env_markers.iter().map(|s| (*s).to_string()).collect(),
    }
}
