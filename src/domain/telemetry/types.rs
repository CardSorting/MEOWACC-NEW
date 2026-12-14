// [LAYER: DOMAIN]
//! Six-pillar streaming telemetry domain types derived from HEAV3NS-MICRO runtime receipts.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::domain::telemetry::session_insights::{
    FleetSessionDiagnosticsSummary, SessionDiagnosticsTelemetry,
};
use crate::plumbing::LatencyPercentiles;

pub const TELEMETRY_SCHEMA_V2: &str = "heav3ns.telemetry/v2";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnOutcome {
    Completed,
    Cancelled,
    Deferred,
    Failed,
    RolledBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnKind {
    Interactive,
    Autonomous,
    Inspect,
    Repair,
    PodSwarm,
}

impl TurnKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Interactive => "interactive",
            Self::Autonomous => "autonomous",
            Self::Inspect => "inspect",
            Self::Repair => "repair",
            Self::PodSwarm => "pod_swarm",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Interactive => "Interactive Coding",
            Self::Autonomous => "Autonomous Agent",
            Self::Inspect => "Codebase Inspect",
            Self::Repair => "CI & Test Repair",
            Self::PodSwarm => "Pod Swarm",
        }
    }
}

impl Default for TurnKind {
    fn default() -> Self {
        Self::Interactive
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BillingKind {
    Metered,
    LocalNoBill,
    Subscription,
    Unknown,
}

impl Default for BillingKind {
    fn default() -> Self {
        Self::Unknown
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrefixStabilityKind {
    PinnedInitial,
    Stable,
    Repinned,
    Drift,
}

impl Default for PrefixStabilityKind {
    fn default() -> Self {
        Self::PinnedInitial
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PostureKind {
    Ask,
    AcceptEdits,
    Auto,
}

impl Default for PostureKind {
    fn default() -> Self {
        Self::AcceptEdits
    }
}

/// Honest instrumentation fidelity of a turn's latency waterfall.
/// Prevents uninstrumented E2E-only telemetry from fabricating `0ms` orchestration overhead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimingPrecision {
    /// Legacy or omitted: resolved structurally from component spans & runtime provenance.
    #[default]
    Unspecified,
    /// Full harness waterfall instrumented (dispatch, orchestration/local/tools/CAS, provider wait, human approval).
    FullWaterfall,
    /// Partial component split available (e.g., provider `llm_wait_ms` + `tool_exec_ms`/`cas_ms`, without explicit `dispatch_ms`).
    PartialSplit,
    /// Only end-to-end wall-clock `duration_ms` (and optionally `ttft_ms`) was captured.
    E2eOnly,
}

impl TimingPrecision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unspecified => "unspecified",
            Self::FullWaterfall => "full_waterfall",
            Self::PartialSplit => "partial_split",
            Self::E2eOnly => "e2e_only",
        }
    }

    pub fn has_split(self) -> bool {
        matches!(self, Self::FullWaterfall | Self::PartialSplit)
    }
}

fn is_unspecified_timing_precision(tp: &TimingPrecision) -> bool {
    *tp == TimingPrecision::Unspecified
}

/// Deterministic prompt context-length stratification bucket for isolating prefill costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextLengthBucket {
    Lt8k,
    K8To32k,
    K32To128k,
    Gte128k,
}

impl ContextLengthBucket {
    pub const ALL: [Self; 4] = [Self::Lt8k, Self::K8To32k, Self::K32To128k, Self::Gte128k];

    pub fn from_prompt_tokens(prompt_tokens: u64) -> Self {
        if prompt_tokens < 8_000 {
            Self::Lt8k
        } else if prompt_tokens < 32_000 {
            Self::K8To32k
        } else if prompt_tokens < 128_000 {
            Self::K32To128k
        } else {
            Self::Gte128k
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lt8k => "lt_8k",
            Self::K8To32k => "8k_32k",
            Self::K32To128k => "32k_128k",
            Self::Gte128k => "gte_128k",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Lt8k => "<8K",
            Self::K8To32k => "8K–32K",
            Self::K32To128k => "32K–128K",
            Self::Gte128k => "128K+",
        }
    }
}

/// Pure, single-source-of-truth latency decomposition separating harness plumbing,
/// external provider inference wait, and human approval wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedTurnTiming {
    pub precision: TimingPrecision,
    pub duration_ms: u64,
    pub active_ms: u64,
    pub approval_wait_ms: u64,
    pub backoff_wait_ms: u64,
    pub orchestration_ms: Option<u64>,
    pub harness_control_ms: Option<u64>,
    pub dispatch_ms: Option<u64>,
    pub tool_exec_ms: Option<u64>,
    pub cas_ms: Option<u64>,
    pub provider_wait_ms: Option<u64>,
    pub provider_clean_wait_ms: Option<u64>,
    pub provider_per_round_ms: Option<u64>,
    pub provider_stream_ms: Option<u64>,
    pub ttft_ms: Option<u64>,
    pub dark_time_residual_ms: Option<u64>,
}

/// Pillar 1: Execution Flow & Latency Waterfall attribution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionFlowMetrics {
    pub outcome: TurnOutcome,
    #[serde(default)]
    pub turn_kind: TurnKind,
    pub duration_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttft_ms: Option<u64>,
    #[serde(default)]
    pub llm_rounds: usize,
    #[serde(default)]
    pub llm_wait_ms: u64,
    #[serde(default)]
    pub tool_exec_ms: u64,
    #[serde(default)]
    pub cas_ms: u64,
    #[serde(default)]
    pub approval_wait_ms: u64,
    #[serde(default, skip_serializing_if = "is_unspecified_timing_precision")]
    pub timing_precision: TimingPrecision,
    /// Time from turn intake (or prior tool batch completion) until outbound provider request dispatch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dispatch_ms: Option<u64>,
    /// Explicit harness-controlled orchestration total (dispatch + local scheduler/assembly + tool exec + CAS).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orchestration_ms: Option<u64>,
    /// Pure harness-internal CPU/prompt-assembly/DAG-planning/compaction overhead excluding tool_exec & CAS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_overhead_ms: Option<u64>,
    /// Time spent receiving streamed output tokens from the provider after first token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_stream_ms: Option<u64>,
    /// Optional network RTT to the inference provider endpoint (isolates network distance from inference prefill).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network_rtt_ms: Option<u64>,
    /// Whether upstream inference used streaming token delivery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub streaming: Option<bool>,
}

impl Default for ExecutionFlowMetrics {
    fn default() -> Self {
        Self {
            outcome: TurnOutcome::Completed,
            turn_kind: TurnKind::Interactive,
            duration_ms: 0,
            ttft_ms: None,
            llm_rounds: 0,
            llm_wait_ms: 0,
            tool_exec_ms: 0,
            cas_ms: 0,
            approval_wait_ms: 0,
            timing_precision: TimingPrecision::Unspecified,
            dispatch_ms: None,
            orchestration_ms: None,
            local_overhead_ms: None,
            provider_stream_ms: None,
            network_rtt_ms: None,
            streaming: None,
        }
    }
}

impl ExecutionFlowMetrics {
    /// Active wall-clock execution time excluding idle human approval think time.
    pub fn active_duration_ms(&self) -> u64 {
        self.duration_ms
            .saturating_sub(self.approval_wait_ms.min(self.duration_ms))
    }

    /// True if any explicit harness-side span beyond raw E2E `duration_ms` was captured.
    pub fn has_explicit_waterfall_spans(&self) -> bool {
        self.dispatch_ms.is_some()
            || self.orchestration_ms.is_some()
            || self.local_overhead_ms.is_some()
            || self.provider_stream_ms.is_some()
            || self.tool_exec_ms > 0
            || self.cas_ms > 0
            || self.approval_wait_ms > 0
    }
}

/// Per-tool canonical execution summary (never raw arguments, paths, or output text).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolMetricSummary {
    pub name: String,
    pub calls: usize,
    pub successes: usize,
    #[serde(default)]
    pub denied: usize,
    #[serde(default)]
    pub truncated: usize,
    #[serde(default)]
    pub total_duration_ms: u64,
    #[serde(default)]
    pub max_duration_ms: u64,
}

/// Pillar 2: MEOW DAG Concurrency & Tool Mechanics.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DagAndToolsMetrics {
    #[serde(default)]
    pub tools_run: usize,
    #[serde(default)]
    pub parallel_tool_rounds: usize,
    #[serde(default)]
    pub max_parallel_tools: usize,
    #[serde(default)]
    pub coalesced_reads: usize,
    #[serde(default)]
    pub serialized_edges: usize,
    #[serde(default)]
    pub retries: usize,
    #[serde(default)]
    pub tool_summaries: Vec<ToolMetricSummary>,
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

/// Pillar 3: KV-Cache Economics & Honest Token Metering.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenAndCacheMetrics {
    #[serde(default)]
    pub prompt_tokens: u64,
    #[serde(default)]
    pub cached_prompt_tokens: u64,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub cache_creation_tokens: u64,
    #[serde(default)]
    pub completion_tokens: u64,
    #[serde(default)]
    pub reasoning_tokens: u64,
    #[serde(default)]
    pub tokens_exact: bool,
    #[serde(default)]
    pub billing_kind: BillingKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimated_usd: Option<f64>,
    #[serde(default)]
    pub prefix_status: PrefixStabilityKind,
    #[serde(default)]
    pub compaction_triggered: bool,
    #[serde(default)]
    pub compaction_input_tokens: u64,
    #[serde(default)]
    pub compaction_output_tokens: u64,
}

/// Pillar 4: Development Ergonomics & Zero-Warm Roundtrip Reduction.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErgonomicsMetrics {
    #[serde(default)]
    pub posture: PostureKind,
    #[serde(default)]
    pub approvals_requested: usize,
    #[serde(default)]
    pub approvals_granted: usize,
    #[serde(default)]
    pub approvals_denied: usize,
    #[serde(default)]
    pub stale_file_saves: usize,
    #[serde(default)]
    pub read_before_write_guards: usize,
    #[serde(default)]
    pub direct_fast_path_hits: u64,
    #[serde(default)]
    pub fresh_cache_hits: u64,
    #[serde(default)]
    pub not_modified_304_hits: u64,
    #[serde(default)]
    pub negative_cache_hits: u64,
    #[serde(default)]
    pub single_flight_coalesced: u64,
    #[serde(default)]
    pub subprocesses_avoided: u64,
    #[serde(default)]
    pub origin_loads: u64,
    #[serde(default)]
    pub lane_rejections: u64,
    #[serde(default)]
    pub active_pods: usize,
}

/// Pillar 5: Transactional Safety & Verified Work Shipped (CAS + Sandbox + CI Gate).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyAndOutcomeMetrics {
    #[serde(default)]
    pub files_changed_count: usize,
    #[serde(default)]
    pub lines_added: usize,
    #[serde(default)]
    pub lines_removed: usize,
    #[serde(default)]
    pub cas_snapshot_created: bool,
    #[serde(default)]
    pub cas_undo_invoked: bool,
    #[serde(default)]
    pub commands_run: usize,
    #[serde(default)]
    pub commands_sandboxed: usize,
    #[serde(default)]
    pub commands_failed: usize,
    #[serde(default)]
    pub ci_gate_ran: bool,
    #[serde(default)]
    pub ci_gate_passed: bool,
    #[serde(default)]
    pub ci_gate_blocking_count: usize,
    #[serde(default)]
    pub ci_gate_duration_ms: u64,
}

/// Pillar 7: Zero-PII Provider Credit & Transport Forensics emitted by `HEAV3NS-MICRO`.
/// Feeds MEOW/ACC CreditWatch with direct runtime evidence of HTTP 429 rate-limit throttling,
/// 5xx server faults, timeouts, 402 budget exhaustion, 400/422 API contract errors,
/// model fallbacks, provider failovers, backoff waits, and intra-turn round latency jitter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCreditTelemetry {
    #[serde(default)]
    pub rate_limit_hits: usize,
    #[serde(default)]
    pub server_error_hits: usize,
    #[serde(default)]
    pub timeout_hits: usize,
    #[serde(default)]
    pub network_error_hits: usize,
    #[serde(default)]
    pub budget_error_hits: usize,
    #[serde(default)]
    pub contract_error_hits: usize,
    #[serde(default)]
    pub auth_error_hits: usize,
    #[serde(default)]
    pub fallback_model_triggered: bool,
    #[serde(default)]
    pub provider_failover_triggered: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_primary_provider: Option<String>,
    #[serde(default)]
    pub backoff_wait_ms: u64,
    #[serde(default)]
    pub min_round_llm_ms: u64,
    #[serde(default)]
    pub max_round_llm_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_http_status: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error_category: Option<String>,
}

impl ProviderCreditTelemetry {
    pub fn has_any_signal(&self) -> bool {
        self.rate_limit_hits > 0
            || self.server_error_hits > 0
            || self.timeout_hits > 0
            || self.network_error_hits > 0
            || self.budget_error_hits > 0
            || self.contract_error_hits > 0
            || self.auth_error_hits > 0
            || self.fallback_model_triggered
            || self.provider_failover_triggered
            || self.failed_primary_provider.is_some()
            || self.backoff_wait_ms > 0
            || self.max_round_llm_ms > 0
            || self.last_http_status.is_some()
            || self.last_error_category.is_some()
    }
}

fn default_schema() -> String {
    TELEMETRY_SCHEMA_V2.to_string()
}

fn default_privacy_class() -> String {
    "structural_only".to_string()
}

/// Canonical zero-PII streaming telemetry envelope emitted by `HEAV3NS-MICRO`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryEvent {
    #[serde(default = "default_schema")]
    pub schema: String,
    pub event_id: String,
    pub turn_id: String,
    #[serde(default)]
    pub frame_index: u64,
    pub timestamp_ms: u64,
    pub provider: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub harness: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub harness_version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub classification_source: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub provider_inference_source: String,
    #[serde(default)]
    pub runtime_version: String,
    #[serde(default)]
    pub app_version: String,
    #[serde(default)]
    pub arch: String,
    #[serde(default)]
    pub os_family: String,
    #[serde(default)]
    pub client_install_hash: String,
    #[serde(default)]
    pub session_hash: String,
    #[serde(default = "default_privacy_class")]
    pub privacy_class: String,
    pub execution: ExecutionFlowMetrics,
    #[serde(default)]
    pub dag: DagAndToolsMetrics,
    #[serde(default)]
    pub tokens: TokenAndCacheMetrics,
    #[serde(default)]
    pub ergonomics: ErgonomicsMetrics,
    #[serde(default)]
    pub safety: SafetyAndOutcomeMetrics,
    #[serde(default, skip_serializing_if = "is_empty_provider_credit")]
    pub provider_credit: ProviderCreditTelemetry,
    #[serde(default, skip_serializing_if = "is_empty_diagnostics")]
    pub diagnostics: SessionDiagnosticsTelemetry,
}

fn is_empty_provider_credit(pc: &ProviderCreditTelemetry) -> bool {
    !pc.has_any_signal()
}

fn is_empty_diagnostics(diag: &SessionDiagnosticsTelemetry) -> bool {
    !diag.has_any_signal()
}

impl TelemetryEvent {
    /// Deterministic prompt context-length bucket for stratifying prefill costs.
    pub fn context_bucket(&self) -> ContextLengthBucket {
        ContextLengthBucket::from_prompt_tokens(self.tokens.prompt_tokens)
    }

    /// Resolves honest timing fidelity, retroactively healing legacy MCP turns where
    /// `llm_wait_ms` was previously defaulted to `duration_ms` with zero harness spans.
    pub fn effective_timing_precision(&self) -> TimingPrecision {
        if self.execution.timing_precision != TimingPrecision::Unspecified {
            return self.execution.timing_precision;
        }
        let has_dispatch_or_orch = self.execution.dispatch_ms.is_some()
            || self.execution.orchestration_ms.is_some()
            || self.execution.local_overhead_ms.is_some();
        let has_local_spans = self.execution.tool_exec_ms > 0
            || self.execution.cas_ms > 0
            || self.execution.approval_wait_ms > 0;
        let is_legacy_mcp =
            self.runtime_version.starts_with("mcp/") || self.event_id.starts_with("mcp-");

        if has_dispatch_or_orch {
            if self.execution.llm_wait_ms > 0 || self.execution.duration_ms > 0 {
                TimingPrecision::FullWaterfall
            } else {
                TimingPrecision::PartialSplit
            }
        } else if has_local_spans {
            TimingPrecision::PartialSplit
        } else if is_legacy_mcp {
            // Historical MCP turns hardcoded `llm_wait_ms = duration_ms` with 0ms local spans.
            TimingPrecision::E2eOnly
        } else if self.execution.llm_wait_ms > 0 && self.execution.duration_ms > 0 {
            TimingPrecision::PartialSplit
        } else {
            TimingPrecision::E2eOnly
        }
    }

    /// Computes the canonical Plumbing vs. Provider vs. Human-Wait latency decomposition.
    pub fn resolved_timing(&self) -> ResolvedTurnTiming {
        let precision = self.effective_timing_precision();
        let duration_ms = self.execution.duration_ms;
        let approval_wait_ms = self.execution.approval_wait_ms.min(duration_ms);
        let active_ms = duration_ms.saturating_sub(approval_wait_ms);
        let backoff_wait_ms = self.provider_credit.backoff_wait_ms.min(active_ms);
        let ttft_ms = self.execution.ttft_ms;

        if !precision.has_split() {
            return ResolvedTurnTiming {
                precision,
                duration_ms,
                active_ms,
                approval_wait_ms,
                backoff_wait_ms,
                orchestration_ms: None,
                harness_control_ms: None,
                dispatch_ms: None,
                tool_exec_ms: None,
                cas_ms: None,
                provider_wait_ms: None,
                provider_clean_wait_ms: None,
                provider_per_round_ms: None,
                provider_stream_ms: None,
                ttft_ms,
                dark_time_residual_ms: None,
            };
        }

        let provider_raw_ms = self.execution.llm_wait_ms.min(active_ms);
        let provider_total_ms = provider_raw_ms.max(backoff_wait_ms).min(active_ms);
        let provider_clean_ms = provider_total_ms.saturating_sub(backoff_wait_ms);

        let tool_exec_ms = self.execution.tool_exec_ms.min(active_ms);
        let cas_ms = self.execution.cas_ms.min(active_ms);
        let dispatch_ms = self.execution.dispatch_ms.map(|d| d.min(active_ms));
        let local_overhead_ms = self.execution.local_overhead_ms.map(|l| l.min(active_ms));

        let residual_harness_ms = active_ms.saturating_sub(provider_total_ms);
        let explicit_components_sum = dispatch_ms
            .unwrap_or(0)
            .saturating_add(local_overhead_ms.unwrap_or(0))
            .saturating_add(tool_exec_ms)
            .saturating_add(cas_ms)
            .min(active_ms);

        let orchestration_ms = if let Some(explicit_orch) = self.execution.orchestration_ms {
            explicit_orch.min(active_ms)
        } else if precision == TimingPrecision::FullWaterfall
            && (dispatch_ms.is_some() || local_overhead_ms.is_some())
        {
            explicit_components_sum
                .max(residual_harness_ms)
                .min(active_ms)
        } else {
            residual_harness_ms
                .max(tool_exec_ms.saturating_add(cas_ms))
                .min(active_ms)
        };

        let harness_control_ms =
            orchestration_ms.saturating_sub(tool_exec_ms.min(orchestration_ms));

        let provider_per_round_ms = if self.execution.llm_rounds > 0 && provider_total_ms > 0 {
            Some(provider_total_ms / (self.execution.llm_rounds as u64))
        } else {
            None
        };

        let provider_stream_ms = self.execution.provider_stream_ms.or_else(|| {
            if self.execution.llm_rounds <= 1 {
                ttft_ms
                    .filter(|&t| provider_clean_ms >= t && provider_clean_ms > 0)
                    .map(|t| provider_clean_ms.saturating_sub(t))
            } else {
                None
            }
        });

        let dark_time_residual_ms = if precision == TimingPrecision::FullWaterfall && active_ms > 0
        {
            let accounted = if let Some(explicit_orch) = self.execution.orchestration_ms {
                explicit_orch
                    .min(active_ms)
                    .saturating_add(provider_total_ms)
            } else if dispatch_ms.is_some() && local_overhead_ms.is_some() {
                explicit_components_sum.saturating_add(provider_total_ms)
            } else {
                orchestration_ms.saturating_add(provider_total_ms)
            };
            Some(active_ms.abs_diff(accounted))
        } else {
            None
        };

        ResolvedTurnTiming {
            precision,
            duration_ms,
            active_ms,
            approval_wait_ms,
            backoff_wait_ms,
            orchestration_ms: Some(orchestration_ms),
            harness_control_ms: Some(harness_control_ms),
            dispatch_ms,
            tool_exec_ms: Some(tool_exec_ms),
            cas_ms: Some(cas_ms),
            provider_wait_ms: Some(provider_total_ms),
            provider_clean_wait_ms: Some(provider_clean_ms),
            provider_per_round_ms,
            provider_stream_ms,
            ttft_ms,
            dark_time_residual_ms,
        }
    }

    /// Deterministic case-normalized partition key balancing time locality with model/provider clustering.
    pub fn partition_key(&self) -> String {
        format!(
            "{}:{}",
            self.provider.trim().to_ascii_lowercase(),
            self.model.trim().to_ascii_lowercase()
        )
    }

    /// Category- and harness-aware composite partition key for high-density GLXB shard clustering.
    pub fn category_partition_key(&self, harness_category_slug: &str) -> String {
        let h = if self.harness.trim().is_empty() {
            "meowacc".to_string()
        } else {
            self.harness.trim().to_ascii_lowercase()
        };
        format!(
            "{}:{}:{}:{}",
            harness_category_slug.trim().to_ascii_lowercase(),
            h,
            self.provider.trim().to_ascii_lowercase(),
            self.model.trim().to_ascii_lowercase()
        )
    }
}

/// Descriptor for a sealed compressed telemetry shard stored in `R2ObjectStore`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelemetryShardDescriptor {
    pub bucket: String,
    pub shard_id: usize,
    pub seq: u64,
    pub r2_key: String,
    pub format_version: u16,
    pub encoding: u8,
    pub key_interned: bool,
    pub record_count: usize,
    pub byte_size: usize,
    pub raw_byte_size: usize,
    pub min_timestamp_ms: u64,
    pub max_timestamp_ms: u64,
    pub crc32: u32,
    pub sha256: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryShardManifest {
    pub schema_version: u32,
    pub shard_count_modulus: usize,
    pub total_records: usize,
    pub total_bytes: usize,
    pub total_raw_bytes: usize,
    pub compression_ratio: f64,
    pub created_at: DateTime<Utc>,
    pub shards: Vec<TelemetryShardDescriptor>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TelemetryQuery {
    pub from_ms: Option<u64>,
    pub to_ms: Option<u64>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub outcome: Option<TurnOutcome>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryQueryResult {
    pub events: Vec<TelemetryEvent>,
    pub total_matched: usize,
    pub shards_total: usize,
    pub shards_pruned_by_header: usize,
    pub shards_pruned_by_partition: usize,
    pub shards_scanned: usize,
    pub decompressed_bytes: usize,
    pub hot_buffer_matched: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IngestBatchReport {
    pub accepted: usize,
    pub deduplicated: usize,
    #[serde(default)]
    pub enriched: usize,
    pub rejected_privacy: usize,
    pub rejected_invalid: usize,
    pub sealed_shards: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CompactionSummary {
    pub buckets_compacted: usize,
    pub shards_merged: usize,
    pub shards_removed: usize,
    pub bytes_before: usize,
    pub bytes_after: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolRollupEntry {
    pub name: String,
    pub calls: u64,
    pub successes: u64,
    pub denied: u64,
    pub truncated: u64,
    pub success_rate: f64,
    pub mean_duration_ms: f64,
    pub max_duration_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfidenceTier {
    Preliminary,
    Emerging,
    Established,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BottleneckKind {
    LlmWait,
    ToolExec,
    CasIo,
    ApprovalWait,
    CacheDrift,
    Balanced,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    pub verified_ship_pts: f64,
    pub cache_discipline_pts: f64,
    pub responsiveness_pts: f64,
    pub dag_parallelism_pts: f64,
    pub low_friction_pts: f64,
    pub raw_score: f64,
    pub confidence_adjusted_score: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RankingSortBy {
    #[default]
    Zenith,
    Trending,
    Tokens,
    ShipRate,
    Latency,
    KvCache,
    Friction,
    Efficiency,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RankingWindow {
    #[serde(rename = "24h")]
    Last24h,
    #[serde(rename = "7d")]
    Last7d,
    #[serde(rename = "30d")]
    Last30d,
    #[default]
    All,
}

impl RankingWindow {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Last24h => "24h",
            Self::Last7d => "7d",
            Self::Last30d => "30d",
            Self::All => "all",
        }
    }

    pub fn duration_ms(self) -> Option<u64> {
        match self {
            Self::Last24h => Some(24 * 60 * 60 * 1000),
            Self::Last7d => Some(7 * 24 * 60 * 60 * 1000),
            Self::Last30d => Some(30 * 24 * 60 * 60 * 1000),
            Self::All => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PredictabilityGrade {
    Steady,
    Spiky,
    Volatile,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct WorkdayProjection {
    pub turns_per_day: u32,
    pub total_wait_minutes: f64,
    pub expected_shipped_turns: u32,
    pub expected_interruptions: u32,
    pub estimated_daily_usd: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RankingsQuery {
    #[serde(default)]
    pub sort_by: RankingSortBy,
    #[serde(default)]
    pub window: RankingWindow,
    pub turn_kind: Option<TurnKind>,
    pub arch: Option<String>,
    pub min_turns: Option<u64>,
}

/// Six-pillar ranking entry for a `(provider, model)` pair — goes far beyond OpenRouter token volume.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelRankingEntry {
    pub provider: String,
    pub model: String,
    pub rank_zenith: usize,
    pub rank_tokens: usize,
    pub rank_delta_vs_tokens: i32,
    pub turns: u64,
    pub completed_turns: u64,
    pub sample_confidence: f64,
    pub confidence_tier: ConfidenceTier,
    pub verified_ship_rate: f64,
    pub ci_gate_pass_rate: Option<f64>,
    pub turn_latency: LatencyPercentiles,
    pub ttft_latency: LatencyPercentiles,
    pub tail_jitter_ratio: f64,
    pub predictability_grade: PredictabilityGrade,
    pub llm_wait_share: f64,
    pub tool_exec_share: f64,
    pub cas_overhead_share: f64,
    pub approval_wait_share: f64,
    pub overhead_share: f64,
    pub avg_llm_rounds: f64,
    pub avg_max_parallel_tools: f64,
    pub coalesced_reads_per_turn: f64,
    pub total_prompt_tokens: u64,
    pub total_cached_prompt_tokens: u64,
    pub total_completion_tokens: u64,
    pub avg_total_tokens_per_turn: f64,
    pub kv_cache_hit_rate: f64,
    pub kv_prefix_stability_rate: f64,
    pub verified_lines_changed: u64,
    pub tokens_per_verified_line: Option<f64>,
    pub ergonomic_friction_per_100_turns: f64,
    pub metered_usd_total: f64,
    pub local_no_bill_turns: u64,
    pub subscription_turns: u64,
    pub unknown_billing_turns: u64,
    pub score_breakdown: ScoreBreakdown,
    pub zenith_velocity_score: f64,
    pub workday_40_turns: WorkdayProjection,
    pub archetype: String,
    pub dominant_bottleneck: BottleneckKind,
    pub take_home: String,
    #[serde(default)]
    pub verified_ship_share: f64,
    #[serde(default)]
    pub raw_token_share: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trend_score_delta: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub provider_display_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub provider_monogram: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub provider_color: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub provider_tier: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model_display_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model_role: String,
    #[serde(default)]
    pub is_catalog_model: bool,
    #[serde(default)]
    pub total_uncached_prompt_tokens: u64,
    #[serde(default)]
    pub total_reasoning_tokens: u64,
    #[serde(default)]
    pub avg_prompt_tokens_per_turn: f64,
    #[serde(default)]
    pub avg_cached_tokens_per_turn: f64,
    #[serde(default)]
    pub avg_completion_tokens_per_turn: f64,
    #[serde(default)]
    pub input_output_token_ratio: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens_per_verified_ship: Option<f64>,
    #[serde(default)]
    pub exact_token_metering_rate: f64,
    #[serde(default)]
    pub verified_shipped_turns: u64,
    #[serde(default)]
    pub metered_turns: u64,
    #[serde(default)]
    pub metered_verified_shipped_turns: u64,
    #[serde(default)]
    pub metered_waste_usd_total: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exact_kv_cache_hit_rate: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnStorySnapshot {
    pub event_id: String,
    pub provider: String,
    pub model: String,
    pub outcome: TurnOutcome,
    pub duration_ms: u64,
    pub ttft_ms: Option<u64>,
    pub llm_rounds: usize,
    pub llm_wait_ms: u64,
    pub tool_exec_ms: u64,
    pub cas_ms: u64,
    pub approval_wait_ms: u64,
    pub max_parallel_tools: usize,
    pub coalesced_reads: usize,
    pub retries: usize,
    pub total_tokens: u64,
    pub cached_prompt_tokens: u64,
    pub kv_cache_hit_rate: f64,
    pub prefix_status: PrefixStabilityKind,
    pub files_changed_count: usize,
    pub lines_added: usize,
    pub lines_removed: usize,
    pub ci_gate_passed: bool,
    pub ci_gate_ran: bool,
    pub cas_undo_invoked: bool,
    pub subprocesses_avoided: u64,
    pub estimated_usd: Option<f64>,
    pub billing_kind: BillingKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PedagogicalTakeHome {
    pub id: String,
    pub pillar: String,
    pub headline: String,
    pub evidence: String,
    pub rule: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeroStoriesResponse {
    pub schema: String,
    pub source: String,
    pub total_turns_observed: u64,
    pub champion_turn: Option<TurnStorySnapshot>,
    pub token_mill_turn: Option<TurnStorySnapshot>,
    pub take_homes: Vec<PedagogicalTakeHome>,
    pub storage: StorageCodecTelemetry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrendPoint {
    pub label: String,
    pub bucket_start_ms: u64,
    pub turns: u64,
    pub verified_ship_rate: f64,
    pub p50_ms: u64,
    pub kv_cache_hit_rate: f64,
    pub total_tokens: u64,
    pub zenith_velocity_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrendAlert {
    pub kind: String,
    pub severity: String,
    pub provider: String,
    pub model: String,
    pub headline: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelTrendSummary {
    pub provider: String,
    pub model: String,
    pub recent_score: f64,
    pub prior_score: f64,
    pub score_delta: f64,
    pub recent_p50_ms: u64,
    pub prior_p50_ms: u64,
    pub recent_ship_rate: f64,
    pub prior_ship_rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryTrendsResponse {
    pub schema: String,
    pub source: String,
    pub points: Vec<TrendPoint>,
    pub movers: Vec<ModelTrendSummary>,
    pub alerts: Vec<TrendAlert>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrendDirection {
    Rising,
    Steady,
    Cooling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EfficiencyQuadrant {
    EfficiencyLeader,
    PremiumPerformer,
    LocalValue,
    SpendTrap,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelRunEconomics {
    pub provider: String,
    pub model: String,
    pub archetype: String,
    pub billing_mode: String,
    pub turns: u64,
    pub zenith_velocity_score: f64,
    pub verified_ship_rate: f64,
    pub p50_ms: u64,
    pub kv_cache_hit_rate: f64,
    pub cost_per_run_usd: Option<f64>,
    pub cost_per_shipped_run_usd: Option<f64>,
    pub failure_waste_tax_pct: f64,
    pub trend_score_delta: f64,
    pub trend_direction: TrendDirection,
    pub efficiency_quadrant: EfficiencyQuadrant,
    pub recommended_role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrgEconomicsResponse {
    pub schema: String,
    pub source: String,
    pub models: Vec<ModelRunEconomics>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageCodecTelemetry {
    pub hot_buffered_events: usize,
    pub sealed_shard_count: usize,
    pub sealed_total_records: usize,
    pub sealed_compressed_bytes: usize,
    pub sealed_raw_bytes: usize,
    pub compression_ratio: f64,
    pub r2_cache_entries: usize,
    pub r2_cache_bytes: usize,
    pub r2_cache_hits: u64,
    pub r2_cache_misses: u64,
    pub r2_cache_evictions: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub d1_persistence: Option<crate::domain::D1PersistenceStats>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySummary {
    pub schema: String,
    pub total_turns: u64,
    pub completed_turns: u64,
    #[serde(default)]
    pub verified_shipped_turns: u64,
    pub cancelled_turns: u64,
    pub failed_turns: u64,
    pub rolled_back_turns: u64,
    pub turn_latency: LatencyPercentiles,
    pub ttft_latency: LatencyPercentiles,
    pub llm_wait_latency: LatencyPercentiles,
    pub tool_exec_latency: LatencyPercentiles,
    pub cas_latency: LatencyPercentiles,
    pub total_prompt_tokens: u64,
    pub total_cached_prompt_tokens: u64,
    pub total_completion_tokens: u64,
    pub kv_cache_hit_rate: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exact_kv_cache_hit_rate: Option<f64>,
    #[serde(default)]
    pub exact_token_metering_rate: f64,
    pub kv_prefix_stability_rate: f64,
    pub total_tools_run: u64,
    pub total_coalesced_reads: u64,
    pub total_subprocesses_avoided: u64,
    pub roundtrip_cache_hit_rate: f64,
    pub total_stale_file_saves: u64,
    pub total_verified_files_changed: u64,
    pub total_verified_lines_changed: u64,
    pub sandboxed_command_rate: f64,
    pub ci_gate_pass_rate: Option<f64>,
    pub top_tools: Vec<ToolRollupEntry>,
    pub storage: StorageCodecTelemetry,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_diagnostics: Option<FleetSessionDiagnosticsSummary>,
}
