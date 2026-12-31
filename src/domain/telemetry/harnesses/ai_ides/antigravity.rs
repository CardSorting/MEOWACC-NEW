// [LAYER: DOMAIN]
//! Google DeepMind Antigravity IDE & CLI harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "antigravity",
        display_name: "Antigravity",
        monogram: "AG",
        color_hex: "#8b5cf6",
        category: HarnessCategory::AiIde,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::LabFirstByok,
        native_providers: &["gemini", "anthropic", "openai"],
        supports_byok: true,
        supports_local_models: false,
        config_path: "~/.gemini/antigravity/mcp_config.json",
        summary: "Google DeepMind agentic IDE & CLI synced natively via MCP Streamable HTTP across Gemini and frontier partner models.",
        aliases: &["antigravity-ide", "agy", "agy-cli", "google-antigravity"],
        match_priority: 97,
        client_signatures: &[
            "antigravity",
            "agy-cli",
            "agy/",
            "google-antigravity",
            "antigravity-ide",
        ],
        extension_ids: &["google.antigravity"],
        tool_fingerprints: &[
            "invoke_subagent",
            "run_workflow",
            "update_steps",
            "update_focus",
            "call_mcp_tool",
        ],
        env_markers: &["ANTIGRAVITY_AGENT", "AGY_SESSION_ID", "AGY_ACCOUNT"],
    })
}
