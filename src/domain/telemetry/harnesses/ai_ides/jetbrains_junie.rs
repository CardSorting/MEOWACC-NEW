// [LAYER: DOMAIN]
//! JetBrains Junie autonomous IDE coding agent adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "jetbrains-junie",
        display_name: "JetBrains Junie",
        monogram: "JB",
        color_hex: "#fe315d",
        category: HarnessCategory::AiIde,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::MultiProviderRouter,
        native_providers: &["anthropic", "openai", "gemini"],
        supports_byok: true,
        supports_local_models: false,
        config_path: "Settings -> Tools -> MCP Servers",
        summary: "JetBrains autonomous coding agent across IntelliJ, PyCharm, WebStorm, and RustRover synced via MCP.",
        aliases: &["junie", "jetbrains", "intellij", "pycharm", "webstorm", "rustrover"],
        match_priority: 91,
        client_signatures: &[
            "junie",
            "jetbrains",
            "intellij",
            "pycharm",
            "webstorm",
            "rustrover",
            "goland",
            "rider",
        ],
        extension_ids: &["org.jetbrains.junie", "com.intellij.ml.llm"],
        tool_fingerprints: &["get_file_structure", "open_file_in_editor", "run_configuration"],
        env_markers: &["JETBRAINS_IDE", "JUNIE_SESSION"],
    })
}
