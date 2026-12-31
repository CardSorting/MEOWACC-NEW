// [LAYER: DOMAIN]
//! Trae adaptive AI IDE harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "trae",
        display_name: "Trae",
        monogram: "TR",
        color_hex: "#e11d48",
        category: HarnessCategory::AiIde,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["anthropic", "openai", "deepseek", "gemini"],
        supports_byok: true,
        supports_local_models: false,
        config_path: ".trae/mcp.json",
        summary: "Adaptive AI IDE with Streamable HTTP MCP server integration across frontier and DeepSeek models.",
        aliases: &["trae-ide", "trae-ai"],
        match_priority: 92,
        client_signatures: &["trae", "trae-ide", "trae-ai", "trae.ai"],
        extension_ids: &["marscode.trae"],
        tool_fingerprints: &["view_files", "update_file", "run_command"],
        env_markers: &["TRAE_IDE", "TRAE_SESSION"],
    })
}
