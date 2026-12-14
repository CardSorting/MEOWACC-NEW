// [LAYER: DOMAIN]
//! Pure 6-pillar telemetry domain model, Zero-PII privacy firewall, and GLXB v1/v2/v3 shard codec.

pub mod codec;
pub mod curated;
pub mod entitlement;
pub mod harnesses;
pub mod market;
pub mod privacy;
pub mod providers;
pub mod session_insights;
pub mod types;

pub use self::codec::{
    decode_jsonb_shard, decode_jsonb_shard_with_budget, encode_compressed_jsonb_shard,
    encode_jsonb_shard, encode_telemetry_shard_v3, inspect_glxb_header, shard_index_for_id,
    shard_key_for_partition, time_bucket_for_ms, GlxbHeader, FLAG_KEY_INTERNED, GLXB_V3_HEADER_LEN,
};
pub use self::curated::*;
pub use self::entitlement::{
    clamp_window_for_tier, redact_economics_for_public_tape, redact_ranking_for_public_tape,
    redact_trends_for_public_tape, DataTier, EntitlementInfo, PublicLatencySummary,
    PublicModelRankingEntry, PublicModelRunEconomics, PublicOrgEconomicsResponse,
    PublicTelemetryTrendsResponse,
};
pub use self::harnesses::{
    classify_harness, classify_provider_and_model, extract_os_and_arch, extract_semver_from_token,
    global_ranking_harness_factory, infer_billing_kind, is_placeholder_harness, sanitize_api_host,
    HarnessCandidateMatch, HarnessCategory, HarnessClassification, HarnessClassificationSignals,
    HarnessClassificationSource, HarnessProviderStrategy, HarnessSyncTransport,
    IRankingHarnessAdapter, ProviderClassification, ProviderClassificationSignals,
    ProviderClassificationSource, RankingHarnessDescriptor, RankingHarnessFactory, ResolvedHarness,
};
pub use self::market::*;
pub use self::privacy::{
    is_placeholder_provider_or_model, validate_canonical_error_code, validate_session_diagnostics,
    validate_zero_pii_event,
};
pub use self::providers::*;
pub use self::session_insights::*;
pub use self::types::*;
