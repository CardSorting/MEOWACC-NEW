// [LAYER: DOMAIN]
//! AWS Kiro spec-driven agentic IDE harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "kiro",
        display_name: "Kiro",
        monogram: "KR",
        color_hex: "#9333ea",
        category: HarnessCategory::AiIde,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::LabFirstByok,
        native_providers: &["amazon-bedrock", "anthropic"],
        supports_byok: false,
        supports_local_models: false,
        config_path: ".kiro/settings/mcp.json",
        summary: "Spec-driven agentic IDE synced via workspace `.kiro/settings/mcp.json`, routed via AWS Bedrock & Anthropic.",
        aliases: &["kiro-ide", "aws-kiro"],
        match_priority: 94,
        client_signatures: &["kiro", "aws-kiro", "kiro-ide", "kiro.dev"],
        extension_ids: &["kiro.kiro-agent"],
        tool_fingerprints: &["readCode", "strReplace", "executePwsh", "kiroPowers"],
        env_markers: &["KIRO_SESSION", "AWS_KIRO"],
    })
}
