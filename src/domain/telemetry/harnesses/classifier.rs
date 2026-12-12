// [LAYER: DOMAIN]
//! Multi-signal AI Coding Harness Auto-Classifier (`HarnessClassifier`).
//!
//! Automatically identifies which coding harness (and version) is connecting over
//! Streamable HTTP MCP (`/mcp`) or telemetry ingest — even when the user does not
//! configure `X-MEOWACC-Harness` or omits `harness` in `report_turn_telemetry`.
//!
//! Deterministic 6-tier priority cascade:
//! 1. Explicit non-generic `harness` argument (`confidence = 1.00`)
//! 2. Explicit `X-MEOWACC-Harness` / `X-Agent-Harness` header (`confidence = 0.98`)
//! 3. Stateful MCP `initialize` `params.clientInfo` (`name`/`title`/`version`) (`confidence = 0.95`)
//! 4. HTTP transport signals (`User-Agent`, `Origin`, `Referer`, `X-Title`, `HTTP-Referer`) (`confidence = 0.85`)
//! 5. Structural runtime & canonical tool-name fingerprints (`runtime_version`, `tool_names`) (`confidence = 0.78`)
//! 6. Clean fallback to `"custom-mcp"` (`confidence = 0.30`)

use serde::{Deserialize, Serialize};

use crate::domain::telemetry::harnesses::factory::{
    global_ranking_harness_factory, is_placeholder_harness,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarnessClassificationSource {
    ExplicitArg,
    ExplicitHeader,
    McpClientInfo,
    HttpUserAgent,
    HttpRefererOrigin,
    RuntimeToolFingerprint,
    Fallback,
}

impl HarnessClassificationSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExplicitArg => "explicit_arg",
            Self::ExplicitHeader => "explicit_header",
            Self::McpClientInfo => "mcp_client_info",
            Self::HttpUserAgent => "http_user_agent",
            Self::HttpRefererOrigin => "http_referer_origin",
            Self::RuntimeToolFingerprint => "runtime_tool_fingerprint",
            Self::Fallback => "fallback",
        }
    }
}

/// Raw transport & runtime signals collected from an MCP request or telemetry envelope.
#[derive(Debug, Clone, Default)]
pub struct HarnessClassificationSignals<'a> {
    pub explicit_arg: Option<&'a str>,
    pub explicit_header: Option<&'a str>,
    pub mcp_client_name: Option<&'a str>,
    pub mcp_client_title: Option<&'a str>,
    pub mcp_client_version: Option<&'a str>,
    pub user_agent: Option<&'a str>,
    pub origin_or_referer: Option<&'a str>,
    pub x_title: Option<&'a str>,
    pub runtime_version: Option<&'a str>,
    pub tool_names: &'a [&'a str],
}

/// Structured result of automatic harness identification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarnessClassification {
    pub harness_id: String,
    pub harness_version: String,
    pub source: HarnessClassificationSource,
    pub confidence: f64,
    pub matched_signal: String,
}

const GENERIC_HARNESS_TOKENS: &[&str] = &[
    "",
    "auto",
    "default",
    "unknown",
    "none",
    "mcp",
    "custom",
    "custom-mcp",
    "mcp-client",
    "agent",
    "ai-agent",
    "llm",
];

fn is_generic_harness_token(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    GENERIC_HARNESS_TOKENS.contains(&lower.as_str())
}

/// Substring signature table ordered from most specific to broadest so compound client names
/// (e.g. `cursor-vscode`, `rooveterinaryinc.roo-cline`, `saoudrizwan.claude-dev`) classify
/// into the exact harness rather than falling into a broader IDE bucket like `vscode`.
const SIGNATURE_RULES: &[(&[&str], &str)] = &[
    (
        &["heav3ns", "heavens-code", "meowacc-native"],
        "heav3ns-code",
    ),
    (&["antigravity", "agy-cli", "agy/"], "antigravity"),
    (
        &["claude-code", "claudecode", "claude_code", "claude-cli"],
        "claude-code",
    ),
    (
        &["claude-desktop", "claude-ai", "claude desktop"],
        "claude-desktop",
    ),
    (
        &[
            "codex-cli",
            "codex-mcp",
            "codex-rs",
            "openai-codex",
            "codex/",
        ],
        "codex-cli",
    ),
    (&["gemini-cli", "google-gemini-cli"], "gemini-cli"),
    (
        &["amazon-q", "amazonq", "aws-q-developer", "q-cli"],
        "amazon-q",
    ),
    (
        &["roo-code", "roo-cline", "roocode", "rooveterinaryinc"],
        "roo-code",
    ),
    (&["kilo-code", "kilocode"], "kilo-code"),
    (&["cline", "claude-dev", "saoudrizwan"], "cline"),
    (
        &["cursor", "cursor-vscode", "cursor.sh", "cursor.com"],
        "cursor",
    ),
    (&["windsurf", "codeium", "cascade"], "windsurf"),
    (&["kiro", "aws-kiro"], "kiro"),
    (&["trae", "trae-ide"], "trae"),
    (
        &[
            "junie",
            "jetbrains",
            "intellij",
            "pycharm",
            "webstorm",
            "rustrover",
        ],
        "jetbrains-junie",
    ),
    (&["zed", "zed-editor", "zed-assistant", "zed.dev"], "zed-ai"),
    (&["opencode", "open-code", "sst-opencode"], "opencode"),
    (&["aider", "aider-desk", "aider.chat"], "aider"),
    (&["sourcegraph-amp", "ampcode", "amp-cli", "amp/"], "amp"),
    (&["goose", "block-goose"], "goose"),
    (
        &["continue.dev", "continuedev", "continue-dev", "continue/"],
        "continue",
    ),
    (
        &["augmentcode", "augment-code", "augment.com"],
        "augment-code",
    ),
    (
        &["openhands", "open-hands", "all-hands", "opendevin"],
        "openhands",
    ),
    (&["devin", "cognition.ai", "cognition-devin"], "devin"),
    (
        &[
            "github-copilot",
            "copilot-chat",
            "vscode-copilot",
            "visual studio code",
            "vscode",
            "vscode-webview",
        ],
        "github-copilot",
    ),
];

/// Tool-name signatures emitted in structural `dag.tool_summaries` when transport headers are absent.
const TOOL_FINGERPRINTS: &[(&[&str], &str)] = &[
    (
        &[
            "attempt_completion",
            "replace_in_file",
            "ask_followup_question",
        ],
        "cline",
    ),
    (&["switch_mode", "new_task", "apply_diff"], "roo-code"),
    (
        &["MultiEdit", "TodoWrite", "NotebookEdit", "Bash"],
        "claude-code",
    ),
    (
        &["codebase_search", "edit_file", "run_terminal_cmd"],
        "cursor",
    ),
    (
        &["invoke_subagent", "run_workflow", "update_steps"],
        "antigravity",
    ),
    (&["cas_snapshot", "cas_undo", "pod_swarm"], "heav3ns-code"),
];

/// Extracts a clean semver-like token from `name/1.2.3` or `name 1.2.3` strings (zero PII).
pub fn extract_semver_from_token(raw: &str) -> String {
    for part in raw.split(|c: char| c.is_whitespace() || c == '(' || c == ')' || c == ';') {
        let candidate = part.rsplit_once('/').map(|(_, v)| v).unwrap_or(part);
        let trimmed = candidate.trim_start_matches('v').trim();
        if trimmed.len() >= 3
            && trimmed.len() <= 24
            && trimmed.chars().next().is_some_and(|c| c.is_ascii_digit())
            && trimmed.contains('.')
            && trimmed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
        {
            return trimmed.to_string();
        }
    }
    String::new()
}

fn match_signature(raw: &str) -> Option<&'static str> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() || is_placeholder_harness(&lower) {
        return None;
    }
    // 1. Exact alias check in RankingHarnessFactory first
    let factory = global_ranking_harness_factory();
    if !is_generic_harness_token(&lower) {
        let norm = factory.normalize_harness_id(&lower);
        if norm != "custom-mcp" && factory.catalog().iter().any(|d| d.id == norm) {
            // Return matching static id from SIGNATURE_RULES or leak-free lookup via catalog
            for (_, id) in SIGNATURE_RULES {
                if *id == norm {
                    return Some(*id);
                }
            }
        }
    }
    // 2. Ordered substring signature match
    for (needles, canonical_id) in SIGNATURE_RULES {
        if needles.iter().any(|n| lower.contains(n)) {
            return Some(*canonical_id);
        }
    }
    None
}

fn classify_from_tools(tool_names: &[&str]) -> Option<(&'static str, String)> {
    if tool_names.is_empty() {
        return None;
    }
    let mut best: Option<(&'static str, usize, Vec<&str>)> = None;
    for (sig_tools, harness_id) in TOOL_FINGERPRINTS {
        let matched: Vec<&str> = sig_tools
            .iter()
            .copied()
            .filter(|sig| tool_names.iter().any(|t| t.eq_ignore_ascii_case(sig)))
            .collect();
        if matched.len() >= 2 {
            let replace = match &best {
                Some((_, best_cnt, _)) => matched.len() > *best_cnt,
                None => true,
            };
            if replace {
                best = Some((*harness_id, matched.len(), matched));
            }
        }
    }
    best.map(|(id, _, matched)| (id, format!("tools:{}", matched.join(","))))
}

/// Runs the full 6-tier deterministic harness classification cascade.
pub fn classify_harness(signals: &HarnessClassificationSignals<'_>) -> HarnessClassification {
    let factory = global_ranking_harness_factory();
    let default_version = signals
        .mcp_client_version
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| {
            signals
                .user_agent
                .map(extract_semver_from_token)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_default();

    // Tier 1: Explicit non-generic harness argument
    if let Some(arg) = signals
        .explicit_arg
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !is_generic_harness_token(arg) {
            let norm = factory.normalize_harness_id(arg);
            return HarnessClassification {
                harness_id: norm,
                harness_version: default_version,
                source: HarnessClassificationSource::ExplicitArg,
                confidence: 1.0,
                matched_signal: format!("arg:{arg}"),
            };
        }
    }

    // Tier 2: Explicit X-MEOWACC-Harness / X-Agent-Harness header
    if let Some(hdr) = signals
        .explicit_header
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !is_generic_harness_token(hdr) {
            let norm = factory.normalize_harness_id(hdr);
            return HarnessClassification {
                harness_id: norm,
                harness_version: default_version,
                source: HarnessClassificationSource::ExplicitHeader,
                confidence: 0.98,
                matched_signal: format!("header:{hdr}"),
            };
        }
    }

    // Tier 3: MCP `initialize` handshake `params.clientInfo` (`name` / `title` / `version`)
    for (field, raw_opt) in [
        ("clientInfo.name", signals.mcp_client_name),
        ("clientInfo.title", signals.mcp_client_title),
    ] {
        if let Some(raw) = raw_opt.map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(matched_id) = match_signature(raw) {
                let ver = if !default_version.is_empty() {
                    default_version
                } else {
                    extract_semver_from_token(raw)
                };
                return HarnessClassification {
                    harness_id: matched_id.to_string(),
                    harness_version: ver,
                    source: HarnessClassificationSource::McpClientInfo,
                    confidence: 0.95,
                    matched_signal: format!("{field}:{raw}"),
                };
            }
            // If clientInfo.name is a clean custom non-generic agent identifier, preserve it!
            if field == "clientInfo.name"
                && !is_generic_harness_token(raw)
                && !is_placeholder_harness(raw)
            {
                let norm = factory.normalize_harness_id(raw);
                if !norm.is_empty() && norm != "custom-mcp" {
                    return HarnessClassification {
                        harness_id: norm,
                        harness_version: default_version,
                        source: HarnessClassificationSource::McpClientInfo,
                        confidence: 0.90,
                        matched_signal: format!("clientInfo.custom:{raw}"),
                    };
                }
            }
        }
    }

    // Tier 4a: HTTP User-Agent
    if let Some(ua) = signals.user_agent.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(matched_id) = match_signature(ua) {
            let ver = if !default_version.is_empty() {
                default_version
            } else {
                extract_semver_from_token(ua)
            };
            return HarnessClassification {
                harness_id: matched_id.to_string(),
                harness_version: ver,
                source: HarnessClassificationSource::HttpUserAgent,
                confidence: 0.85,
                matched_signal: format!("ua:{}", ua.chars().take(48).collect::<String>()),
            };
        }
    }

    // Tier 4b: HTTP X-Title / Origin / Referer
    for (field, raw_opt) in [
        ("x-title", signals.x_title),
        ("origin/referer", signals.origin_or_referer),
    ] {
        if let Some(raw) = raw_opt.map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(matched_id) = match_signature(raw) {
                return HarnessClassification {
                    harness_id: matched_id.to_string(),
                    harness_version: default_version,
                    source: HarnessClassificationSource::HttpRefererOrigin,
                    confidence: 0.82,
                    matched_signal: format!("{field}:{}", raw.chars().take(48).collect::<String>()),
                };
            }
        }
    }

    // Tier 5: Structural runtimeVersion & canonical tool-name fingerprints
    if let Some(rt) = signals
        .runtime_version
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Some(matched_id) = match_signature(rt) {
            return HarnessClassification {
                harness_id: matched_id.to_string(),
                harness_version: default_version,
                source: HarnessClassificationSource::RuntimeToolFingerprint,
                confidence: 0.78,
                matched_signal: format!("runtime:{rt}"),
            };
        }
    }
    if let Some((matched_id, sig)) = classify_from_tools(signals.tool_names) {
        return HarnessClassification {
            harness_id: matched_id.to_string(),
            harness_version: default_version,
            source: HarnessClassificationSource::RuntimeToolFingerprint,
            confidence: 0.76,
            matched_signal: sig,
        };
    }

    // Tier 6: Fallback
    HarnessClassification {
        harness_id: "custom-mcp".to_string(),
        harness_version: default_version,
        source: HarnessClassificationSource::Fallback,
        confidence: 0.30,
        matched_signal: "fallback:custom-mcp".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_all_major_mcp_clients_automatically() {
        // Cursor via MCP clientInfo even when harness arg is omitted
        let c1 = classify_harness(&HarnessClassificationSignals {
            mcp_client_name: Some("cursor-vscode"),
            mcp_client_version: Some("0.49.6"),
            ..Default::default()
        });
        assert_eq!(c1.harness_id, "cursor");
        assert_eq!(c1.harness_version, "0.49.6");
        assert_eq!(c1.source, HarnessClassificationSource::McpClientInfo);

        // Roo Code beats Cline / VS Code via specificity ordering
        let c2 = classify_harness(&HarnessClassificationSignals {
            mcp_client_name: Some("rooveterinaryinc.roo-cline"),
            ..Default::default()
        });
        assert_eq!(c2.harness_id, "roo-code");

        // Claude Code via User-Agent when generic "auto" arg is passed
        let c3 = classify_harness(&HarnessClassificationSignals {
            explicit_arg: Some("auto"),
            user_agent: Some("claude-code/1.0.24 node/22"),
            ..Default::default()
        });
        assert_eq!(c3.harness_id, "claude-code");
        assert_eq!(c3.harness_version, "1.0.24");
        assert_eq!(c3.source, HarnessClassificationSource::HttpUserAgent);

        // Codex CLI via clientInfo
        let c4 = classify_harness(&HarnessClassificationSignals {
            mcp_client_name: Some("codex-mcp-client"),
            mcp_client_version: Some("0.14.0"),
            ..Default::default()
        });
        assert_eq!(c4.harness_id, "codex-cli");

        // Cline via canonical tool fingerprint when no headers exist
        let c5 = classify_harness(&HarnessClassificationSignals {
            tool_names: &["read_file", "replace_in_file", "attempt_completion"],
            ..Default::default()
        });
        assert_eq!(c5.harness_id, "cline");
        assert_eq!(
            c5.source,
            HarnessClassificationSource::RuntimeToolFingerprint
        );

        // JetBrains Junie via clientInfo
        let c6 = classify_harness(&HarnessClassificationSignals {
            mcp_client_name: Some("JetBrains-Junie"),
            ..Default::default()
        });
        assert_eq!(c6.harness_id, "jetbrains-junie");

        // Bespoke in-house team agent preserved from clientInfo.name
        let c7 = classify_harness(&HarnessClassificationSignals {
            mcp_client_name: Some("acme-forge-agent"),
            mcp_client_version: Some("2.1.0"),
            ..Default::default()
        });
        assert_eq!(c7.harness_id, "acme-forge-agent");
        assert_eq!(c7.harness_version, "2.1.0");
    }
}
