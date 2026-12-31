// [LAYER: DOMAIN]
//! Cognition Devin cloud autonomous software engineer adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "devin",
        display_name: "Devin",
        monogram: "DV",
        color_hex: "#00b894",
        category: HarnessCategory::CloudAgent,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::CloudManaged,
        native_providers: &["anthropic", "openai"],
        supports_byok: false,
        supports_local_models: false,
        config_path: "Devin MCP Marketplace",
        summary: "Cloud autonomous software engineer synced via Streamable HTTP MCP.",
        aliases: &["cognition-devin", "devin-ai"],
        match_priority: 93,
        client_signatures: &["devin", "cognition.ai", "cognition-devin", "devin.ai"],
        extension_ids: &[],
        tool_fingerprints: &["shell_exec", "browser_navigate", "planner_update"],
        env_markers: &["DEVIN_SESSION_ID", "COGNITION_DEVIN"],
    })
}
