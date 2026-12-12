// [LAYER: DOMAIN]
//! Canonical AI Coding Harness Factory for MEOW/ACC Ecosystem Telemetry.
//!
//! Mirrors `providers::RankingProviderFactory` (`IRankingHarnessAdapter` +
//! `RankingHarnessFactory` + per-family modules) so native `HEAV3NS-CODE` and every
//! external coding harness synced via MEOW/ACC's Streamable HTTP MCP server (`/mcp`)
//! share one authoritative registry, alias map, and placeholder firewall.

pub mod ai_ides;
pub mod cli_agents;
pub mod cloud_custom;
pub mod factory;
pub mod ide_extensions;
pub mod native;

use serde::{Deserialize, Serialize};

pub use self::factory::{
    global_ranking_harness_factory, is_placeholder_harness, RankingHarnessFactory,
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

/// Static specification backing a family adapter.
#[derive(Debug, Clone, Copy)]
pub struct HarnessStaticSpec {
    pub id: &'static str,
    pub display_name: &'static str,
    pub monogram: &'static str,
    pub color_hex: &'static str,
    pub category: HarnessCategory,
    pub sync_transport: HarnessSyncTransport,
    pub config_path: &'static str,
    pub summary: &'static str,
    pub aliases: &'static [&'static str],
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
    pub config_path: String,
    pub summary: String,
    pub aliases: Vec<String>,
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
    pub config_path: String,
    pub summary: String,
    pub is_registered: bool,
}

/// Formal adapter contract implemented by each harness family module.
pub trait IRankingHarnessAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn aliases(&self) -> &'static [&'static str];
    fn descriptor(&self) -> RankingHarnessDescriptor;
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
        config_path: spec.config_path.to_string(),
        summary: spec.summary.to_string(),
        aliases: spec.aliases.iter().map(|s| (*s).to_string()).collect(),
    }
}
