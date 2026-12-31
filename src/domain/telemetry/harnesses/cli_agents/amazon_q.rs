// [LAYER: DOMAIN]
//! Amazon Q Developer CLI harness adapter.

use crate::domain::telemetry::harnesses::types::{
    HarnessCategory, HarnessProviderStrategy, HarnessStaticSpec, HarnessSyncTransport,
    StaticHarnessAdapter,
};

pub const fn adapter() -> StaticHarnessAdapter {
    StaticHarnessAdapter::new(HarnessStaticSpec {
        id: "amazon-q",
        display_name: "Amazon Q CLI",
        monogram: "AQ",
        color_hex: "#ff9900",
        category: HarnessCategory::CliAgent,
        sync_transport: HarnessSyncTransport::McpStreamableHttp,
        provider_strategy: HarnessProviderStrategy::LabFirstByok,
        native_providers: &["amazon-bedrock", "anthropic"],
        supports_byok: false,
        supports_local_models: false,
        config_path: "~/.aws/amazonq/mcp.json",
        summary: "AWS terminal developer agent synced via `~/.aws/amazonq/mcp.json`, routed via Amazon Bedrock.",
        aliases: &["amazonq", "aws-q-developer", "q-cli", "q-developer"],
        match_priority: 94,
        client_signatures: &[
            "amazon-q",
            "amazonq",
            "aws-q-developer",
            "q-cli",
            "q_cli",
            "q-developer",
        ],
        extension_ids: &["amazonwebservices.amazon-q-vscode"],
        tool_fingerprints: &["fs_read", "fs_write", "execute_bash", "use_aws"],
        env_markers: &["AMAZON_Q_CLI", "Q_TERM", "Q_SET_PARENT"],
    })
}
