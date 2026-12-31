// [LAYER: DOMAIN]
//! Multi-signal Upstream Provider & Model Auto-Classifier (`provider_classifier`).
//!
//! Identifies the EXACT inference provider exchange (e.g. `openrouter` vs `amazon-bedrock`
//! vs `google-vertex` vs `anthropic` vs `ollama`) and canonical model slug even when
//! cross-hosted models like `claude-sonnet-4.5` or `deepseek-r1` are routed through
//! gateways, enterprise clouds, or local sovereign runtimes.
//!
//! Strict Zero-PII guarantee: any `api_host` / `provider_base_url` is stripped to a
//! bare lowercase hostname (plus port ONLY for `localhost` / `127.0.0.1` / `[::1]`)
//! — URL userinfo, paths, query strings, and tokens are discarded before inspection.

use serde::{Deserialize, Serialize};

use crate::domain::telemetry::harnesses::factory::{
    global_ranking_harness_factory, RankingHarnessFactory,
};
use crate::domain::telemetry::market::canonical_model_slug;
use crate::domain::telemetry::providers::factory::global_ranking_provider_factory;
use crate::domain::telemetry::types::BillingKind;

impl RankingHarnessFactory {
    /// Infers the most accurate upstream inference provider slug when an external MCP
    /// harness omits `provider` or supplies a generic placeholder like `"auto"`/`"default"`.
    pub fn infer_provider_for_harness_and_model(
        &self,
        raw_harness: &str,
        raw_provider: Option<&str>,
        raw_model: &str,
    ) -> String {
        classify_provider_and_model(&ProviderClassificationSignals {
            harness_id: raw_harness,
            explicit_provider: raw_provider,
            api_host: None,
            provider_header_hint: None,
            raw_model,
        })
        .provider_id
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderClassificationSource {
    ExplicitProvider,
    ApiHostEndpoint,
    ProviderHeaderHint,
    ModelWireFormat,
    ModelVendorPrefix,
    ModelFamilyHeuristic,
    HarnessDefaultProvider,
}

impl ProviderClassificationSource {
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExplicitProvider => "explicit_provider",
            Self::ApiHostEndpoint => "api_host_endpoint",
            Self::ProviderHeaderHint => "provider_header_hint",
            Self::ModelWireFormat => "model_wire_format",
            Self::ModelVendorPrefix => "model_vendor_prefix",
            Self::ModelFamilyHeuristic => "model_family_heuristic",
            Self::HarnessDefaultProvider => "harness_default_provider",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ProviderClassificationSignals<'a> {
    pub harness_id: &'a str,
    pub explicit_provider: Option<&'a str>,
    /// Optional raw API host or base URL (sanitized immediately to hostname-only, zero PII).
    pub api_host: Option<&'a str>,
    /// Optional upstream cloud/gateway header hint (`openrouter`, `amazon-bedrock`, `google-vertex`, `azure`, `cloudflare`, `vercel`).
    pub provider_header_hint: Option<&'a str>,
    pub raw_model: &'a str,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderClassification {
    pub provider_id: String,
    pub model_slug: String,
    pub source: ProviderClassificationSource,
    pub confidence: f64,
    pub matched_signal: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sanitized_api_host: String,
    #[serde(default)]
    pub inferred_billing_kind: BillingKind,
}

/// Infers honest billing mode when an external MCP client leaves `billing_kind` as `unknown`.
/// Strictly preserves Codewhale Honest Billing (never fabricates USD costs).
pub fn infer_billing_kind(
    provider_id: &str,
    explicit_billing: BillingKind,
    estimated_usd: Option<f64>,
) -> BillingKind {
    if explicit_billing != BillingKind::Unknown {
        return explicit_billing;
    }
    if estimated_usd.is_some_and(|v| v.is_finite() && v >= 0.0) {
        return BillingKind::Metered;
    }
    match provider_id.trim().to_ascii_lowercase().as_str() {
        "ollama" | "lmstudio" | "vllm" | "llamacpp" | "sglang" | "mlx" | "local" => {
            BillingKind::LocalNoBill
        }
        "openai-codex" | "claude-subscription" => BillingKind::Subscription,
        _ => BillingKind::Unknown,
    }
}

const GENERIC_PROVIDER_TOKENS: &[&str] = &[
    "", "auto", "default", "unknown", "none", "provider", "custom",
];

fn is_generic_provider_token(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    GENERIC_PROVIDER_TOKENS.contains(&lower.as_str())
}

/// Strictly strips any URL scheme, userinfo (`user:pass@`), path, query, or fragment
/// down to a bare lowercase hostname (keeping `:port` ONLY for loopback runtimes like
/// `localhost:11434`, `127.0.0.1:1234`, `localhost:8000`). Returns `None` if invalid.
pub fn sanitize_api_host(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 256 {
        return None;
    }
    let without_scheme = trimmed
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(trimmed);
    // Drop path / query / fragment first
    let authority = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    if authority.is_empty() {
        return None;
    }
    // Strip any credentials (`user:pass@host`) so secrets can never leak
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(authority)
        .trim()
        .to_ascii_lowercase();
    if host_port.is_empty() || host_port.len() > 128 {
        return None;
    }

    // Separate host and optional port (handling IPv6 `[::1]:11434`)
    let (host, port_opt) = if let Some(rest) = host_port.strip_prefix('[') {
        let (addr, after) = rest.split_once(']')?;
        let port = after.strip_prefix(':');
        (addr, port)
    } else if let Some((h, p)) = host_port.rsplit_once(':') {
        if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) {
            (h, Some(p))
        } else {
            (host_port.as_str(), None)
        }
    } else {
        (host_port.as_str(), None)
    };

    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':'))
    {
        return None;
    }

    let is_loopback = matches!(host, "localhost" | "127.0.0.1" | "::1" | "0.0.0.0");
    if is_loopback {
        if let Some(port) = port_opt {
            return Some(format!("{host}:{port}"));
        }
    }
    Some(host.to_string())
}

/// Maps a Zero-PII sanitized API host (`openrouter.ai`, `bedrock-runtime.us-east-1.amazonaws.com`,
/// `localhost:11434`, etc.) to its canonical `RankingProviderFactory` exchange slug.
fn classify_from_api_host(host: &str) -> Option<&'static str> {
    // 1. Loopback sovereign local runtimes by standard port
    if let Some((_, port)) = host.rsplit_once(':') {
        if host.starts_with("localhost:")
            || host.starts_with("127.0.0.1:")
            || host.starts_with("::1:")
            || host.starts_with("0.0.0.0:")
        {
            return match port {
                "11434" => Some("ollama"),
                "1234" => Some("lmstudio"),
                "8000" => Some("vllm"),
                "8080" | "8081" => Some("llamacpp"),
                "4000" => Some("litellm"),
                "30000" => Some("sglang"),
                _ => None,
            };
        }
    }

    // 2. Enterprise cloud & gateway suffix/exact matches
    if host == "openrouter.ai" || host.ends_with(".openrouter.ai") {
        return Some("openrouter");
    }
    if host.ends_with(".amazonaws.com") && host.contains("bedrock") {
        return Some("amazon-bedrock");
    }
    if host.ends_with(".aiplatform.googleapis.com") || host == "aiplatform.googleapis.com" {
        return Some("google-vertex");
    }
    if host == "generativelanguage.googleapis.com" {
        return Some("gemini");
    }
    if host.ends_with(".openai.azure.com")
        || host.ends_with(".services.ai.azure.com")
        || host.ends_with(".models.ai.azure.com")
    {
        return Some("azure");
    }
    if host == "api.anthropic.com" || host.ends_with(".anthropic.com") {
        return Some("anthropic");
    }
    if host == "chatgpt.com" || host == "api.chatgpt.com" {
        return Some("openai-codex");
    }
    if host == "api.openai.com" || host.ends_with(".openai.com") {
        return Some("openai");
    }
    if host == "api.deepseek.com" || host.ends_with(".deepseek.com") {
        return Some("deepseek");
    }
    if host == "api.x.ai" || host.ends_with(".x.ai") {
        return Some("xai");
    }
    if host == "api.mistral.ai" || host == "codestral.mistral.ai" || host.ends_with(".mistral.ai") {
        return Some("mistral");
    }
    if host == "api.groq.com" || host.ends_with(".groq.com") {
        return Some("groq");
    }
    if host == "api.fireworks.ai" || host.ends_with(".fireworks.ai") {
        return Some("fireworks");
    }
    if host == "api.together.xyz" || host.ends_with(".together.xyz") {
        return Some("together");
    }
    if host == "api.cerebras.ai" || host.ends_with(".cerebras.ai") {
        return Some("cerebras");
    }
    if host == "api.sambanova.ai" || host.ends_with(".sambanova.ai") {
        return Some("sambanova");
    }
    if host == "api.perplexity.ai" || host.ends_with(".perplexity.ai") {
        return Some("perplexity");
    }
    if host == "api.cohere.com" || host == "api.cohere.ai" || host.ends_with(".cohere.com") {
        return Some("cohere");
    }
    if host == "api.moonshot.cn" || host == "api.moonshot.ai" || host.ends_with(".moonshot.cn") {
        return Some("moonshot");
    }
    if host == "open.bigmodel.cn" || host == "api.z.ai" || host.ends_with(".bigmodel.cn") {
        return Some("zhipu");
    }
    if host == "dashscope.aliyuncs.com" || host == "dashscope-intl.aliyuncs.com" {
        return Some("qwen");
    }
    if host == "api.minimax.chat" || host == "api.minimaxi.chat" || host.ends_with(".minimax.io") {
        return Some("minimax");
    }
    if host == "api.deepinfra.com" || host.ends_with(".deepinfra.com") {
        return Some("deepinfra");
    }
    if host == "api.hyperbolic.xyz" || host.ends_with(".hyperbolic.xyz") {
        return Some("hyperbolic");
    }
    if host == "api.novita.ai" || host.ends_with(".novita.ai") {
        return Some("novita");
    }
    if host == "api.siliconflow.cn" || host == "api.siliconflow.com" {
        return Some("siliconflow");
    }
    if host == "api.nebius.ai" || host == "api.studio.nebius.ai" || host.ends_with(".nebius.ai") {
        return Some("nebius");
    }
    if host == "inference.baseten.co" || host.ends_with(".baseten.co") {
        return Some("baseten");
    }
    if host == "api.replicate.com" {
        return Some("replicate");
    }
    if host == "router.huggingface.co" || host == "api-inference.huggingface.co" {
        return Some("huggingface");
    }
    if host == "gateway.ai.cloudflare.com" || host.ends_with(".ai.cloudflare.com") {
        return Some("cloudflare");
    }
    if host == "ai-gateway.vercel.sh" || host.ends_with(".vercel.sh") {
        return Some("vercel");
    }
    if host == "api.inceptionlabs.ai" {
        return Some("inception");
    }
    if host == "models.inference.ai.azure.com" || host == "models.github.ai" {
        return Some("github-models");
    }
    None
}

/// Detects cloud/router wire-format model ID conventions (Bedrock, Vertex, Fireworks, OpenRouter, Ollama).
fn classify_from_model_wire_format(model_lower: &str) -> Option<(&'static str, &'static str)> {
    // AWS Bedrock cross-region / ARN model IDs:
    // e.g. `us.anthropic.claude-3-7-sonnet-20250219-v1:0`, `anthropic.claude-sonnet-4-v1:0`, `amazon.nova-pro-v1:0`
    if model_lower.starts_with("us.anthropic.")
        || model_lower.starts_with("eu.anthropic.")
        || model_lower.starts_with("apac.anthropic.")
        || model_lower.starts_with("global.anthropic.")
        || model_lower.starts_with("us.amazon.")
        || model_lower.starts_with("us.meta.")
        || model_lower.starts_with("anthropic.claude-")
        || model_lower.starts_with("amazon.nova-")
        || model_lower.ends_with("-v1:0")
        || model_lower.ends_with("-v2:0")
    {
        return Some(("amazon-bedrock", "wire:bedrock_model_id"));
    }

    // Google Cloud Vertex AI:
    // e.g. `claude-sonnet-4@20250514`, `publishers/anthropic/models/claude-sonnet-4`
    if model_lower.starts_with("publishers/")
        || (model_lower.contains('@')
            && model_lower.rsplit_once('@').is_some_and(|(_, tail)| {
                tail.len() >= 6 && tail.bytes().all(|b| b.is_ascii_digit())
            }))
    {
        return Some(("google-vertex", "wire:vertex_model_version"));
    }

    // Fireworks AI: `accounts/fireworks/models/deepseek-v3`
    if model_lower.starts_with("accounts/fireworks/models/") {
        return Some(("fireworks", "wire:fireworks_account_model"));
    }

    // OpenRouter routing modifiers: `:free`, `:nitro`, `:floor`, `:thinking`, `:extended`, `:exacto`
    for suffix in [
        ":free",
        ":nitro",
        ":floor",
        ":thinking",
        ":extended",
        ":exacto",
    ] {
        if model_lower.ends_with(suffix) {
            return Some(("openrouter", "wire:openrouter_route_tag"));
        }
    }

    // Ollama local quantization / parameter tags (`qwen3:32b`, `deepseek-r1:70b`, `llama3.3:latest`)
    if let Some((base, tag)) = model_lower.rsplit_once(':') {
        if !base.contains('/')
            && !base.is_empty()
            && (tag == "latest"
                || tag.ends_with('b')
                || tag.contains("q4")
                || tag.contains("q8")
                || tag.contains("fp16"))
        {
            return Some(("ollama", "wire:ollama_local_tag"));
        }
    }

    None
}

/// Runs the 6-tier deterministic provider & model auto-classifier.
pub fn classify_provider_and_model(
    signals: &ProviderClassificationSignals<'_>,
) -> ProviderClassification {
    let provider_factory = global_ranking_provider_factory();
    let harness_factory = global_ranking_harness_factory();
    let harness_id = harness_factory.normalize_harness_id(signals.harness_id);
    let raw_model = signals.raw_model.trim();
    let model_lower = raw_model.to_ascii_lowercase();
    let model_slug = canonical_model_slug(raw_model);
    let sanitized_api_host = signals
        .api_host
        .and_then(sanitize_api_host)
        .unwrap_or_default();

    let build = |canonical: String,
                 source: ProviderClassificationSource,
                 confidence: f64,
                 matched_signal: String|
     -> ProviderClassification {
        let inferred_billing_kind = infer_billing_kind(&canonical, BillingKind::Unknown, None);
        ProviderClassification {
            provider_id: canonical,
            model_slug: model_slug.clone(),
            source,
            confidence,
            matched_signal,
            sanitized_api_host: sanitized_api_host.clone(),
            inferred_billing_kind,
        }
    };

    // Tier 1: Explicit non-generic provider
    if let Some(explicit) = signals
        .explicit_provider
        .map(str::trim)
        .filter(|s| !is_generic_provider_token(s))
    {
        let canonical = provider_factory.normalize_provider_id(explicit);
        return build(
            canonical,
            ProviderClassificationSource::ExplicitProvider,
            1.0,
            format!("explicit:{explicit}"),
        );
    }

    // Tier 2: Sanitized API host / base URL endpoint classification (highest-value router disambiguation!)
    if !sanitized_api_host.is_empty() {
        if let Some(host_provider) = classify_from_api_host(&sanitized_api_host) {
            let canonical = provider_factory.normalize_provider_id(host_provider);
            return build(
                canonical,
                ProviderClassificationSource::ApiHostEndpoint,
                0.97,
                format!("host:{sanitized_api_host}"),
            );
        }
    }

    // Tier 2.5: Upstream cloud/gateway header hint (X-OpenRouter-*, X-Amzn-*, X-Goog-*, X-Azure-*, X-CF-AIG-*, X-Vercel-AI-*)
    if let Some(hdr_hint) = signals
        .provider_header_hint
        .map(str::trim)
        .filter(|s| !is_generic_provider_token(s))
    {
        let canonical = provider_factory.normalize_provider_id(hdr_hint);
        return build(
            canonical,
            ProviderClassificationSource::ProviderHeaderHint,
            0.95,
            format!("provider_header:{hdr_hint}"),
        );
    }

    // Tier 3: Cloud/router wire-format model ID signatures
    if let Some((wire_provider, sig)) = classify_from_model_wire_format(&model_lower) {
        let canonical = provider_factory.normalize_provider_id(wire_provider);
        return build(
            canonical,
            ProviderClassificationSource::ModelWireFormat,
            0.93,
            sig.to_string(),
        );
    }

    // Tier 4: Vendor-prefixed OpenRouter / router model slugs (`anthropic/claude-sonnet-4`, `x-ai/grok-4`)
    if let Some((vendor, _)) = model_lower.split_once('/') {
        let mapped = match vendor {
            "anthropic" => Some("anthropic"),
            "openai" => Some("openai"),
            "google" | "gemini" => Some("gemini"),
            "deepseek" => Some("deepseek"),
            "xai" | "x-ai" => Some("xai"),
            "mistralai" | "mistral" => Some("mistral"),
            "qwen" => Some("qwen"),
            "cohere" => Some("cohere"),
            "moonshotai" | "moonshot" => Some("moonshot"),
            "z-ai" | "zhipu" => Some("zhipu"),
            "minimax" => Some("minimax"),
            "meta-llama" | "nousresearch" | "perplexity" => Some("openrouter"),
            "bedrock" => Some("amazon-bedrock"),
            "vertex" | "vertex_ai" => Some("google-vertex"),
            "azure" => Some("azure"),
            "groq" => Some("groq"),
            "fireworks" => Some("fireworks"),
            "together" | "together_ai" => Some("together"),
            "cerebras" => Some("cerebras"),
            "ollama" => Some("ollama"),
            _ => None,
        };
        if let Some(p) = mapped {
            let canonical = provider_factory.normalize_provider_id(p);
            return build(
                canonical,
                ProviderClassificationSource::ModelVendorPrefix,
                0.89,
                format!("prefix:{vendor}/"),
            );
        }
    }

    // Tier 5: Canonical model family + harness-aware routing context
    let heuristic: Option<(&'static str, &'static str)> = if model_lower.contains("claude") {
        if matches!(harness_id.as_str(), "amazon-q" | "kiro") {
            Some(("amazon-bedrock", "family:claude+aws_harness"))
        } else {
            Some(("anthropic", "family:claude"))
        }
    } else if model_lower.contains("codex")
        || (harness_id == "codex-cli" && model_lower.contains("gpt"))
    {
        Some(("openai-codex", "family:codex"))
    } else if model_lower.contains("gpt")
        || (model_lower.starts_with('o')
            && model_lower
                .chars()
                .nth(1)
                .is_some_and(|c| c.is_ascii_digit()))
    {
        Some(("openai", "family:openai_gpt_o"))
    } else if model_lower.contains("gemini") {
        Some(("gemini", "family:gemini"))
    } else if model_lower.contains("deepseek") {
        Some(("deepseek", "family:deepseek"))
    } else if model_lower.contains("grok") {
        Some(("xai", "family:grok"))
    } else if model_lower.contains("mistral")
        || model_lower.contains("codestral")
        || model_lower.contains("devstral")
    {
        Some(("mistral", "family:mistral"))
    } else if model_lower.contains("qwen") {
        Some(("qwen", "family:qwen"))
    } else if model_lower.contains("kimi") {
        Some(("moonshot", "family:kimi"))
    } else if model_lower.contains("glm") {
        Some(("zhipu", "family:glm"))
    } else if model_lower.contains("minimax") {
        Some(("minimax", "family:minimax"))
    } else if model_lower.contains("nova") {
        Some(("amazon-bedrock", "family:amazon_nova"))
    } else if model_lower.contains("llama") {
        Some(("ollama", "family:llama_local"))
    } else {
        None
    };

    if let Some((prov, sig)) = heuristic {
        let canonical = provider_factory.normalize_provider_id(prov);
        return build(
            canonical,
            ProviderClassificationSource::ModelFamilyHeuristic,
            0.84,
            sig.to_string(),
        );
    }

    // Tier 6: Harness native default provider fallback
    let fallback = harness_factory
        .create(&harness_id)
        .default_provider()
        .unwrap_or("openrouter");
    let canonical = provider_factory.normalize_provider_id(fallback);
    build(
        canonical,
        ProviderClassificationSource::HarnessDefaultProvider,
        0.60,
        format!("harness_default:{harness_id}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_api_hosts_without_leaking_credentials_or_paths() {
        assert_eq!(
            sanitize_api_host("https://sk-secret:pass@openrouter.ai/api/v1/chat/completions?k=1"),
            Some("openrouter.ai".to_string())
        );
        assert_eq!(
            sanitize_api_host("http://localhost:11434/v1/chat/completions"),
            Some("localhost:11434".to_string())
        );
        assert_eq!(
            sanitize_api_host("https://bedrock-runtime.us-east-1.amazonaws.com/model/invoke"),
            Some("bedrock-runtime.us-east-1.amazonaws.com".to_string())
        );
    }

    #[test]
    fn disambiguates_cross_hosted_models_by_endpoint_wire_format_and_harness() {
        // Same Claude model routed through OpenRouter vs Bedrock vs Direct Anthropic
        let via_or = classify_provider_and_model(&ProviderClassificationSignals {
            harness_id: "roo-code",
            api_host: Some("https://openrouter.ai/api/v1"),
            raw_model: "claude-sonnet-4.5",
            ..Default::default()
        });
        assert_eq!(via_or.provider_id, "openrouter");
        assert_eq!(via_or.source, ProviderClassificationSource::ApiHostEndpoint);
        assert_eq!(via_or.sanitized_api_host, "openrouter.ai");

        let via_bedrock = classify_provider_and_model(&ProviderClassificationSignals {
            harness_id: "claude-code",
            api_host: Some("https://bedrock-runtime.us-west-2.amazonaws.com"),
            raw_model: "claude-sonnet-4.5",
            ..Default::default()
        });
        assert_eq!(via_bedrock.provider_id, "amazon-bedrock");
        assert_eq!(
            via_bedrock.source,
            ProviderClassificationSource::ApiHostEndpoint
        );

        // Bedrock wire model ID without host
        let wire_bedrock = classify_provider_and_model(&ProviderClassificationSignals {
            harness_id: "cline",
            raw_model: "us.anthropic.claude-sonnet-4-20250514-v1:0",
            ..Default::default()
        });
        assert_eq!(wire_bedrock.provider_id, "amazon-bedrock");
        assert_eq!(
            wire_bedrock.source,
            ProviderClassificationSource::ModelWireFormat
        );

        // Vertex wire model ID without host
        let wire_vertex = classify_provider_and_model(&ProviderClassificationSignals {
            harness_id: "cursor",
            raw_model: "claude-sonnet-4@20250514",
            ..Default::default()
        });
        assert_eq!(wire_vertex.provider_id, "google-vertex");
        assert_eq!(
            wire_vertex.source,
            ProviderClassificationSource::ModelWireFormat
        );

        // OpenRouter :free / :nitro modifier
        let wire_or = classify_provider_and_model(&ProviderClassificationSignals {
            harness_id: "opencode",
            raw_model: "deepseek/deepseek-r1:nitro",
            ..Default::default()
        });
        assert_eq!(wire_or.provider_id, "openrouter");

        // Ollama local tag and loopback port
        let ollama_tag = classify_provider_and_model(&ProviderClassificationSignals {
            harness_id: "continue",
            raw_model: "qwen3:32b",
            ..Default::default()
        });
        assert_eq!(ollama_tag.provider_id, "ollama");

        let lmstudio_host = classify_provider_and_model(&ProviderClassificationSignals {
            harness_id: "zed-ai",
            api_host: Some("http://127.0.0.1:1234/v1"),
            raw_model: "devstral-small",
            ..Default::default()
        });
        assert_eq!(lmstudio_host.provider_id, "lmstudio");

        // AWS Kiro + claude model defaults to amazon-bedrock
        let kiro_claude = classify_provider_and_model(&ProviderClassificationSignals {
            harness_id: "kiro",
            explicit_provider: None,
            api_host: None,
            provider_header_hint: None,
            raw_model: "claude-sonnet-4.5",
        });
        assert_eq!(kiro_claude.provider_id, "amazon-bedrock");

        // Cross-provider wire model IDs consolidate to ONE identical canonical model_slug
        assert_eq!(wire_bedrock.model_slug, "claude-sonnet-4");
        assert_eq!(wire_vertex.model_slug, "claude-sonnet-4");
        assert_eq!(wire_or.model_slug, "deepseek-r1");
        assert_eq!(ollama_tag.model_slug, "qwen3-32b");
        assert_eq!(ollama_tag.inferred_billing_kind, BillingKind::LocalNoBill);

        // Provider header hint (e.g. X-CF-AIG-* -> cloudflare)
        let cf_hdr = classify_provider_and_model(&ProviderClassificationSignals {
            harness_id: "cursor",
            explicit_provider: None,
            api_host: None,
            provider_header_hint: Some("cloudflare"),
            raw_model: "claude-sonnet-4",
        });
        assert_eq!(cf_hdr.provider_id, "cloudflare");
        assert_eq!(
            cf_hdr.source,
            ProviderClassificationSource::ProviderHeaderHint
        );
    }
}
