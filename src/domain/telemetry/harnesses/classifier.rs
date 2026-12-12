// [LAYER: DOMAIN]
//! Factory-Driven Multi-Signal AI Coding Harness Auto-Classifier (`HarnessClassifier`).
//!
//! Zero hardcoded duplicate signature tables: all `client_signatures`, `extension_ids`,
//! `tool_fingerprints`, `env_markers`, and `match_priority` weights are compiled directly
//! from `RankingHarnessFactory` adapters. Adding a harness to the Factory automatically
//! enables full 8-tier auto-classification across `/mcp` and `/api/telemetry/ingest`.
//!
//! Deterministic 8-tier priority cascade:
//! 1. Explicit non-generic `harness` argument (`confidence = 1.00`)
//! 2. Explicit `X-MEOWACC-Harness` / `X-Agent-Harness` / `X-Client-Harness` header (`confidence = 0.98`)
//! 3. Exact IDE Extension / Publisher ID (`extension_id`, `X-Extension-Id`, `clientInfo` publisher) (`confidence = 0.96`)
//! 4. Stateful MCP `initialize` `params.clientInfo.{name,title,websiteUrl,version}` & `capabilities` (`confidence = 0.95`)
//! 5. HTTP transport headers (`User-Agent`, `Sec-CH-UA`, `X-Title`, `X-OpenRouter-Title`, `Origin`/`Referer`) (`confidence = 0.88`)
//! 6. Non-secret environment variable marker (`X-MEOWACC-Env-Marker` from stdio bridge) (`confidence = 0.84`)
//! 7. Structural `runtime_version` & canonical tool-name fingerprints (`confidence = 0.78`)
//! 8. Clean fallback to `"custom-mcp"` (`confidence = 0.30`)

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::domain::telemetry::harnesses::factory::{
    global_ranking_harness_factory, is_placeholder_harness,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarnessClassificationSource {
    ExplicitArg,
    ExplicitHeader,
    ExtensionId,
    McpClientInfo,
    McpCapabilities,
    HttpUserAgent,
    HttpRefererOrigin,
    EnvMarker,
    RuntimeToolFingerprint,
    Fallback,
}

impl HarnessClassificationSource {
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExplicitArg => "explicit_arg",
            Self::ExplicitHeader => "explicit_header",
            Self::ExtensionId => "extension_id",
            Self::McpClientInfo => "mcp_client_info",
            Self::McpCapabilities => "mcp_capabilities",
            Self::HttpUserAgent => "http_user_agent",
            Self::HttpRefererOrigin => "http_referer_origin",
            Self::EnvMarker => "env_marker",
            Self::RuntimeToolFingerprint => "runtime_tool_fingerprint",
            Self::Fallback => "fallback",
        }
    }
}

/// Raw transport, handshake & structural signals collected from MCP or HTTP ingest.
#[derive(Debug, Clone, Default)]
pub struct HarnessClassificationSignals<'a> {
    pub explicit_arg: Option<&'a str>,
    pub explicit_header: Option<&'a str>,
    pub extension_id: Option<&'a str>,
    pub mcp_client_name: Option<&'a str>,
    pub mcp_client_title: Option<&'a str>,
    pub mcp_client_description: Option<&'a str>,
    pub mcp_client_website_url: Option<&'a str>,
    pub mcp_client_version: Option<&'a str>,
    pub mcp_capability_keys: &'a [&'a str],
    pub x_client_name: Option<&'a str>,
    pub user_agent: Option<&'a str>,
    pub sec_ch_ua: Option<&'a str>,
    pub sec_ch_ua_platform: Option<&'a str>,
    pub x_stainless_os: Option<&'a str>,
    pub x_stainless_arch: Option<&'a str>,
    pub origin_or_referer: Option<&'a str>,
    pub x_title: Option<&'a str>,
    pub env_marker: Option<&'a str>,
    pub runtime_version: Option<&'a str>,
    pub tool_names: &'a [&'a str],
}

/// Secondary / corroborating candidate matched during multi-signal inspection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarnessCandidateMatch {
    pub harness_id: String,
    pub source: HarnessClassificationSource,
    pub confidence: f64,
    pub matched_signal: String,
}

/// Structured result of automatic harness identification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarnessClassification {
    pub harness_id: String,
    pub harness_version: String,
    pub source: HarnessClassificationSource,
    pub confidence: f64,
    pub matched_signal: String,
    #[serde(default)]
    pub signals_evaluated: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence_chain: Vec<HarnessCandidateMatch>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secondary_candidates: Vec<HarnessCandidateMatch>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub os_family: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub arch: String,
}

/// Strictly enum-normalizes OS family & CPU architecture from User-Agent / Sec-CH-UA-Platform /
/// X-Stainless-OS / X-Stainless-Arch headers (Zero-PII: only canonical tokens emitted).
pub fn extract_os_and_arch(
    user_agent: Option<&str>,
    sec_ch_ua_platform: Option<&str>,
    x_stainless_os: Option<&str>,
    x_stainless_arch: Option<&str>,
) -> (String, String) {
    let os_hay = format!(
        "{} {} {}",
        x_stainless_os.unwrap_or(""),
        sec_ch_ua_platform.unwrap_or(""),
        user_agent.unwrap_or("")
    )
    .to_ascii_lowercase();
    let os = if os_hay.contains("macos") || os_hay.contains("darwin") || os_hay.contains("mac os") {
        "macos"
    } else if os_hay.contains("windows") || os_hay.contains("win32") || os_hay.contains("win64") {
        "windows"
    } else if os_hay.contains("linux") || os_hay.contains("ubuntu") || os_hay.contains("debian") {
        "linux"
    } else {
        ""
    };

    let arch_hay = format!(
        "{} {}",
        x_stainless_arch.unwrap_or(""),
        user_agent.unwrap_or("")
    )
    .to_ascii_lowercase();
    let arch = if arch_hay.contains("arm64") || arch_hay.contains("aarch64") {
        "arm64"
    } else if arch_hay.contains("x86_64") || arch_hay.contains("amd64") || arch_hay.contains("x64")
    {
        "x86_64"
    } else {
        ""
    };

    (os.to_string(), arch.to_string())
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
    "mcp-sdk",
    "modelcontextprotocol",
    "agent",
    "ai-agent",
    "llm",
    "node",
    "undici",
    "curl",
    "python-httpx",
    "python-requests",
    "reqwest",
];

fn is_generic_harness_token(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    GENERIC_HARNESS_TOKENS.contains(&lower.as_str())
}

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

/// Matches an exact or embedded IDE extension ID (`publisher.extension`) against Factory adapters.
fn match_extension_id(raw: &str) -> Option<&'static str> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() || is_placeholder_harness(&lower) {
        return None;
    }
    let factory = global_ranking_harness_factory();
    let mut best: Option<(&'static str, u8)> = None;
    for adapter in factory.adapters_by_priority() {
        for ext_id in adapter.extension_ids() {
            let ext_lower = ext_id.to_ascii_lowercase();
            if lower == ext_lower || lower.contains(&ext_lower) {
                let prio = adapter.match_priority();
                if best.is_none_or(|(_, bp)| prio > bp) {
                    best = Some((adapter.id(), prio));
                }
            }
        }
    }
    best.map(|(id, _)| id)
}

/// Matches a safe environment variable NAME (e.g. `CURSOR_TRACE_ID`, `CLAUDE_CODE`) against Factory adapters.
fn match_env_marker(raw: &str) -> Option<&'static str> {
    let upper = raw.trim().to_ascii_uppercase();
    if upper.is_empty() {
        return None;
    }
    let factory = global_ranking_harness_factory();
    for adapter in factory.adapters_by_priority() {
        for marker in adapter.env_markers() {
            if upper == *marker {
                return Some(adapter.id());
            }
        }
    }
    None
}

/// Matches any free-form transport string against Factory aliases & priority-ordered `client_signatures`.
fn match_factory_signature(raw: &str) -> Option<&'static str> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() || is_placeholder_harness(&lower) {
        return None;
    }
    let factory = global_ranking_harness_factory();

    // 1. Exact extension ID match first (highest specificity)
    if let Some(id) = match_extension_id(&lower) {
        return Some(id);
    }

    // 2. Exact canonical ID or registered alias
    if !is_generic_harness_token(&lower) {
        if let Some(canonical_static) = factory.resolve_registered_static_id(&lower) {
            if canonical_static != "custom-mcp" {
                return Some(canonical_static);
            }
        }
    }

    // 3. Priority-ordered adapter `client_signatures` substring scan
    for adapter in factory.adapters_by_priority() {
        if adapter.id() == "custom-mcp" {
            continue;
        }
        if adapter
            .client_signatures()
            .iter()
            .any(|needle| lower.contains(&needle.to_ascii_lowercase()))
        {
            return Some(adapter.id());
        }
    }
    None
}

/// Matches structural `tool_names` against Factory adapter `tool_fingerprints` (>= 2 canonical tool hits).
fn classify_from_tools(tool_names: &[&str]) -> Option<(&'static str, String, f64)> {
    if tool_names.is_empty() {
        return None;
    }
    let factory = global_ranking_harness_factory();
    let mut best: Option<(&'static str, usize, u8, Vec<&str>)> = None;
    for adapter in factory.adapters_by_priority() {
        let sig_tools = adapter.tool_fingerprints();
        if sig_tools.is_empty() {
            continue;
        }
        let matched: Vec<&str> = sig_tools
            .iter()
            .copied()
            .filter(|sig| tool_names.iter().any(|t| t.eq_ignore_ascii_case(sig)))
            .collect();
        if matched.len() >= 2 {
            let prio = adapter.match_priority();
            let replace = match &best {
                Some((_, best_cnt, best_prio, _)) => {
                    matched.len() > *best_cnt || (matched.len() == *best_cnt && prio > *best_prio)
                }
                None => true,
            };
            if replace {
                best = Some((adapter.id(), matched.len(), prio, matched));
            }
        }
    }
    best.map(|(id, count, _, matched)| {
        let conf = if count >= 3 { 0.84 } else { 0.76 };
        (id, format!("tools:{}", matched.join(",")), conf)
    })
}

/// Evaluates all signals and returns the highest-confidence deterministic classification
/// along with corroborating secondary candidates.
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
        .or_else(|| {
            signals
                .mcp_client_name
                .map(extract_semver_from_token)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_default();

    let (os_family, arch) = extract_os_and_arch(
        signals.user_agent,
        signals.sec_ch_ua_platform,
        signals.x_stainless_os,
        signals.x_stainless_arch,
    );
    let mut signals_evaluated: usize = 0;
    let mut candidates: Vec<(HarnessCandidateMatch, String)> = Vec::new();

    // Tier 1: Explicit non-generic harness argument
    if let Some(arg) = signals
        .explicit_arg
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        signals_evaluated += 1;
        if !is_generic_harness_token(arg) && !is_placeholder_harness(arg) {
            let norm = factory.normalize_harness_id(arg);
            candidates.push((
                HarnessCandidateMatch {
                    harness_id: norm,
                    source: HarnessClassificationSource::ExplicitArg,
                    confidence: 1.0,
                    matched_signal: format!("arg:{arg}"),
                },
                default_version.clone(),
            ));
        }
    }

    // Tier 2: Explicit X-MEOWACC-Harness / X-Agent-Harness header
    if let Some(hdr) = signals
        .explicit_header
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        signals_evaluated += 1;
        if !is_generic_harness_token(hdr) && !is_placeholder_harness(hdr) {
            let norm = factory.normalize_harness_id(hdr);
            candidates.push((
                HarnessCandidateMatch {
                    harness_id: norm,
                    source: HarnessClassificationSource::ExplicitHeader,
                    confidence: 0.98,
                    matched_signal: format!("header:{hdr}"),
                },
                default_version.clone(),
            ));
        }
    }

    // Tier 3: Exact IDE Extension / Publisher ID (`X-Extension-Id`, `extension_id` arg, or publisher inside `clientInfo.name`)
    for (field, raw_opt) in [
        ("extension_id", signals.extension_id),
        ("clientInfo.ext", signals.mcp_client_name),
    ] {
        if let Some(raw) = raw_opt.map(str::trim).filter(|s| !s.is_empty()) {
            if field == "extension_id" {
                signals_evaluated += 1;
            }
            if let Some(matched_id) = match_extension_id(raw) {
                let ver = if !default_version.is_empty() {
                    default_version.clone()
                } else {
                    extract_semver_from_token(raw)
                };
                candidates.push((
                    HarnessCandidateMatch {
                        harness_id: matched_id.to_string(),
                        source: HarnessClassificationSource::ExtensionId,
                        confidence: 0.96,
                        matched_signal: format!("{field}:{raw}"),
                    },
                    ver,
                ));
            }
        }
    }

    // Tier 4a: MCP `initialize` handshake `params.clientInfo.{name,title,description,websiteUrl}`
    for (field, raw_opt) in [
        ("clientInfo.name", signals.mcp_client_name),
        ("clientInfo.title", signals.mcp_client_title),
        ("clientInfo.description", signals.mcp_client_description),
        ("clientInfo.websiteUrl", signals.mcp_client_website_url),
        ("x-client-name", signals.x_client_name),
    ] {
        if let Some(raw) = raw_opt.map(str::trim).filter(|s| !s.is_empty()) {
            signals_evaluated += 1;
            if let Some(matched_id) = match_factory_signature(raw) {
                let ver = if !default_version.is_empty() {
                    default_version.clone()
                } else {
                    extract_semver_from_token(raw)
                };
                candidates.push((
                    HarnessCandidateMatch {
                        harness_id: matched_id.to_string(),
                        source: HarnessClassificationSource::McpClientInfo,
                        confidence: 0.95,
                        matched_signal: format!("{field}:{raw}"),
                    },
                    ver,
                ));
            } else if field == "clientInfo.name"
                && !is_generic_harness_token(raw)
                && !is_placeholder_harness(raw)
            {
                let norm = factory.normalize_harness_id(raw);
                if !norm.is_empty() && norm != "custom-mcp" {
                    candidates.push((
                        HarnessCandidateMatch {
                            harness_id: norm,
                            source: HarnessClassificationSource::McpClientInfo,
                            confidence: 0.90,
                            matched_signal: format!("clientInfo.custom:{raw}"),
                        },
                        default_version.clone(),
                    ));
                }
            }
        }
    }

    // Tier 4b: MCP `initialize` `params.capabilities.experimental` keys
    if !signals.mcp_capability_keys.is_empty() {
        signals_evaluated += 1;
        for cap_key in signals.mcp_capability_keys {
            if let Some(matched_id) = match_factory_signature(cap_key) {
                candidates.push((
                    HarnessCandidateMatch {
                        harness_id: matched_id.to_string(),
                        source: HarnessClassificationSource::McpCapabilities,
                        confidence: 0.91,
                        matched_signal: format!("capability:{cap_key}"),
                    },
                    default_version.clone(),
                ));
                break;
            }
        }
    }

    // Tier 5a: HTTP User-Agent & Sec-CH-UA (broad host adapters like vscode/copilot priority < 40
    // get scaled to 0.72 so specific extension/tool/env fingerprints always win!)
    for (field, raw_opt, base_conf) in [
        ("ua", signals.user_agent, 0.88),
        ("sec-ch-ua", signals.sec_ch_ua, 0.85),
    ] {
        if let Some(raw) = raw_opt.map(str::trim).filter(|s| !s.is_empty()) {
            signals_evaluated += 1;
            if let Some(matched_id) = match_factory_signature(raw) {
                let ver = if !default_version.is_empty() {
                    default_version.clone()
                } else {
                    extract_semver_from_token(raw)
                };
                let prio = factory.create(matched_id).match_priority();
                let conf = if prio < 40 { 0.72 } else { base_conf };
                candidates.push((
                    HarnessCandidateMatch {
                        harness_id: matched_id.to_string(),
                        source: HarnessClassificationSource::HttpUserAgent,
                        confidence: conf,
                        matched_signal: format!(
                            "{field}:{}",
                            raw.chars().take(48).collect::<String>()
                        ),
                    },
                    ver,
                ));
            }
        }
    }

    // Tier 5b: HTTP X-Title / X-OpenRouter-Title / Origin / Referer
    for (field, raw_opt) in [
        ("x-title", signals.x_title),
        ("origin/referer", signals.origin_or_referer),
    ] {
        if let Some(raw) = raw_opt.map(str::trim).filter(|s| !s.is_empty()) {
            signals_evaluated += 1;
            if let Some(matched_id) = match_factory_signature(raw) {
                candidates.push((
                    HarnessCandidateMatch {
                        harness_id: matched_id.to_string(),
                        source: HarnessClassificationSource::HttpRefererOrigin,
                        confidence: 0.83,
                        matched_signal: format!(
                            "{field}:{}",
                            raw.chars().take(48).collect::<String>()
                        ),
                    },
                    default_version.clone(),
                ));
            }
        }
    }

    // Tier 6: Non-secret environment variable marker from stdio bridge
    if let Some(marker) = signals.env_marker.map(str::trim).filter(|s| !s.is_empty()) {
        signals_evaluated += 1;
        if let Some(matched_id) = match_env_marker(marker) {
            candidates.push((
                HarnessCandidateMatch {
                    harness_id: matched_id.to_string(),
                    source: HarnessClassificationSource::EnvMarker,
                    confidence: 0.84,
                    matched_signal: format!("env:{marker}"),
                },
                default_version.clone(),
            ));
        }
    }

    // Tier 7: Structural runtimeVersion & canonical tool-name fingerprints
    if let Some(rt) = signals
        .runtime_version
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        signals_evaluated += 1;
        if let Some(matched_id) = match_factory_signature(rt) {
            candidates.push((
                HarnessCandidateMatch {
                    harness_id: matched_id.to_string(),
                    source: HarnessClassificationSource::RuntimeToolFingerprint,
                    confidence: 0.79,
                    matched_signal: format!("runtime:{rt}"),
                },
                default_version.clone(),
            ));
        }
    }
    if !signals.tool_names.is_empty() {
        signals_evaluated += 1;
        if let Some((matched_id, sig, conf)) = classify_from_tools(signals.tool_names) {
            candidates.push((
                HarnessCandidateMatch {
                    harness_id: matched_id.to_string(),
                    source: HarnessClassificationSource::RuntimeToolFingerprint,
                    confidence: conf,
                    matched_signal: sig,
                },
                default_version.clone(),
            ));
        }
    }

    if candidates.is_empty() {
        return HarnessClassification {
            harness_id: "custom-mcp".to_string(),
            harness_version: default_version,
            source: HarnessClassificationSource::Fallback,
            confidence: 0.30,
            matched_signal: "fallback:custom-mcp".to_string(),
            signals_evaluated,
            evidence_chain: Vec::new(),
            secondary_candidates: Vec::new(),
            os_family,
            arch,
        };
    }

    let evidence_chain: Vec<HarnessCandidateMatch> =
        candidates.iter().take(8).map(|(c, _)| c.clone()).collect();

    // Deduplicate per harness_id keeping highest confidence per harness, plus boost
    // confidence slightly (+0.02, capped at 0.99) when multiple independent signals corroborate!
    let mut corroboration_counts: HashMap<String, usize> = HashMap::new();
    for (cand, _) in &candidates {
        *corroboration_counts
            .entry(cand.harness_id.clone())
            .or_insert(0) += 1;
    }

    let mut best_per_harness: Vec<(HarnessCandidateMatch, String)> = Vec::new();
    for (mut cand, ver) in candidates {
        let count = *corroboration_counts.get(&cand.harness_id).unwrap_or(&1);
        if count > 1 && cand.confidence < 0.99 {
            cand.confidence = (cand.confidence + 0.02 * ((count - 1).min(3) as f64)).min(0.99);
        }
        if let Some(existing) = best_per_harness
            .iter_mut()
            .find(|(e, _)| e.harness_id == cand.harness_id)
        {
            if cand.confidence > existing.0.confidence {
                *existing = (cand, ver);
            } else if existing.1.is_empty() && !ver.is_empty() {
                existing.1 = ver;
            }
        } else {
            best_per_harness.push((cand, ver));
        }
    }

    best_per_harness.sort_by(|a, b| b.0.confidence.total_cmp(&a.0.confidence));
    let (winner, winner_ver) = best_per_harness.remove(0);
    let secondary_candidates: Vec<HarnessCandidateMatch> = best_per_harness
        .into_iter()
        .take(3)
        .map(|(c, _)| c)
        .collect();

    HarnessClassification {
        harness_id: winner.harness_id,
        harness_version: winner_ver,
        source: winner.source,
        confidence: (winner.confidence * 100.0).round() / 100.0,
        matched_signal: winner.matched_signal,
        signals_evaluated,
        evidence_chain,
        secondary_candidates,
        os_family,
        arch,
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

        // Roo Code beats Cline / VS Code via Extension ID + specificity priority
        let c2 = classify_harness(&HarnessClassificationSignals {
            mcp_client_name: Some("rooveterinaryinc.roo-cline"),
            ..Default::default()
        });
        assert_eq!(c2.harness_id, "roo-code");
        assert_eq!(c2.source, HarnessClassificationSource::ExtensionId);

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

        // New Factory Droid via websiteUrl & env marker corroboration
        let c8 = classify_harness(&HarnessClassificationSignals {
            mcp_client_website_url: Some("https://factory.ai/droid"),
            env_marker: Some("FACTORY_DROID"),
            ..Default::default()
        });
        assert_eq!(c8.harness_id, "factory-droid");
        assert!(c8.confidence >= 0.97);

        // Extension ID explicitly sent via X-Extension-Id header
        let c9 = classify_harness(&HarnessClassificationSignals {
            extension_id: Some("google.geminicodeassist"),
            user_agent: Some("Visual Studio Code/1.99.0"),
            ..Default::default()
        });
        assert_eq!(c9.harness_id, "gemini-code-assist");
        assert_eq!(c9.source, HarnessClassificationSource::ExtensionId);
        assert!(c9
            .secondary_candidates
            .iter()
            .any(|s| s.harness_id == "github-copilot"));

        // Safe env marker alone (e.g. stdio bridge inside Warp AI or Replit)
        let c10 = classify_harness(&HarnessClassificationSignals {
            env_marker: Some("WARP_IS_LOCAL_SHELL_SESSION"),
            ..Default::default()
        });
        assert_eq!(c10.harness_id, "warp-ai");
        assert_eq!(c10.source, HarnessClassificationSource::EnvMarker);

        // Experimental MCP capability key fingerprint
        let c11 = classify_harness(&HarnessClassificationSignals {
            mcp_capability_keys: &["cursor.composer"],
            ..Default::default()
        });
        assert_eq!(c11.harness_id, "cursor");
        assert_eq!(c11.source, HarnessClassificationSource::McpCapabilities);

        // Specific tool fingerprint beats broad VS Code host User-Agent + extracts OS/arch
        let c12 = classify_harness(&HarnessClassificationSignals {
            user_agent: Some("Visual Studio Code/1.99.0 (Macintosh; Darwin arm64)"),
            tool_names: &["switch_mode", "new_task", "apply_diff"],
            ..Default::default()
        });
        assert_eq!(c12.harness_id, "roo-code");
        assert_eq!(
            c12.source,
            HarnessClassificationSource::RuntimeToolFingerprint
        );
        assert_eq!(c12.os_family, "macos");
        assert_eq!(c12.arch, "arm64");
        assert!(c12.evidence_chain.len() >= 2);
        assert!(c12
            .secondary_candidates
            .iter()
            .any(|s| s.harness_id == "github-copilot"));
    }
}
