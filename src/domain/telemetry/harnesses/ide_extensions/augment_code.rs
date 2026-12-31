// [LAYER: DOMAIN]
//! Augment Code context-engine coding agent harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "augment-code",
        display_name: "Augment Code",
        monogram: "AU",
        color_hex: "#0ea5e9",
        category: HarnessCategory::IdeExtension,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["anthropic", "openai"],
        supports_byok: false,
        supports_local_models: false,
        config_path: "Augment MCP Settings",
        summary: "Context-engine coding agent with remote Streamable HTTP MCP support across frontier labs.",
        aliases: &["augment", "augmentcode", "augment_code", "auggie"],
        match_priority: 93,
        client_signatures: &[
            "augmentcode",
            "augment-code",
            "augment.com",
            "auggie",
            "vscode-augment",
        ],
        extension_ids: &["augment.vscode-augment"],
        tool_fingerprints: &[
            "codebase-retrieval",
            "str-replace-editor",
            "launch-process",
            "save-file",
        ],
        env_markers: &["AUGMENT_SESSION", "AUGGIE_CLI"],
    })
}
