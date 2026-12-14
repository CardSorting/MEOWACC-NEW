// [LAYER: DOMAIN]
//! Session lifecycle duration, crash forensics, actionable error-code diagnostics,
//! and personalized GitHub-inspired contribution analytics domain schema
//! (`meowacc.account.insights/v1`). Pure domain types — zero I/O.

use serde::{Deserialize, Serialize};

pub const PERSONAL_INSIGHTS_SCHEMA_V1: &str = "meowacc.account.insights/v1";

/// Maximum single-turn or single-heartbeat duration accepted by the telemetry firewall (24 hours).
pub const MAX_SINGLE_EVENT_DURATION_MS: u64 = 24 * 60 * 60 * 1000;
/// Maximum session active/idle duration reported on a single telemetry frame (7 days).
pub const MAX_SESSION_REPORTED_DURATION_MS: u64 = 7 * 24 * 60 * 60 * 1000;
/// Maximum error code items permitted on a single telemetry event.
pub const MAX_ERROR_CODES_PER_EVENT: usize = 16;

/// Lifecycle state of an engineering coding session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionLifecycleStatus {
    #[default]
    Active,
    Completed,
    Crashed,
    Aborted,
    TimedOut,
}

impl SessionLifecycleStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Completed => "completed",
            Self::Crashed => "crashed",
            Self::Aborted => "aborted",
            Self::TimedOut => "timed_out",
        }
    }

    pub const fn plain_label(self) -> &'static str {
        match self {
            Self::Active => "In progress",
            Self::Completed => "Finished cleanly",
            Self::Crashed => "Crashed",
            Self::Aborted => "Stopped early",
            Self::TimedOut => "Timed out",
        }
    }
}

/// Canonical zero-PII pipeline stage identifying *where* a session crashed or faulted.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CrashStage {
    SessionInit,
    PromptAssembly,
    ProviderTransport,
    StreamDecode,
    ToolExecution,
    SandboxRuntime,
    CasCheckpoint,
    CiGate,
    Compaction,
    McpBridge,
    AuthHandshake,
    UiIpc,
    #[default]
    Unknown,
}

impl CrashStage {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SessionInit => "session_init",
            Self::PromptAssembly => "prompt_assembly",
            Self::ProviderTransport => "provider_transport",
            Self::StreamDecode => "stream_decode",
            Self::ToolExecution => "tool_execution",
            Self::SandboxRuntime => "sandbox_runtime",
            Self::CasCheckpoint => "cas_checkpoint",
            Self::CiGate => "ci_gate",
            Self::Compaction => "compaction",
            Self::McpBridge => "mcp_bridge",
            Self::AuthHandshake => "auth_handshake",
            Self::UiIpc => "ui_ipc",
            Self::Unknown => "unknown",
        }
    }

    pub const fn plain_label(self) -> &'static str {
        match self {
            Self::SessionInit => "Session Startup",
            Self::PromptAssembly => "Context & Prompt Building",
            Self::ProviderTransport => "AI Provider Connection",
            Self::StreamDecode => "Streaming Response Decode",
            Self::ToolExecution => "Local Tool Execution",
            Self::SandboxRuntime => "Sandbox & Command Runner",
            Self::CasCheckpoint => "Checkpoint & Undo Save",
            Self::CiGate => "Build & Test Gate (CI)",
            Self::Compaction => "Context Window Compaction",
            Self::McpBridge => "MCP Harness Bridge",
            Self::AuthHandshake => "Sign-In & API Key Check",
            Self::UiIpc => "Desktop App / IPC Bridge",
            Self::Unknown => "Unclassified Runtime Step",
        }
    }

    pub const fn plain_explanation(self) -> &'static str {
        match self {
            Self::SessionInit => "The coding session failed while booting the workspace or loading project configuration.",
            Self::PromptAssembly => "The context window grew too large or failed to pack repository files before calling the model.",
            Self::ProviderTransport => "The AI provider API timed out, dropped the connection, returned a 5xx error, or rate-limited requests.",
            Self::StreamDecode => "The model's live token stream cut off mid-response or returned malformed tool-call chunks.",
            Self::ToolExecution => "A local coding tool (file edit, search, or shell helper) exited unexpectedly or hit a permission guard.",
            Self::SandboxRuntime => "An isolated shell command ran out of memory, hit a timeout, or was blocked by sandbox boundaries.",
            Self::CasCheckpoint => "Saving or restoring a safe rollback snapshot ran into disk contention or a locked file.",
            Self::CiGate => "Automated build, lint, or test verification failed and halted the turn from shipping broken changes.",
            Self::Compaction => "Summarizing an extended conversation to free context space failed or exceeded token limits.",
            Self::McpBridge => "The external coding harness lost its MCP connection or sent an expired session token.",
            Self::AuthHandshake => "An expired API key, revoked workspace token, or missing permission stopped the request.",
            Self::UiIpc => "The local editor interface lost sync with the background worker process.",
            Self::Unknown => "A failure stopped the turn before a specific subsystem reported its stage.",
        }
    }

    pub const fn recommended_action(self) -> &'static str {
        match self {
            Self::SessionInit => "Check your workspace permissions and update your harness to the latest release.",
            Self::PromptAssembly => "Start a fresh session earlier or enable automatic context compaction before hitting token limits.",
            Self::ProviderTransport => "Enable provider failover or switch to a steadier backup route during peak rate-limit windows.",
            Self::StreamDecode => "Retry with a shorter tool payload or upgrade your harness SDK to handle partial SSE frames.",
            Self::ToolExecution => "Inspect the failing tool's error code below and grant or fix its local command environment.",
            Self::SandboxRuntime => "Increase command memory/timeout limits or split large test suites into smaller targeted runs.",
            Self::CasCheckpoint => "Check available disk space and close external processes holding locks on workspace files.",
            Self::CiGate => "Fix the failing test or compiler error highlighted in your build output before re-running.",
            Self::Compaction => "Compact long sessions proactively every 15-20 turns so summaries stay fast and reliable.",
            Self::McpBridge => "Reconnect your MCP client and verify your workspace token in Account -> API Tokens.",
            Self::AuthHandshake => "Rotate or renew your provider API key or MEOW/ACC scoped token.",
            Self::UiIpc => "Restart the local harness app to re-establish a clean IPC channel.",
            Self::Unknown => "Update your harness telemetry emitter so crash stages and error codes are reported explicitly.",
        }
    }

    pub fn from_token(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "session_init" | "init" | "startup" | "boot" => Self::SessionInit,
            "prompt_assembly" | "prompt" | "context" => Self::PromptAssembly,
            "provider_transport" | "provider" | "http" | "network" | "llm" => {
                Self::ProviderTransport
            }
            "stream_decode" | "stream" | "sse" | "decode" => Self::StreamDecode,
            "tool_execution" | "tool" | "tools" | "dag" => Self::ToolExecution,
            "sandbox_runtime" | "sandbox" | "shell" | "command" => Self::SandboxRuntime,
            "cas_checkpoint" | "cas" | "checkpoint" | "undo" => Self::CasCheckpoint,
            "ci_gate" | "ci" | "tests" | "build" => Self::CiGate,
            "compaction" | "compact" => Self::Compaction,
            "mcp_bridge" | "mcp" => Self::McpBridge,
            "auth_handshake" | "auth" | "token" | "oauth" => Self::AuthHandshake,
            "ui_ipc" | "ipc" | "ui" => Self::UiIpc,
            _ => Self::Unknown,
        }
    }
}

/// Originating subsystem for an error code.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCodeSource {
    Provider,
    Transport,
    Tool,
    Sandbox,
    CiGate,
    Cas,
    Mcp,
    Runtime,
    Auth,
    #[default]
    Unknown,
}

impl ErrorCodeSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Provider => "provider",
            Self::Transport => "transport",
            Self::Tool => "tool",
            Self::Sandbox => "sandbox",
            Self::CiGate => "ci_gate",
            Self::Cas => "cas",
            Self::Mcp => "mcp",
            Self::Runtime => "runtime",
            Self::Auth => "auth",
            Self::Unknown => "unknown",
        }
    }

    pub const fn plain_label(self) -> &'static str {
        match self {
            Self::Provider => "AI Provider",
            Self::Transport => "Network",
            Self::Tool => "Local Tool",
            Self::Sandbox => "Sandbox",
            Self::CiGate => "Build / Tests",
            Self::Cas => "Checkpoint",
            Self::Mcp => "MCP Sync",
            Self::Runtime => "Runtime",
            Self::Auth => "Auth & Keys",
            Self::Unknown => "General",
        }
    }
}

/// Severity tier for an error code needing user or operator attention.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ErrorSeverity {
    Critical,
    High,
    #[default]
    Medium,
    Low,
}

impl ErrorSeverity {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Critical => "critical",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }

    pub const fn rank(self) -> u8 {
        match self {
            Self::Critical => 4,
            Self::High => 3,
            Self::Medium => 2,
            Self::Low => 1,
        }
    }
}

/// User triage state for an error code.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorResolutionStatus {
    #[default]
    NeedsAttention,
    Acknowledged,
    Resolved,
}

impl ErrorResolutionStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NeedsAttention => "needs_attention",
            Self::Acknowledged => "acknowledged",
            Self::Resolved => "resolved",
        }
    }

    pub fn from_token(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "needs_attention" | "open" | "reopen" => Some(Self::NeedsAttention),
            "acknowledged" | "ack" | "watching" => Some(Self::Acknowledged),
            "resolved" | "addressed" | "fixed" | "done" => Some(Self::Resolved),
            _ => None,
        }
    }
}

/// Zero-PII structural crash location & signal metadata.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionCrashReport {
    #[serde(default)]
    pub stage: CrashStage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(default)]
    pub fatal: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovered_via: Option<String>,
}

/// Zero-PII structured error code signal emitted during a turn or session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryErrorCode {
    pub code: String,
    #[serde(default)]
    pub source: ErrorCodeSource,
    #[serde(default)]
    pub severity: ErrorSeverity,
    #[serde(default)]
    pub stage: CrashStage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub retryable: bool,
    #[serde(default = "default_error_count")]
    pub count: u32,
}

fn default_error_count() -> u32 {
    1
}

/// Pillar 8: Zero-PII session duration, crash location, and structured error-code telemetry.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDiagnosticsTelemetry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_started_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_ended_at_ms: Option<u64>,
    #[serde(default)]
    pub session_active_ms: u64,
    #[serde(default)]
    pub session_idle_ms: u64,
    #[serde(default)]
    pub session_status: SessionLifecycleStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crash: Option<SessionCrashReport>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub error_codes: Vec<TelemetryErrorCode>,
}

impl SessionDiagnosticsTelemetry {
    pub fn has_any_signal(&self) -> bool {
        self.session_started_at_ms.is_some()
            || self.session_ended_at_ms.is_some()
            || self.session_active_ms > 0
            || self.session_idle_ms > 0
            || self.session_status != SessionLifecycleStatus::Active
            || self.crash.is_some()
            || !self.error_codes.is_empty()
    }
}

/// Fleet-level summary of crashes and top error codes included in `TelemetrySummary`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetErrorCodeRollup {
    pub code: String,
    pub plain_title: String,
    pub source: ErrorCodeSource,
    pub severity: ErrorSeverity,
    pub occurrences: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetCrashStageRollup {
    pub stage: CrashStage,
    pub plain_label: String,
    pub crashes: u64,
    pub fatal_crashes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetSessionDiagnosticsSummary {
    pub tracked_sessions: u64,
    pub crashed_sessions: u64,
    pub total_session_active_ms: u64,
    pub total_error_code_hits: u64,
    pub crash_stages: Vec<FleetCrashStageRollup>,
    pub top_error_codes: Vec<FleetErrorCodeRollup>,
}

// ---------------------------------------------------------------------------
// Durable Ledger Records (Persisted in WAL + GLXB Snapshot + Cloudflare D1)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserTelemetrySessionRecord {
    pub account_id: String,
    pub org_id: String,
    pub session_id: String,
    pub harness: String,
    pub primary_provider: String,
    pub primary_model: String,
    pub os_family: String,
    pub arch: String,
    pub started_at_ms: u64,
    pub last_event_at_ms: u64,
    pub ended_at_ms: Option<u64>,
    pub active_duration_ms: u64,
    pub wall_duration_ms: u64,
    pub llm_wait_ms: u64,
    pub tool_exec_ms: u64,
    pub approval_wait_ms: u64,
    pub turn_count: u64,
    pub completed_turns: u64,
    pub failed_turns: u64,
    pub verified_shipped_turns: u64,
    pub prompt_tokens: u64,
    pub cached_prompt_tokens: u64,
    pub completion_tokens: u64,
    pub reasoning_tokens: u64,
    #[serde(default)]
    pub metered_prompt_tokens: u64,
    #[serde(default)]
    pub metered_cached_prompt_tokens: u64,
    #[serde(default)]
    pub metered_tokens: u64,
    #[serde(default)]
    pub non_metered_tokens: u64,
    pub estimated_usd: f64,
    pub lines_added: u64,
    pub lines_removed: u64,
    pub files_changed: u64,
    pub status: SessionLifecycleStatus,
    pub crashed: bool,
    pub crash_stage: Option<CrashStage>,
    pub crash_component: Option<String>,
    pub crash_signal: Option<String>,
    pub crash_error_code: Option<String>,
    pub crash_at_ms: Option<u64>,
    pub crash_fatal: bool,
    pub recovered_via: Option<String>,
    #[serde(default)]
    pub error_codes: Vec<String>,
    #[serde(default)]
    pub recorded_days_utc: Vec<String>,
    #[serde(default)]
    pub crashed_days_utc: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserDailyActivityRecord {
    pub account_id: String,
    pub org_id: String,
    /// UTC calendar date (`YYYY-MM-DD`).
    pub day_utc: String,
    pub sessions_count: u64,
    pub crashed_sessions_count: u64,
    pub turns_count: u64,
    pub verified_ships_count: u64,
    pub active_time_ms: u64,
    pub total_tokens: u64,
    pub prompt_tokens: u64,
    pub cached_prompt_tokens: u64,
    pub completion_tokens: u64,
    pub reasoning_tokens: u64,
    pub estimated_usd: f64,
    pub error_events_count: u64,
    pub lines_changed: u64,
    #[serde(default)]
    pub top_model: String,
    #[serde(default)]
    pub top_harness: String,
    /// Distinct session IDs counted on this day to guarantee idempotent session counting.
    #[serde(default)]
    pub seen_session_ids: Vec<String>,
    /// Distinct crashed session IDs counted on this day.
    #[serde(default)]
    pub crashed_session_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserErrorCodeRecord {
    pub account_id: String,
    pub org_id: String,
    pub code: String,
    pub source: ErrorCodeSource,
    pub severity: ErrorSeverity,
    pub stage: CrashStage,
    pub http_status: Option<u16>,
    pub exit_code: Option<i32>,
    pub retryable: bool,
    pub occurrences: u64,
    pub affected_sessions: u64,
    pub crashed_sessions: u64,
    pub first_seen_ms: u64,
    pub last_seen_ms: u64,
    pub last_session_id: String,
    pub last_provider: String,
    pub last_model: String,
    pub last_harness: String,
    pub resolution_status: ErrorResolutionStatus,
    pub resolution_note: Option<String>,
    pub resolved_at_ms: Option<u64>,
    #[serde(default)]
    pub affected_session_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionCrashEventRecord {
    pub crash_event_id: String,
    pub account_id: String,
    pub org_id: String,
    pub session_id: String,
    pub occurred_at_ms: u64,
    pub stage: CrashStage,
    pub component: Option<String>,
    pub signal: Option<String>,
    pub error_code: Option<String>,
    pub fatal: bool,
    pub recovered_via: Option<String>,
    pub provider: String,
    pub model: String,
    pub harness: String,
}

// ---------------------------------------------------------------------------
// Personalized Insights API Request & Response Contracts (`meowacc.account.insights/v1`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InsightsHealthGrade {
    Thriving,
    Steady,
    NeedsAttention,
    #[default]
    GettingStarted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlainEnglishInsight {
    pub id: String,
    pub tone: String, // "positive" | "info" | "warning" | "action"
    pub headline: String,
    pub plain_summary: String,
    pub metric_badge: String,
    pub next_step: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_section: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountInsightsKpis {
    pub total_sessions: u64,
    pub completed_sessions: u64,
    pub crashed_sessions: u64,
    pub crash_free_session_rate_pct: f64,
    pub active_time_ms: u64,
    pub avg_session_ms: u64,
    pub longest_session_ms: u64,
    pub total_turns: u64,
    pub verified_ships: u64,
    pub verified_ship_rate_pct: f64,
    pub total_tokens: u64,
    pub prompt_tokens: u64,
    pub cached_prompt_tokens: u64,
    pub completion_tokens: u64,
    pub reasoning_tokens: u64,
    pub cache_reuse_pct: f64,
    pub metered_tokens: u64,
    pub non_metered_tokens: u64,
    pub estimated_usd: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated_cache_saved_usd: Option<f64>,
    pub lines_changed: u64,
    pub total_error_hits: u64,
    pub open_error_codes_count: usize,
    pub critical_open_errors_count: usize,
    pub current_streak_days: u32,
    pub longest_streak_days: u32,
    pub active_days_count: u32,
    pub peak_weekday: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContributionDayCell {
    pub day_utc: String,
    /// 0 = Sunday .. 6 = Saturday
    pub weekday: u8,
    pub sessions: u64,
    pub crashed_sessions: u64,
    pub turns: u64,
    pub verified_ships: u64,
    pub active_time_ms: u64,
    pub total_tokens: u64,
    pub cached_prompt_tokens: u64,
    pub estimated_usd: f64,
    pub error_count: u64,
    pub lines_changed: u64,
    /// 0 (inactive) .. 4 (peak intensity) for overall activity.
    pub activity_level: u8,
    /// 0 .. 4 for tokens spent.
    pub tokens_level: u8,
    /// 0 .. 4 for active time spent.
    pub time_level: u8,
    /// 0 .. 4 for crashes/errors concentration.
    pub error_level: u8,
    pub has_crash: bool,
    pub top_model: String,
    pub top_harness: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContributionCalendar {
    pub from_day_utc: String,
    pub to_day_utc: String,
    pub total_days: usize,
    pub active_days: usize,
    pub max_day_tokens: u64,
    pub max_day_time_ms: u64,
    pub max_day_sessions: u64,
    pub days: Vec<ContributionDayCell>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrashLocationBreakdown {
    pub stage: CrashStage,
    pub plain_label: String,
    pub plain_explanation: String,
    pub recommended_action: String,
    pub crash_count: u64,
    pub fatal_count: u64,
    pub recovered_count: u64,
    pub share_pct: f64,
    pub top_component: Option<String>,
    pub top_error_code: Option<String>,
    pub last_crashed_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrichedErrorCodeDiagnostic {
    pub code: String,
    pub plain_title: String,
    pub what_happened: String,
    pub how_to_fix: String,
    pub source: ErrorCodeSource,
    pub source_label: String,
    pub severity: ErrorSeverity,
    pub stage: CrashStage,
    pub stage_label: String,
    pub http_status: Option<u16>,
    pub exit_code: Option<i32>,
    pub retryable: bool,
    pub occurrences: u64,
    pub affected_sessions: u64,
    pub crashed_sessions: u64,
    pub first_seen_ms: u64,
    pub last_seen_ms: u64,
    pub last_session_id: String,
    pub last_provider: String,
    pub last_model: String,
    pub last_harness: String,
    pub resolution_status: ErrorResolutionStatus,
    pub resolution_note: Option<String>,
    pub resolved_at_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionTimelineEntry {
    pub session_id: String,
    pub harness: String,
    pub primary_provider: String,
    pub primary_model: String,
    pub started_at_ms: u64,
    pub last_event_at_ms: u64,
    pub active_duration_ms: u64,
    pub wall_duration_ms: u64,
    pub llm_wait_ms: u64,
    pub tool_exec_ms: u64,
    pub approval_wait_ms: u64,
    pub turn_count: u64,
    pub verified_shipped_turns: u64,
    pub total_tokens: u64,
    pub cached_prompt_tokens: u64,
    pub cache_reuse_pct: f64,
    pub estimated_usd: f64,
    pub lines_changed: u64,
    pub status: SessionLifecycleStatus,
    pub status_label: String,
    pub crashed: bool,
    pub crash_stage: Option<CrashStage>,
    pub crash_stage_label: Option<String>,
    pub crash_component: Option<String>,
    pub crash_signal: Option<String>,
    pub crash_error_code: Option<String>,
    pub crash_fatal: bool,
    pub recovered_via: Option<String>,
    pub error_codes: Vec<String>,
    pub plain_verdict: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonalModelUsage {
    pub provider: String,
    pub model: String,
    pub sessions: u64,
    pub turns: u64,
    pub total_tokens: u64,
    pub cached_prompt_tokens: u64,
    pub cache_reuse_pct: f64,
    pub active_time_ms: u64,
    pub estimated_usd: f64,
    pub crashed_sessions: u64,
    pub token_share_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonalHarnessUsage {
    pub harness: String,
    pub sessions: u64,
    pub turns: u64,
    pub active_time_ms: u64,
    pub total_tokens: u64,
    pub crashed_sessions: u64,
    pub session_share_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DurationBucket {
    pub id: String,
    pub label: String,
    pub range_label: String,
    pub sessions: u64,
    pub share_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountInsightsResponse {
    pub schema: String,
    pub generated_at_ms: u64,
    pub account_id: String,
    pub org_id: String,
    pub scope: String,
    pub window_days: u32,
    pub has_personal_data: bool,
    pub health_grade: InsightsHealthGrade,
    pub headline_story: String,
    pub takeaways: Vec<PlainEnglishInsight>,
    pub kpis: AccountInsightsKpis,
    pub calendar: ContributionCalendar,
    pub duration_buckets: Vec<DurationBucket>,
    pub crash_locations: Vec<CrashLocationBreakdown>,
    pub error_codes: Vec<EnrichedErrorCodeDiagnostic>,
    pub recent_sessions: Vec<SessionTimelineEntry>,
    pub models: Vec<PersonalModelUsage>,
    pub harnesses: Vec<PersonalHarnessUsage>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AccountInsightsQuery {
    pub days: Option<u32>,
    pub scope: Option<String>,
    pub status: Option<String>,
    pub harness: Option<String>,
    pub model: Option<String>,
    pub q: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateErrorCodeStatusRequest {
    pub status: String,
    pub resolution_note: Option<String>,
}

/// Direct session lifecycle / crash / error diagnostic ingestion payload for
/// `POST /api/account/insights/sessions/ingest`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalSessionIngestRequest {
    pub session_id: String,
    #[serde(default)]
    pub harness: String,
    pub provider: String,
    pub model: String,
    #[serde(default)]
    pub timestamp_ms: Option<u64>,
    #[serde(default)]
    pub session_started_at_ms: Option<u64>,
    #[serde(default)]
    pub session_ended_at_ms: Option<u64>,
    #[serde(default)]
    pub active_duration_ms: u64,
    #[serde(default)]
    pub llm_wait_ms: u64,
    #[serde(default)]
    pub tool_exec_ms: u64,
    #[serde(default)]
    pub approval_wait_ms: u64,
    #[serde(default)]
    pub prompt_tokens: u64,
    #[serde(default)]
    pub cached_prompt_tokens: u64,
    #[serde(default)]
    pub completion_tokens: u64,
    #[serde(default)]
    pub reasoning_tokens: u64,
    #[serde(default)]
    pub estimated_usd: Option<f64>,
    #[serde(default)]
    pub lines_added: usize,
    #[serde(default)]
    pub lines_removed: usize,
    #[serde(default)]
    pub files_changed_count: usize,
    #[serde(default)]
    pub ci_gate_ran: bool,
    #[serde(default)]
    pub ci_gate_passed: bool,
    #[serde(default)]
    pub session_status: SessionLifecycleStatus,
    #[serde(default)]
    pub crash: Option<SessionCrashReport>,
    #[serde(default)]
    pub error_codes: Vec<TelemetryErrorCode>,
}

// ---------------------------------------------------------------------------
// Plain-English Error Code Knowledge Base (Zero Jargon, Actionable Pedagogy)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct ErrorCodeExplanation {
    pub plain_title: &'static str,
    pub what_happened: &'static str,
    pub how_to_fix: &'static str,
    pub default_source: ErrorCodeSource,
    pub default_severity: ErrorSeverity,
    pub default_stage: CrashStage,
    pub default_retryable: bool,
}

pub fn explain_error_code(code: &str) -> ErrorCodeExplanation {
    let norm = code.trim().to_ascii_uppercase();
    match norm.as_str() {
        "HTTP_429" | "RATE_LIMIT" | "ERR_RATE_LIMIT" => ErrorCodeExplanation {
            plain_title: "Provider rate limit reached",
            what_happened: "Your AI provider temporarily paused requests because too many tokens or calls arrived in one minute.",
            how_to_fix: "Wait 30-60 seconds, enable automatic model fallback, or increase your provider tier quota.",
            default_source: ErrorCodeSource::Provider,
            default_severity: ErrorSeverity::Medium,
            default_stage: CrashStage::ProviderTransport,
            default_retryable: true,
        },
        "HTTP_401" | "AUTH_INVALID_KEY" | "ERR_AUTH" => ErrorCodeExplanation {
            plain_title: "API key or sign-in rejected",
            what_happened: "The provider or MEOW/ACC rejected your credentials because the key is missing, expired, or revoked.",
            how_to_fix: "Rotate your API key in your provider console or mint a fresh scoped token in Account -> API Tokens.",
            default_source: ErrorCodeSource::Auth,
            default_severity: ErrorSeverity::Critical,
            default_stage: CrashStage::AuthHandshake,
            default_retryable: false,
        },
        "HTTP_402" | "HTTP_402_BUDGET" | "ERR_BILLING_EXHAUSTED" | "INSUFFICIENT_QUOTA" => ErrorCodeExplanation {
            plain_title: "Provider billing credit exhausted",
            what_happened: "Your provider account ran out of prepaid balance or hit its monthly spend cap.",
            how_to_fix: "Top up credits in your provider billing dashboard or raise your workspace budget limit in Ops -> Budgets.",
            default_source: ErrorCodeSource::Provider,
            default_severity: ErrorSeverity::Critical,
            default_stage: CrashStage::ProviderTransport,
            default_retryable: false,
        },
        "HTTP_403" | "AUTH_FORBIDDEN" | "SEAT_SUSPENDED" => ErrorCodeExplanation {
            plain_title: "Permission or seat access blocked",
            what_happened: "Your token lacks the required permission scope, or your workspace seat is currently suspended.",
            how_to_fix: "Check token scopes in Account -> API Tokens or ask your workspace owner to reactivate your seat.",
            default_source: ErrorCodeSource::Auth,
            default_severity: ErrorSeverity::High,
            default_stage: CrashStage::AuthHandshake,
            default_retryable: false,
        },
        "HTTP_400" | "HTTP_400_CONTRACT" | "HTTP_422" | "ERR_CONTRACT" => ErrorCodeExplanation {
            plain_title: "Model rejected request format",
            what_happened: "A tool schema, parameter, or message structure did not match what the provider API expects.",
            how_to_fix: "Update your coding harness to the latest build, or switch away from unsupported experimental tool flags.",
            default_source: ErrorCodeSource::Provider,
            default_severity: ErrorSeverity::High,
            default_stage: CrashStage::PromptAssembly,
            default_retryable: false,
        },
        "HTTP_500" | "HTTP_502" | "HTTP_503" | "HTTP_504" | "HTTP_5XX" => ErrorCodeExplanation {
            plain_title: "AI provider server outage",
            what_happened: "The upstream AI provider returned an internal server error while generating your turn.",
            how_to_fix: "Retry the turn or check MEOW/ACC CreditWatch to see if the provider has an active degradation.",
            default_source: ErrorCodeSource::Provider,
            default_severity: ErrorSeverity::High,
            default_stage: CrashStage::ProviderTransport,
            default_retryable: true,
        },
        "HTTP_529" | "PROVIDER_OVERLOADED" => ErrorCodeExplanation {
            plain_title: "AI provider temporarily overloaded",
            what_happened: "The provider's inference cluster was saturated and dropped incoming requests.",
            how_to_fix: "Configure a secondary provider route or retry after a short backoff.",
            default_source: ErrorCodeSource::Provider,
            default_severity: ErrorSeverity::Medium,
            default_stage: CrashStage::ProviderTransport,
            default_retryable: true,
        },
        "ERR_TIMEOUT" | "PROVIDER_TIMEOUT" | "STREAM_TIMEOUT" => ErrorCodeExplanation {
            plain_title: "Request timed out waiting for response",
            what_happened: "The model or network took longer than your timeout ceiling before sending tokens back.",
            how_to_fix: "Trim huge files out of context, verify your network stability, or use a faster model for quick edits.",
            default_source: ErrorCodeSource::Transport,
            default_severity: ErrorSeverity::High,
            default_stage: CrashStage::ProviderTransport,
            default_retryable: true,
        },
        "ERR_NETWORK" | "ERR_STREAM_RESET" | "CONNECTION_RESET" => ErrorCodeExplanation {
            plain_title: "Network stream disconnected mid-turn",
            what_happened: "The live connection dropped before the AI finished streaming its response.",
            how_to_fix: "Check VPN, proxy, or Wi-Fi handoffs and resume the session from the last safe checkpoint.",
            default_source: ErrorCodeSource::Transport,
            default_severity: ErrorSeverity::Medium,
            default_stage: CrashStage::StreamDecode,
            default_retryable: true,
        },
        "ERR_CONTEXT_OVERFLOW" | "CONTEXT_LENGTH_EXCEEDED" => ErrorCodeExplanation {
            plain_title: "Conversation exceeded model memory limit",
            what_happened: "Your session accumulated more prompt tokens than the selected model's maximum context window.",
            how_to_fix: "Run session compaction or start a clean session focused on the current task.",
            default_source: ErrorCodeSource::Runtime,
            default_severity: ErrorSeverity::High,
            default_stage: CrashStage::Compaction,
            default_retryable: false,
        },
        "KV_PREFIX_DRIFT" | "PREFIX_CACHE_DRIFT" => ErrorCodeExplanation {
            plain_title: "Prompt cache invalidated mid-session",
            what_happened: "Something changed near the top of your prompt, forcing the provider to re-read the full context at full price.",
            how_to_fix: "Keep system instructions and pinned files stable during a session to preserve 60-90% cache discounts.",
            default_source: ErrorCodeSource::Runtime,
            default_severity: ErrorSeverity::Low,
            default_stage: CrashStage::PromptAssembly,
            default_retryable: true,
        },
        "TOOL_EXIT_137" | "TOOL_EXIT_137_OOM" | "SIGKILL_OOM" => ErrorCodeExplanation {
            plain_title: "Local command killed (out of memory)",
            what_happened: "The operating system or sandbox terminated a running build or test command with exit code 137 (OOM).",
            how_to_fix: "Run narrower test targets instead of the whole workspace, or raise the memory limit for your build runner.",
            default_source: ErrorCodeSource::Sandbox,
            default_severity: ErrorSeverity::Critical,
            default_stage: CrashStage::SandboxRuntime,
            default_retryable: false,
        },
        "TOOL_EXIT_127" | "CMD_NOT_FOUND" => ErrorCodeExplanation {
            plain_title: "Required CLI tool not found in PATH",
            what_happened: "The agent tried to run a local binary or script that is not installed in your shell environment.",
            how_to_fix: "Install the missing CLI dependency or ensure your shell PATH exports it to the coding harness.",
            default_source: ErrorCodeSource::Tool,
            default_severity: ErrorSeverity::Medium,
            default_stage: CrashStage::ToolExecution,
            default_retryable: false,
        },
        "TOOL_TIMEOUT" | "SANDBOX_TIMEOUT" => ErrorCodeExplanation {
            plain_title: "Local tool or test command timed out",
            what_happened: "A shell command hung or ran past the safety deadline (often an interactive prompt or watch server).",
            how_to_fix: "Pass non-interactive flags (like --yes or CI=1) and run dev servers as background daemons.",
            default_source: ErrorCodeSource::Sandbox,
            default_severity: ErrorSeverity::Medium,
            default_stage: CrashStage::SandboxRuntime,
            default_retryable: true,
        },
        "SANDBOX_DENIED" | "TOOL_PERMISSION_DENIED" => ErrorCodeExplanation {
            plain_title: "Sandbox blocked a command or file access",
            what_happened: "Safety posture blocked an unapproved write, network call, or outside-workspace path.",
            how_to_fix: "Review the requested action and approve it explicitly or adjust workspace sandbox rules if trusted.",
            default_source: ErrorCodeSource::Sandbox,
            default_severity: ErrorSeverity::Medium,
            default_stage: CrashStage::SandboxRuntime,
            default_retryable: false,
        },
        "TOOL_CMD_FAILED" | "TOOL_EXIT_1" => ErrorCodeExplanation {
            plain_title: "Local command exited with a non-zero error",
            what_happened: "A shell or tool command returned an error code during the turn (for example a failing compiler or script).",
            how_to_fix: "Inspect the command output in your terminal and resolve the build or script error before retrying.",
            default_source: ErrorCodeSource::Tool,
            default_severity: ErrorSeverity::Medium,
            default_stage: CrashStage::ToolExecution,
            default_retryable: true,
        },
        "CI_GATE_BLOCKED" | "CI_BUILD_FAILED" | "CI_TEST_FAILED" => ErrorCodeExplanation {
            plain_title: "Automated CI verification gate failed",
            what_happened: "Your edit did not pass the automatic lint, typecheck, or test gate so it was flagged before shipping.",
            how_to_fix: "Run the failing check locally (e.g. cargo test or npm run typecheck) and let the agent repair the errors.",
            default_source: ErrorCodeSource::CiGate,
            default_severity: ErrorSeverity::High,
            default_stage: CrashStage::CiGate,
            default_retryable: true,
        },
        "CAS_CONFLICT" | "CAS_SNAPSHOT_FAILED" => ErrorCodeExplanation {
            plain_title: "Safe checkpoint snapshot hit a file conflict",
            what_happened: "A file changed on disk while the agent was saving or restoring a rollback checkpoint.",
            how_to_fix: "Save open editor tabs and re-read modified files before applying the next edit.",
            default_source: ErrorCodeSource::Cas,
            default_severity: ErrorSeverity::Medium,
            default_stage: CrashStage::CasCheckpoint,
            default_retryable: true,
        },
        "MCP_SESSION_EXPIRED" | "MCP_DISCONNECTED" => ErrorCodeExplanation {
            plain_title: "External MCP harness session disconnected",
            what_happened: "Your coding tool's MCP telemetry bridge lost its session handshake with MEOW/ACC.",
            how_to_fix: "Reload the MCP server in your editor settings to establish a fresh session automatically.",
            default_source: ErrorCodeSource::Mcp,
            default_severity: ErrorSeverity::Medium,
            default_stage: CrashStage::McpBridge,
            default_retryable: true,
        },
        "TURN_EXEC_FAILED" | "SESSION_CRASHED" => ErrorCodeExplanation {
            plain_title: "Coding turn ended unexpectedly",
            what_happened: "A coding turn exited with a failed outcome before completing its requested work.",
            how_to_fix: "Inspect the session timeline below to see the exact stage and model involved, then retry or undo.",
            default_source: ErrorCodeSource::Runtime,
            default_severity: ErrorSeverity::High,
            default_stage: CrashStage::Unknown,
            default_retryable: true,
        },
        _ => ErrorCodeExplanation {
            plain_title: "Runtime diagnostic error code",
            what_happened: "Your harness reported a non-zero error code during a coding session.",
            how_to_fix: "Check the affected session below, verify the tool or provider logs, and mark this code addressed once resolved.",
            default_source: ErrorCodeSource::Runtime,
            default_severity: ErrorSeverity::Medium,
            default_stage: CrashStage::Unknown,
            default_retryable: true,
        },
    }
}
