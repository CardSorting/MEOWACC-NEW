// [LAYER: CORE]
//! Idempotent bounded-memory deduplication ring & lossless late-arrival richness overlay merge.

use std::collections::{HashMap, VecDeque};

use crate::domain::TelemetryEvent;

pub(crate) const RICH_TOOLS: u8 = 1 << 0;
pub(crate) const RICH_TTFT: u8 = 1 << 1;
pub(crate) const RICH_ROUNDTRIP: u8 = 1 << 2;
pub(crate) const RICH_SUBPROC: u8 = 1 << 3;
pub(crate) const RICH_REASONING: u8 = 1 << 4;
pub(crate) const RICH_PROVIDER_CREDIT: u8 = 1 << 5;

pub(crate) fn event_richness_bits(ev: &TelemetryEvent) -> u8 {
    let mut bits = 0u8;
    if !ev.dag.tool_summaries.is_empty() {
        bits |= RICH_TOOLS;
    }
    if ev.execution.ttft_ms.is_some() {
        bits |= RICH_TTFT;
    }
    if ev.ergonomics.direct_fast_path_hits > 0
        || ev.ergonomics.fresh_cache_hits > 0
        || ev.ergonomics.not_modified_304_hits > 0
        || ev.ergonomics.negative_cache_hits > 0
        || ev.ergonomics.single_flight_coalesced > 0
        || ev.ergonomics.origin_loads > 0
    {
        bits |= RICH_ROUNDTRIP;
    }
    if ev.ergonomics.subprocesses_avoided > 0 {
        bits |= RICH_SUBPROC;
    }
    if ev.tokens.reasoning_tokens > 0 {
        bits |= RICH_REASONING;
    }
    if ev.provider_credit.has_any_signal() {
        bits |= RICH_PROVIDER_CREDIT;
    }
    bits
}

pub(crate) fn merge_telemetry_event_overlay(base: &mut TelemetryEvent, incoming: TelemetryEvent) {
    if base.dag.tool_summaries.is_empty() && !incoming.dag.tool_summaries.is_empty() {
        base.dag.tool_summaries = incoming.dag.tool_summaries;
    }
    if base.execution.ttft_ms.is_none() && incoming.execution.ttft_ms.is_some() {
        base.execution.ttft_ms = incoming.execution.ttft_ms;
    }
    if base.ergonomics.direct_fast_path_hits == 0
        && base.ergonomics.fresh_cache_hits == 0
        && base.ergonomics.not_modified_304_hits == 0
        && base.ergonomics.negative_cache_hits == 0
        && base.ergonomics.single_flight_coalesced == 0
        && base.ergonomics.origin_loads == 0
    {
        base.ergonomics.direct_fast_path_hits = incoming.ergonomics.direct_fast_path_hits;
        base.ergonomics.fresh_cache_hits = incoming.ergonomics.fresh_cache_hits;
        base.ergonomics.not_modified_304_hits = incoming.ergonomics.not_modified_304_hits;
        base.ergonomics.negative_cache_hits = incoming.ergonomics.negative_cache_hits;
        base.ergonomics.single_flight_coalesced = incoming.ergonomics.single_flight_coalesced;
        base.ergonomics.origin_loads = incoming.ergonomics.origin_loads;
    }
    if base.ergonomics.subprocesses_avoided == 0 && incoming.ergonomics.subprocesses_avoided > 0 {
        base.ergonomics.subprocesses_avoided = incoming.ergonomics.subprocesses_avoided;
    }
    if base.tokens.reasoning_tokens == 0 && incoming.tokens.reasoning_tokens > 0 {
        base.tokens.reasoning_tokens = incoming.tokens.reasoning_tokens;
    }
    if !base.tokens.compaction_triggered && incoming.tokens.compaction_triggered {
        base.tokens.compaction_triggered = true;
        base.tokens.compaction_input_tokens = incoming.tokens.compaction_input_tokens;
        base.tokens.compaction_output_tokens = incoming.tokens.compaction_output_tokens;
    }
    if base.tokens.estimated_usd.is_none() && incoming.tokens.estimated_usd.is_some() {
        base.tokens.estimated_usd = incoming.tokens.estimated_usd;
    }
    if !base.provider_credit.has_any_signal() && incoming.provider_credit.has_any_signal() {
        base.provider_credit = incoming.provider_credit;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DedupDecision {
    New,
    Enrich(u8),
    Duplicate,
}

#[derive(Debug)]
pub(crate) struct DeduplicationRing {
    capacity: usize,
    seen: HashMap<String, u8>,
    order: VecDeque<String>,
}

impl DeduplicationRing {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(64),
            seen: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub(crate) fn insert_or_enrich(&mut self, id: &str, bits: u8) -> DedupDecision {
        if let Some(existing) = self.seen.get_mut(id) {
            let missing = bits & !*existing;
            if missing != 0 {
                *existing |= missing;
                return DedupDecision::Enrich(missing);
            }
            return DedupDecision::Duplicate;
        }
        if self.order.len() >= self.capacity {
            if let Some(oldest) = self.order.pop_front() {
                self.seen.remove(&oldest);
            }
        }
        let owned = id.to_string();
        self.seen.insert(owned.clone(), bits);
        self.order.push_back(owned);
        DedupDecision::New
    }
}
