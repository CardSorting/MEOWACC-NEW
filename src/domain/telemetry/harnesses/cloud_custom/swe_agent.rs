// [LAYER: DOMAIN]
//! Princeton SWE-agent autonomous repository-repair harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "swe-agent",
        display_name: "SWE-agent",
        monogram: "SW",
        color_hex: "#f97316",
        category: HarnessCategory::CloudAgent,
        sync_transport: HarnessSyncTransport::McpStdioBridge,
        provider_strategy: HarnessProviderStrategy::ByokAndLocal,
        native_providers: &["anthropic", "openai", "openrouter", "litellm", "ollama"],
        supports_byok: true,
        supports_local_models: true,
        config_path: "sweagent_config.yaml",
        summary: "Autonomous issue-resolution & benchmark harness (mini-swe-agent / SWE-agent) syncing runs via MEOW/ACC MCP bridge.",
        aliases: &["sweagent", "mini-swe-agent", "swe_agent"],
        match_priority: 94,
        client_signatures: &["swe-agent", "sweagent", "mini-swe-agent", "swe-rex"],
        extension_ids: &[],
        tool_fingerprints: &["submit", "str_replace_editor", "edit_linting"],
        env_markers: &["SWE_AGENT_CONFIG", "SWE_REX_DEPLOYMENT"],
    })
}
