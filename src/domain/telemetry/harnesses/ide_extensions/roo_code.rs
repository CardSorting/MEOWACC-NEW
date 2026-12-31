// [LAYER: DOMAIN]
//! Roo Code multi-mode VS Code extension harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "roo-code",
        display_name: "Roo Code",
        monogram: "RC",
        color_hex: "#f43f5e",
        category: HarnessCategory::IdeExtension,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::ByokAndLocal,
        native_providers: &["openrouter", "anthropic", "openai", "deepseek", "ollama"],
        supports_byok: true,
        supports_local_models: true,
        config_path: ".roo/mcp.json",
        summary: "Multi-mode agentic VS Code extension synced via `.roo/mcp.json` with per-mode provider profiles.",
        aliases: &["roo", "roocode", "roo-cline", "roo_code"],
        match_priority: 96,
        client_signatures: &[
            "roo-code",
            "roo-cline",
            "roocode",
            "rooveterinaryinc",
            "roocode.com",
        ],
        extension_ids: &["rooveterinaryinc.roo-cline"],
        tool_fingerprints: &["switch_mode", "new_task", "apply_diff", "insert_content"],
        env_markers: &["ROO_CODE", "ROO_MODE"],
    })
}
