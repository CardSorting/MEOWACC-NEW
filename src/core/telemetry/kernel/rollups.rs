// [LAYER: CORE]
//! O(1) live 6-pillar telemetry rollups & fixed-memory HDR latency histograms.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::core::telemetry::kernel::dedup_and_overlay::{
    RICH_REASONING, RICH_ROUNDTRIP, RICH_SUBPROC, RICH_TOOLS, RICH_TTFT,
};
use crate::domain::{
    BillingKind, PostureKind, PrefixStabilityKind, TelemetryEvent, TurnKind, TurnOutcome,
};
use crate::plumbing::HdrHistogram;

#[derive(Debug, Default)]
pub(crate) struct CategoryAccum {
    pub(crate) turns: u64,
    pub(crate) verified_shipped_turns: u64,
    pub(crate) turn_latency: HdrHistogram,
    pub(crate) model_shipped: HashMap<String, u64>,
}

#[derive(Debug, Default)]
pub(crate) struct ToolAccum {
    pub(crate) calls: u64,
    pub(crate) successes: u64,
    pub(crate) denied: u64,
    pub(crate) truncated: u64,
    pub(crate) total_duration_ms: u64,
    pub(crate) max_duration_ms: u64,
}

#[derive(Debug, Default)]
pub(crate) struct ModelAccum {
    pub(crate) turns: u64,
    pub(crate) completed_turns: u64,
    pub(crate) verified_shipped_turns: u64,
    pub(crate) ci_gate_ran: u64,
    pub(crate) ci_gate_passed: u64,
    pub(crate) turn_latency: HdrHistogram,
    pub(crate) ttft_latency: HdrHistogram,
    pub(crate) total_duration_ms: u64,
    pub(crate) total_llm_wait_ms: u64,
    pub(crate) total_tool_exec_ms: u64,
    pub(crate) total_cas_ms: u64,
    pub(crate) total_approval_wait_ms: u64,
    pub(crate) total_llm_rounds: u64,
    pub(crate) total_max_parallel_tools: u64,
    pub(crate) total_coalesced_reads: u64,
    pub(crate) total_prompt_tokens: u64,
    pub(crate) total_cached_prompt_tokens: u64,
    pub(crate) total_completion_tokens: u64,
    pub(crate) total_reasoning_tokens: u64,
    pub(crate) exact_token_turns: u64,
    pub(crate) prefix_checked_turns: u64,
    pub(crate) prefix_stable_turns: u64,
    pub(crate) prefix_drift_turns: u64,
    pub(crate) verified_lines_changed: u64,
    pub(crate) friction_events: u64,
    pub(crate) metered_usd_total: f64,
    pub(crate) local_no_bill_turns: u64,
    pub(crate) subscription_turns: u64,
    pub(crate) unknown_billing_turns: u64,
}

#[derive(Debug, Default)]
pub(crate) struct LiveTelemetryRollups {
    pub(crate) total_turns: u64,
    pub(crate) completed_turns: u64,
    pub(crate) cancelled_turns: u64,
    pub(crate) failed_turns: u64,
    pub(crate) rolled_back_turns: u64,
    pub(crate) turn_latency: HdrHistogram,
    pub(crate) ttft_latency: HdrHistogram,
    pub(crate) llm_wait_latency: HdrHistogram,
    pub(crate) tool_exec_latency: HdrHistogram,
    pub(crate) cas_latency: HdrHistogram,
    pub(crate) total_prompt_tokens: u64,
    pub(crate) total_cached_prompt_tokens: u64,
    pub(crate) total_completion_tokens: u64,
    pub(crate) total_reasoning_tokens: u64,
    pub(crate) exact_token_turns: u64,
    pub(crate) prefix_checked_turns: u64,
    pub(crate) prefix_stable_turns: u64,
    pub(crate) total_tools_run: u64,
    pub(crate) total_parallel_tool_rounds: u64,
    pub(crate) total_max_parallel_tools: u64,
    pub(crate) total_coalesced_reads: u64,
    pub(crate) total_retries: u64,
    pub(crate) total_subprocesses_avoided: u64,
    pub(crate) roundtrip_hits: u64,
    pub(crate) roundtrip_origin_loads: u64,
    pub(crate) total_stale_file_saves: u64,
    pub(crate) approvals_requested: u64,
    pub(crate) approvals_granted: u64,
    pub(crate) approvals_denied: u64,
    pub(crate) total_lane_rejections: u64,
    pub(crate) posture_ask: u64,
    pub(crate) posture_accept_edits: u64,
    pub(crate) posture_auto: u64,
    pub(crate) last_ingest_at_ms: Option<u64>,
    pub(crate) arches: BTreeSet<String>,
    pub(crate) total_verified_files_changed: u64,
    pub(crate) total_verified_lines_changed: u64,
    pub(crate) total_commands_run: u64,
    pub(crate) total_commands_sandboxed: u64,
    pub(crate) ci_gate_ran: u64,
    pub(crate) ci_gate_passed: u64,
    pub(crate) per_model: HashMap<(String, String), ModelAccum>,
    pub(crate) per_tool: HashMap<String, ToolAccum>,
    pub(crate) per_category: BTreeMap<TurnKind, CategoryAccum>,
}

impl LiveTelemetryRollups {
    pub(crate) fn record(&mut self, ev: &TelemetryEvent) {
        self.total_turns = self.total_turns.saturating_add(1);
        match ev.execution.outcome {
            TurnOutcome::Completed => self.completed_turns += 1,
            TurnOutcome::Cancelled => self.cancelled_turns += 1,
            TurnOutcome::Failed => self.failed_turns += 1,
            TurnOutcome::RolledBack => self.rolled_back_turns += 1,
            TurnOutcome::Deferred => {}
        }

        self.turn_latency.record(ev.execution.duration_ms);
        if let Some(ttft) = ev.execution.ttft_ms {
            self.ttft_latency.record(ttft);
        }
        self.llm_wait_latency.record(ev.execution.llm_wait_ms);
        self.tool_exec_latency.record(ev.execution.tool_exec_ms);
        self.cas_latency.record(ev.execution.cas_ms);

        self.total_prompt_tokens = self
            .total_prompt_tokens
            .saturating_add(ev.tokens.prompt_tokens);
        self.total_cached_prompt_tokens = self
            .total_cached_prompt_tokens
            .saturating_add(ev.tokens.cached_prompt_tokens);
        self.total_completion_tokens = self
            .total_completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
        self.total_reasoning_tokens = self
            .total_reasoning_tokens
            .saturating_add(ev.tokens.reasoning_tokens);
        if ev.tokens.tokens_exact {
            self.exact_token_turns = self.exact_token_turns.saturating_add(1);
        }

        self.prefix_checked_turns += 1;
        if matches!(
            ev.tokens.prefix_status,
            PrefixStabilityKind::PinnedInitial | PrefixStabilityKind::Stable
        ) {
            self.prefix_stable_turns += 1;
        }

        self.total_tools_run = self.total_tools_run.saturating_add(ev.dag.tools_run as u64);
        self.total_parallel_tool_rounds = self
            .total_parallel_tool_rounds
            .saturating_add(ev.dag.parallel_tool_rounds as u64);
        self.total_max_parallel_tools = self
            .total_max_parallel_tools
            .saturating_add(ev.dag.max_parallel_tools as u64);
        self.total_coalesced_reads = self
            .total_coalesced_reads
            .saturating_add(ev.dag.coalesced_reads as u64);
        self.total_retries = self.total_retries.saturating_add(ev.dag.retries as u64);

        let rt_hits = ev
            .ergonomics
            .direct_fast_path_hits
            .saturating_add(ev.ergonomics.fresh_cache_hits)
            .saturating_add(ev.ergonomics.not_modified_304_hits)
            .saturating_add(ev.ergonomics.negative_cache_hits)
            .saturating_add(ev.ergonomics.single_flight_coalesced);
        self.roundtrip_hits = self.roundtrip_hits.saturating_add(rt_hits);
        self.roundtrip_origin_loads = self
            .roundtrip_origin_loads
            .saturating_add(ev.ergonomics.origin_loads);
        self.total_subprocesses_avoided = self
            .total_subprocesses_avoided
            .saturating_add(ev.ergonomics.subprocesses_avoided);
        self.total_stale_file_saves = self
            .total_stale_file_saves
            .saturating_add(ev.ergonomics.stale_file_saves as u64);
        self.approvals_requested = self
            .approvals_requested
            .saturating_add(ev.ergonomics.approvals_requested as u64);
        self.approvals_granted = self
            .approvals_granted
            .saturating_add(ev.ergonomics.approvals_granted as u64);
        self.approvals_denied = self
            .approvals_denied
            .saturating_add(ev.ergonomics.approvals_denied as u64);
        self.total_lane_rejections = self
            .total_lane_rejections
            .saturating_add(ev.ergonomics.lane_rejections);
        match ev.ergonomics.posture {
            PostureKind::Ask => self.posture_ask += 1,
            PostureKind::AcceptEdits => self.posture_accept_edits += 1,
            PostureKind::Auto => self.posture_auto += 1,
        }
        self.last_ingest_at_ms = Some(
            self.last_ingest_at_ms
                .map_or(ev.timestamp_ms, |prev| prev.max(ev.timestamp_ms)),
        );
        let arch = ev.arch.trim();
        if !arch.is_empty() {
            self.arches.insert(arch.to_ascii_lowercase());
        }

        let ci_ok = !ev.safety.ci_gate_ran || ev.safety.ci_gate_passed;
        let verified_shipped =
            ev.execution.outcome == TurnOutcome::Completed && ci_ok && !ev.safety.cas_undo_invoked;
        let changed_lines =
            (ev.safety.lines_added as u64).saturating_add(ev.safety.lines_removed as u64);
        if verified_shipped {
            self.total_verified_files_changed = self
                .total_verified_files_changed
                .saturating_add(ev.safety.files_changed_count as u64);
            self.total_verified_lines_changed = self
                .total_verified_lines_changed
                .saturating_add(changed_lines);
        }
        self.total_commands_run = self
            .total_commands_run
            .saturating_add(ev.safety.commands_run as u64);
        self.total_commands_sandboxed = self
            .total_commands_sandboxed
            .saturating_add(ev.safety.commands_sandboxed as u64);
        if ev.safety.ci_gate_ran {
            self.ci_gate_ran += 1;
            if ev.safety.ci_gate_passed {
                self.ci_gate_passed += 1;
            }
        }

        for ts in &ev.dag.tool_summaries {
            let entry = self.per_tool.entry(ts.name.clone()).or_default();
            entry.calls = entry.calls.saturating_add(ts.calls as u64);
            entry.successes = entry.successes.saturating_add(ts.successes as u64);
            entry.denied = entry.denied.saturating_add(ts.denied as u64);
            entry.truncated = entry.truncated.saturating_add(ts.truncated as u64);
            entry.total_duration_ms = entry.total_duration_ms.saturating_add(ts.total_duration_ms);
            if ts.max_duration_ms > entry.max_duration_ms {
                entry.max_duration_ms = ts.max_duration_ms;
            }
        }

        let m = self
            .per_model
            .entry((ev.provider.clone(), ev.model.clone()))
            .or_default();
        m.turns += 1;
        if ev.execution.outcome == TurnOutcome::Completed {
            m.completed_turns += 1;
            if verified_shipped {
                m.verified_shipped_turns += 1;
            }
        }
        let cat = self.per_category.entry(ev.execution.turn_kind).or_default();
        cat.turns += 1;
        cat.turn_latency.record(ev.execution.duration_ms);
        if verified_shipped {
            cat.verified_shipped_turns += 1;
            *cat.model_shipped.entry(ev.model.clone()).or_insert(0) += 1;
        }
        if ev.safety.ci_gate_ran {
            m.ci_gate_ran += 1;
            if ev.safety.ci_gate_passed {
                m.ci_gate_passed += 1;
            }
        }
        m.turn_latency.record(ev.execution.duration_ms);
        if let Some(ttft) = ev.execution.ttft_ms {
            m.ttft_latency.record(ttft);
        }
        m.total_duration_ms = m.total_duration_ms.saturating_add(ev.execution.duration_ms);
        m.total_llm_wait_ms = m.total_llm_wait_ms.saturating_add(ev.execution.llm_wait_ms);
        m.total_tool_exec_ms = m
            .total_tool_exec_ms
            .saturating_add(ev.execution.tool_exec_ms);
        m.total_cas_ms = m.total_cas_ms.saturating_add(ev.execution.cas_ms);
        m.total_approval_wait_ms = m
            .total_approval_wait_ms
            .saturating_add(ev.execution.approval_wait_ms);
        m.total_llm_rounds = m
            .total_llm_rounds
            .saturating_add(ev.execution.llm_rounds as u64);
        m.total_max_parallel_tools = m
            .total_max_parallel_tools
            .saturating_add(ev.dag.max_parallel_tools as u64);
        m.total_coalesced_reads = m
            .total_coalesced_reads
            .saturating_add(ev.dag.coalesced_reads as u64);
        m.total_prompt_tokens = m
            .total_prompt_tokens
            .saturating_add(ev.tokens.prompt_tokens);
        m.total_cached_prompt_tokens = m
            .total_cached_prompt_tokens
            .saturating_add(ev.tokens.cached_prompt_tokens);
        m.total_completion_tokens = m
            .total_completion_tokens
            .saturating_add(ev.tokens.completion_tokens);
        m.total_reasoning_tokens = m
            .total_reasoning_tokens
            .saturating_add(ev.tokens.reasoning_tokens);
        if ev.tokens.tokens_exact {
            m.exact_token_turns = m.exact_token_turns.saturating_add(1);
        }
        m.prefix_checked_turns += 1;
        match ev.tokens.prefix_status {
            PrefixStabilityKind::PinnedInitial | PrefixStabilityKind::Stable => {
                m.prefix_stable_turns += 1;
            }
            PrefixStabilityKind::Drift => {
                m.prefix_drift_turns += 1;
            }
            PrefixStabilityKind::Repinned => {}
        }
        if verified_shipped {
            m.verified_lines_changed = m.verified_lines_changed.saturating_add(changed_lines);
        }

        let friction = (ev.dag.retries as u64)
            .saturating_add(ev.ergonomics.approvals_denied as u64)
            .saturating_add(ev.ergonomics.lane_rejections)
            .saturating_add(if ev.tokens.prefix_status == PrefixStabilityKind::Drift {
                1
            } else {
                0
            })
            .saturating_add(if ev.safety.cas_undo_invoked { 1 } else { 0 })
            .saturating_add(if ev.execution.outcome == TurnOutcome::Failed {
                1
            } else {
                0
            });
        m.friction_events = m.friction_events.saturating_add(friction);

        match ev.tokens.billing_kind {
            BillingKind::Metered => {
                if let Some(usd) = ev.tokens.estimated_usd {
                    m.metered_usd_total += usd;
                }
            }
            BillingKind::LocalNoBill => m.local_no_bill_turns += 1,
            BillingKind::Subscription => m.subscription_turns += 1,
            BillingKind::Unknown => m.unknown_billing_turns += 1,
        }
    }

    /// Enriches an already-counted canonical turn with strictly missing supplementary signals
    /// (Pillar 2 `tool_summaries`, `ttft_ms` histograms, or roundtrip ergonomics counters)
    /// without double-counting `total_turns`, tokens, duration, or billing.
    pub(crate) fn enrich(&mut self, ev: &TelemetryEvent, missing_bits: u8) {
        if missing_bits & RICH_TOOLS != 0 {
            for ts in &ev.dag.tool_summaries {
                let entry = self.per_tool.entry(ts.name.clone()).or_default();
                entry.calls = entry.calls.saturating_add(ts.calls as u64);
                entry.successes = entry.successes.saturating_add(ts.successes as u64);
                entry.denied = entry.denied.saturating_add(ts.denied as u64);
                entry.truncated = entry.truncated.saturating_add(ts.truncated as u64);
                entry.total_duration_ms =
                    entry.total_duration_ms.saturating_add(ts.total_duration_ms);
                if ts.max_duration_ms > entry.max_duration_ms {
                    entry.max_duration_ms = ts.max_duration_ms;
                }
            }
        }
        if missing_bits & RICH_TTFT != 0 {
            if let Some(ttft) = ev.execution.ttft_ms {
                self.ttft_latency.record(ttft);
                if let Some(m) = self
                    .per_model
                    .get_mut(&(ev.provider.clone(), ev.model.clone()))
                {
                    m.ttft_latency.record(ttft);
                }
            }
        }
        if missing_bits & RICH_ROUNDTRIP != 0 {
            let rt_hits = ev
                .ergonomics
                .direct_fast_path_hits
                .saturating_add(ev.ergonomics.fresh_cache_hits)
                .saturating_add(ev.ergonomics.not_modified_304_hits)
                .saturating_add(ev.ergonomics.negative_cache_hits)
                .saturating_add(ev.ergonomics.single_flight_coalesced);
            self.roundtrip_hits = self.roundtrip_hits.saturating_add(rt_hits);
            self.roundtrip_origin_loads = self
                .roundtrip_origin_loads
                .saturating_add(ev.ergonomics.origin_loads);
        }
        if missing_bits & RICH_SUBPROC != 0 {
            self.total_subprocesses_avoided = self
                .total_subprocesses_avoided
                .saturating_add(ev.ergonomics.subprocesses_avoided);
        }
        if missing_bits & RICH_REASONING != 0 {
            self.total_reasoning_tokens = self
                .total_reasoning_tokens
                .saturating_add(ev.tokens.reasoning_tokens);
            if let Some(m) = self
                .per_model
                .get_mut(&(ev.provider.clone(), ev.model.clone()))
            {
                m.total_reasoning_tokens = m
                    .total_reasoning_tokens
                    .saturating_add(ev.tokens.reasoning_tokens);
            }
        }
    }
}
