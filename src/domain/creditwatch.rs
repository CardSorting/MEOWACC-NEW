// [LAYER: DOMAIN]
//! Pure 0%-I/O institutional domain contracts for **MEOW/ACC CreditWatch** —
//! Independent Provider Ratings Agency (`meowacc.creditwatch/v1`, methodology `CW-METH-2026.1`).
//!
//! Creditworthiness is formally separated from operational telemetry, market sentiment,
//! and economic productivity. Telemetry is evidence; the methodology interprets evidence;
//! the rating is an auditable institutional opinion.

use serde::{Deserialize, Serialize};

use super::telemetry::providers::RankingProviderTier;

pub const CREDITWATCH_SCHEMA_V1: &str = "meowacc.creditwatch/v1";
pub const CREDITWATCH_METHODOLOGY_VERSION: &str = "CW-METH-2026.1";
pub const CREDITWATCH_AGENCY_NAME: &str = "MEOW/ACC CreditWatch";
pub const CREDITWATCH_MOTTO: &str = "We rate the providers that power your bags.";

/// Institutional long-term provider credit rating scale modeled after S&P / Fitch / Moody's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CreditRating {
    AAA,
    AA,
    A,
    BBB,
    BB,
    B,
    CCC,
    CC,
    C,
    D,
    NR,
}

impl CreditRating {
    pub const ALL_RATED: [Self; 10] = [
        Self::AAA,
        Self::AA,
        Self::A,
        Self::BBB,
        Self::BB,
        Self::B,
        Self::CCC,
        Self::CC,
        Self::C,
        Self::D,
    ];

    pub const ALL_INCLUDING_NR: [Self; 11] = [
        Self::AAA,
        Self::AA,
        Self::A,
        Self::BBB,
        Self::BB,
        Self::B,
        Self::CCC,
        Self::CC,
        Self::C,
        Self::D,
        Self::NR,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AAA => "AAA",
            Self::AA => "AA",
            Self::A => "A",
            Self::BBB => "BBB",
            Self::BB => "BB",
            Self::B => "B",
            Self::CCC => "CCC",
            Self::CC => "CC",
            Self::C => "C",
            Self::D => "D",
            Self::NR => "NR",
        }
    }

    pub fn parse_code(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "AAA" => Some(Self::AAA),
            "AA" => Some(Self::AA),
            "A" => Some(Self::A),
            "BBB" => Some(Self::BBB),
            "BB" => Some(Self::BB),
            "B" => Some(Self::B),
            "CCC" => Some(Self::CCC),
            "CC" => Some(Self::CC),
            "C" => Some(Self::C),
            "D" => Some(Self::D),
            "NR" => Some(Self::NR),
            _ => None,
        }
    }

    pub const fn classification(self) -> &'static str {
        match self {
            Self::AAA => "Prime",
            Self::AA => "Very Strong",
            Self::A => "Strong",
            Self::BBB => "Adequate",
            Self::BB => "Speculative",
            Self::B => "Highly Speculative",
            Self::CCC => "Substantial Risk",
            Self::CC => "Very High Risk",
            Self::C => "Near Default",
            Self::D => "Default",
            Self::NR => "Not Rated",
        }
    }

    pub const fn grade_category(self) -> &'static str {
        match self {
            Self::AAA | Self::AA | Self::A | Self::BBB => "Investment Grade",
            Self::BB | Self::B | Self::CCC | Self::CC | Self::C => "Speculative Grade",
            Self::D => "Default",
            Self::NR => "Not Rated",
        }
    }

    pub const fn is_investment_grade(self) -> bool {
        matches!(self, Self::AAA | Self::AA | Self::A | Self::BBB)
    }

    /// Higher numeric rank = stronger credit standing (`AAA = 10`, `D = 1`, `NR = 0`).
    pub const fn credit_rank(self) -> u8 {
        match self {
            Self::AAA => 10,
            Self::AA => 9,
            Self::A => 8,
            Self::BBB => 7,
            Self::BB => 6,
            Self::B => 5,
            Self::CCC => 4,
            Self::CC => 3,
            Self::C => 2,
            Self::D => 1,
            Self::NR => 0,
        }
    }

    pub const fn from_credit_rank(rank: u8) -> Self {
        match rank {
            10.. => Self::AAA,
            9 => Self::AA,
            8 => Self::A,
            7 => Self::BBB,
            6 => Self::BB,
            5 => Self::B,
            4 => Self::CCC,
            3 => Self::CC,
            2 => Self::C,
            1 => Self::D,
            0 => Self::NR,
        }
    }

    /// Moves a rated provider down by `notches` (never drops below `D`, leaves `NR` untouched).
    pub const fn downgrade_notches(self, notches: u8) -> Self {
        if matches!(self, Self::NR) {
            return Self::NR;
        }
        let next = self.credit_rank().saturating_sub(notches);
        if next < 1 {
            Self::D
        } else {
            Self::from_credit_rank(next)
        }
    }

    /// Caps a rated provider at `max_allowed` (e.g. thin-evidence ceiling or weakest-link floor).
    pub const fn cap_at(self, max_allowed: Self) -> Self {
        if matches!(self, Self::NR) || matches!(max_allowed, Self::NR) {
            return self;
        }
        if self.credit_rank() > max_allowed.credit_rank() {
            max_allowed
        } else {
            self
        }
    }

    pub const fn definition(self) -> &'static str {
        match self {
            Self::AAA => "Prime institutional creditworthiness. Demonstrates sustained operational reliability, disciplined tail-latency predictability, resilient multi-bucket continuity, transparent commercial metering, and exemplary platform governance backed by high-sufficiency evidence.",
            Self::AA => "Very Strong capacity to honor operational and commercial inference commitments. Differs from Prime peers only by minor residual latency dispersion, slight concentration exposure, or narrower evidence depth.",
            Self::A => "Strong credit standing with proven delivery reliability, though measurably more sensitive to upstream load shifts, tail-latency bursts, or periodic governance changes than AA/AAA institutions.",
            Self::BBB => "Adequate capacity to fulfill baseline inference obligations; lowest investment-grade tier. Adverse workload surges, cache prefix drift, or unresolved commercial/governance frictions could impair operational standing.",
            Self::BB => "Speculative grade. Less vulnerable in the immediate term than lower-rated venues, but faces persistent execution variance, elevated retry friction, or material commercial/governance uncertainties.",
            Self::B => "Highly Speculative. Operational delivery currently persists, yet narrow reliability margins, pronounced latency swings, or recurring anomalies create heightened vulnerability to service impairment.",
            Self::CCC => "Substantial Credit Risk. Currently vulnerable to sustained execution breakdown and dependent upon favorable infrastructure conditions or unverified operational remediation to fulfill workloads.",
            Self::CC => "Very High Risk. Severe structural weakness across reliability, behavioral predictability, or commercial integrity; high likelihood of practical execution default on production workloads.",
            Self::C => "Near Default. Imminent operational or contractual breakdown characterized by chronic failure loops, extreme uncontained latency volatility, or unresolved breaking service disruptions.",
            Self::D => "Default. Confirmed operational or commercial default observed within the active surveillance window, including prolonged delivery collapse or material breach of core inference commitments.",
            Self::NR => "Not Rated. Insufficient verifiable evidence within the observation window, active withdrawal, or pending initial CreditWatch intake. Absence of observed failures never establishes creditworthiness.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RatingStatus {
    Active,
    Suspended,
    Withdrawn,
    NotRated,
}

impl Default for RatingStatus {
    fn default() -> Self {
        Self::NotRated
    }
}

/// Forward-looking 30–90 day directional credit assessment, independent of CreditWatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RatingOutlook {
    Positive,
    Stable,
    Negative,
    NotMeaningful,
}

impl RatingOutlook {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Positive => "Positive",
            Self::Stable => "Stable",
            Self::Negative => "Negative",
            Self::NotMeaningful => "Not Meaningful",
        }
    }

    pub fn parse_code(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "positive" => Some(Self::Positive),
            "stable" => Some(Self::Stable),
            "negative" => Some(Self::Negative),
            "not_meaningful" | "nm" | "n/a" | "none" => Some(Self::NotMeaningful),
            _ => None,
        }
    }
}

impl Default for RatingOutlook {
    fn default() -> Self {
        Self::NotMeaningful
    }
}

/// Active surveillance placement — never automatically mutates the current rating.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CreditWatchDirection {
    None,
    Positive,
    Negative,
    Developing,
}

impl CreditWatchDirection {
    pub const fn label(self) -> &'static str {
        match self {
            Self::None => "Not Listed",
            Self::Positive => "CreditWatch Positive",
            Self::Negative => "CreditWatch Negative",
            Self::Developing => "CreditWatch Developing",
        }
    }

    pub fn parse_code(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "none" | "clear" | "off" => Some(Self::None),
            "positive" => Some(Self::Positive),
            "negative" => Some(Self::Negative),
            "developing" => Some(Self::Developing),
            _ => None,
        }
    }
}

impl Default for CreditWatchDirection {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CreditWatchCaseStatus {
    Active,
    Resolved,
}

/// Strict provenance classification for every analytical fact, indicator, or judgment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceOrigin {
    ObservedTelemetry,
    DerivedIndicator,
    ExternalEvidence,
    AnalystJudgment,
    AlgorithmicConclusion,
}

impl EvidenceOrigin {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ObservedTelemetry => "Directly Observed Telemetry",
            Self::DerivedIndicator => "Derived Analytical Indicator",
            Self::ExternalEvidence => "External Evidence",
            Self::AnalystJudgment => "Analyst Judgment",
            Self::AlgorithmicConclusion => "Algorithmically Generated Conclusion",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceSufficiency {
    Insufficient,
    Preliminary,
    Moderate,
    High,
}

impl EvidenceSufficiency {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Insufficient => "Insufficient (NR Gate)",
            Self::Preliminary => "Preliminary (Capped <= BBB)",
            Self::Moderate => "Moderate (Capped <= A)",
            Self::High => "High (Uncapped Institutional Depth)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PillarId {
    OperationalReliability,
    ExecutionConsistency,
    InfrastructureResilience,
    CommercialIntegrity,
    PlatformGovernance,
    BehavioralRisk,
}

impl PillarId {
    pub const ALL: [Self; 6] = [
        Self::OperationalReliability,
        Self::ExecutionConsistency,
        Self::InfrastructureResilience,
        Self::CommercialIntegrity,
        Self::PlatformGovernance,
        Self::BehavioralRisk,
    ];

    pub const fn numeral(self) -> &'static str {
        match self {
            Self::OperationalReliability => "I",
            Self::ExecutionConsistency => "II",
            Self::InfrastructureResilience => "III",
            Self::CommercialIntegrity => "IV",
            Self::PlatformGovernance => "V",
            Self::BehavioralRisk => "VI",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::OperationalReliability => "Operational Reliability",
            Self::ExecutionConsistency => "Execution Consistency",
            Self::InfrastructureResilience => "Infrastructure Resilience",
            Self::CommercialIntegrity => "Commercial Integrity",
            Self::PlatformGovernance => "Platform Governance",
            Self::BehavioralRisk => "Behavioral Risk",
        }
    }

    pub fn parse_code(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "operational_reliability" | "reliability" | "i" => Some(Self::OperationalReliability),
            "execution_consistency" | "consistency" | "ii" => Some(Self::ExecutionConsistency),
            "infrastructure_resilience" | "resilience" | "iii" => {
                Some(Self::InfrastructureResilience)
            }
            "commercial_integrity" | "commercial" | "iv" => Some(Self::CommercialIntegrity),
            "platform_governance" | "governance" | "v" => Some(Self::PlatformGovernance),
            "behavioral_risk" | "behavioral" | "vi" => Some(Self::BehavioralRisk),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PillarBand {
    Prime,
    Strong,
    Adequate,
    Constrained,
    Weak,
    Impaired,
    Unassessed,
}

impl PillarBand {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Prime => "Prime",
            Self::Strong => "Strong",
            Self::Adequate => "Adequate",
            Self::Constrained => "Constrained",
            Self::Weak => "Weak",
            Self::Impaired => "Impaired",
            Self::Unassessed => "Unassessed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceItem {
    pub origin: EvidenceOrigin,
    pub pillar: PillarId,
    pub label: String,
    pub value: String,
    pub detail: String,
    pub observed_at_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PillarAssessment {
    pub pillar: PillarId,
    pub numeral: String,
    pub title: String,
    pub band: PillarBand,
    pub signal_score: Option<f64>,
    pub primary_origin: EvidenceOrigin,
    pub contextual_role: String,
    pub summary: String,
    pub key_observations: Vec<String>,
    pub limitations: Vec<String>,
    pub evidence: Vec<EvidenceItem>,
}

/// Non-linear behavioral volatility & anomaly penalty with correlation deduplication.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BehavioralPenaltyAssessment {
    pub severity: String,
    pub frequency_count: usize,
    pub duration_buckets: usize,
    pub materiality: String,
    pub recovery_status: String,
    pub classification: String,
    pub raw_notch_penalty: u8,
    pub deduplicated_notch_penalty: u8,
    pub correlation_dedup_note: String,
    pub latency_tail_ratio: Option<f64>,
    pub bucket_latency_cv: Option<f64>,
    pub ship_rate_swing_pct: Option<f64>,
    pub drivers: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RatingActionType {
    Assigned,
    Affirmed,
    Upgraded,
    Downgraded,
    PlacedUnderReview,
    ResolvedReview,
    OutlookChanged,
    Suspended,
    Withdrawn,
}

impl RatingActionType {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Assigned => "Assigned",
            Self::Affirmed => "Affirmed",
            Self::Upgraded => "Upgraded",
            Self::Downgraded => "Downgraded",
            Self::PlacedUnderReview => "Placed Under Review",
            Self::ResolvedReview => "Review Resolved",
            Self::OutlookChanged => "Outlook Revised",
            Self::Suspended => "Suspended",
            Self::Withdrawn => "Withdrawn",
        }
    }

    pub fn parse_code(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "assigned" | "assign" => Some(Self::Assigned),
            "affirmed" | "affirm" => Some(Self::Affirmed),
            "upgraded" | "upgrade" => Some(Self::Upgraded),
            "downgraded" | "downgrade" => Some(Self::Downgraded),
            "placed_under_review" | "place_under_review" | "creditwatch" => {
                Some(Self::PlacedUnderReview)
            }
            "resolved_review" | "resolve_review" => Some(Self::ResolvedReview),
            "outlook_changed" | "change_outlook" => Some(Self::OutlookChanged),
            "suspended" | "suspend" => Some(Self::Suspended),
            "withdrawn" | "withdraw" => Some(Self::Withdrawn),
            _ => None,
        }
    }
}

/// Explicitly distinguishes automated algorithmic decisions from convened committee decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionAuthority {
    AlgorithmicSurveillance,
    RatingCommittee,
}

impl DecisionAuthority {
    pub const fn label(self) -> &'static str {
        match self {
            Self::AlgorithmicSurveillance => "Algorithmically Generated Rating Action",
            Self::RatingCommittee => "MEOW/ACC CreditWatch Rating Committee",
        }
    }

    pub const fn badge(self) -> &'static str {
        match self {
            Self::AlgorithmicSurveillance => "ALGORITHMIC ENGINE",
            Self::RatingCommittee => "RATING COMMITTEE",
        }
    }
}

/// Durable persisted current rating state for one provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderRatingState {
    pub provider_id: String,
    pub current_rating: CreditRating,
    pub status: RatingStatus,
    pub outlook: RatingOutlook,
    pub creditwatch: CreditWatchDirection,
    pub active_creditwatch_case_id: Option<String>,
    pub authority: DecisionAuthority,
    pub committee_override: bool,
    pub methodology_version: String,
    pub last_action_id: Option<String>,
    pub last_action_type: Option<RatingActionType>,
    pub last_decided_at_ms: u64,
    pub last_reviewed_at_ms: u64,
    pub next_review_due_ms: u64,
    pub observation_window_start_ms: Option<u64>,
    pub observation_window_end_ms: Option<u64>,
    pub observed_turns_at_decision: u64,
    pub evidence_sufficiency: EvidenceSufficiency,
    pub analyst_notes: Option<String>,
}

/// Immutable auditable record for every rating action ever taken.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RatingActionRecord {
    pub action_id: String,
    pub provider_id: String,
    pub provider_display_name: String,
    pub action_type: RatingActionType,
    pub authority: DecisionAuthority,
    pub committee_chair: String,
    pub methodology_version: String,
    pub previous_rating: CreditRating,
    pub new_rating: CreditRating,
    pub previous_outlook: RatingOutlook,
    pub new_outlook: RatingOutlook,
    pub creditwatch_direction: CreditWatchDirection,
    pub analytical_rationale: String,
    pub supporting_evidence: Vec<EvidenceItem>,
    pub triggering_events: Vec<String>,
    pub observation_window_start_ms: Option<u64>,
    pub observation_window_end_ms: Option<u64>,
    pub observed_turns: u64,
    pub evidence_sufficiency: EvidenceSufficiency,
    pub confidence_assessment: String,
    pub decided_at_ms: u64,
    pub publication_id: String,
    pub record_sha256: String,
}

/// Active or resolved CreditWatch surveillance case (independent of rating mutation).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditWatchCase {
    pub case_id: String,
    pub provider_id: String,
    pub provider_display_name: String,
    pub rating_at_placement: CreditRating,
    pub direction: CreditWatchDirection,
    pub status: CreditWatchCaseStatus,
    pub authority: DecisionAuthority,
    pub placed_at_ms: u64,
    pub resolved_at_ms: Option<u64>,
    pub expected_resolution_window: String,
    pub trigger_events: Vec<String>,
    pub analytical_basis: String,
    pub monitoring_criteria: Vec<String>,
    pub placement_bulletin_id: String,
    pub resolution_bulletin_id: Option<String>,
    pub resolution_action_id: Option<String>,
    pub resolution_summary: Option<String>,
}

/// Analyst-logged external evidence (governance, pricing discrepancy, SLA, outage notices).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalEvidenceRecord {
    pub evidence_id: String,
    pub provider_id: String,
    pub pillar: PillarId,
    pub category: String,
    pub severity: String,
    pub headline: String,
    pub detail: String,
    pub source_reference: String,
    pub submitted_by: String,
    pub observed_at_ms: u64,
    pub recorded_at_ms: u64,
    pub active: bool,
    #[serde(default)]
    pub resolved_at_ms: Option<u64>,
    #[serde(default)]
    pub resolution_note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublicationKind {
    CreditOpinion,
    RatingActionReport,
    CreditWatchBulletin,
    PeriodicCreditReview,
    ComparativeCreditAnalysis,
}

impl PublicationKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::CreditOpinion => "Provider Credit Opinion",
            Self::RatingActionReport => "Rating Action Report",
            Self::CreditWatchBulletin => "CreditWatch Bulletin",
            Self::PeriodicCreditReview => "Periodic Credit Review",
            Self::ComparativeCreditAnalysis => "Comparative Credit Analysis",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicationParagraph {
    pub heading: String,
    pub body: String,
    pub origin: EvidenceOrigin,
}

/// Persisted formal institutional publication generated by CreditWatch.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditPublication {
    pub publication_id: String,
    pub kind: PublicationKind,
    pub provider_id: Option<String>,
    pub provider_display_name: Option<String>,
    pub title: String,
    pub subtitle: String,
    pub dateline: String,
    pub published_at_ms: u64,
    pub methodology_version: String,
    pub authority: DecisionAuthority,
    pub rating_at_publication: Option<CreditRating>,
    pub previous_rating: Option<CreditRating>,
    pub outlook_at_publication: Option<RatingOutlook>,
    pub creditwatch_at_publication: Option<CreditWatchDirection>,
    pub related_action_id: Option<String>,
    pub related_case_id: Option<String>,
    pub summary: String,
    pub paragraphs: Vec<PublicationParagraph>,
    pub key_metrics: Vec<EvidenceItem>,
    pub disclosures: Vec<String>,
    pub document_sha256: String,
}

/// Pillar 7: Directly observed `HEAV3NS-MICRO` provider transport & failover forensics.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderTransportForensics {
    #[serde(default)]
    pub rate_limit_hits: u64,
    #[serde(default)]
    pub server_error_hits: u64,
    #[serde(default)]
    pub timeout_hits: u64,
    #[serde(default)]
    pub network_error_hits: u64,
    #[serde(default)]
    pub budget_error_hits: u64,
    #[serde(default)]
    pub contract_error_hits: u64,
    #[serde(default)]
    pub auth_error_hits: u64,
    #[serde(default)]
    pub fallback_model_turns: u64,
    #[serde(default)]
    pub provider_failover_turns: u64,
    #[serde(default)]
    pub failed_primary_failover_events: u64,
    #[serde(default)]
    pub rescue_failover_turns: u64,
    #[serde(default)]
    pub backoff_wait_ms_total: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avg_intra_turn_jitter: Option<f64>,
}

/// Separation-of-concepts reference panel keeping creditworthiness distinct from market metrics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticalSeparationNote {
    pub creditworthiness: String,
    pub operational_performance: String,
    pub market_sentiment: String,
    pub economic_productivity: String,
}

/// Live analyst-style Provider Credit Opinion assembled from observed evidence + committee state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderCreditOpinion {
    pub provider_id: String,
    pub display_name: String,
    pub monogram: String,
    pub color_hex: String,
    pub tier: RankingProviderTier,
    pub tier_label: String,
    pub wire_protocol: String,
    pub billing_hint: String,
    pub is_local: bool,
    pub current_rating: CreditRating,
    pub rating_classification: String,
    pub grade_category: String,
    pub rating_definition: String,
    pub status: RatingStatus,
    pub outlook: RatingOutlook,
    pub creditwatch: CreditWatchDirection,
    pub active_creditwatch_case_id: Option<String>,
    pub authority: DecisionAuthority,
    pub committee_override: bool,
    pub algorithmic_indicated_rating: CreditRating,
    pub algorithmic_indicated_outlook: RatingOutlook,
    pub methodology_version: String,
    pub evidence_sufficiency: EvidenceSufficiency,
    pub observation_window_start_ms: Option<u64>,
    pub observation_window_end_ms: Option<u64>,
    pub observed_turns: u64,
    pub active_models_count: usize,
    pub catalog_models_count: usize,
    pub distinct_time_buckets: usize,
    pub rating_rationale: Vec<PublicationParagraph>,
    pub principal_strengths: Vec<String>,
    pub principal_weaknesses: Vec<String>,
    pub key_credit_risks: Vec<String>,
    pub upgrade_triggers: Vec<String>,
    pub downgrade_triggers: Vec<String>,
    pub analytical_assumptions: Vec<String>,
    pub evidence_limitations: Vec<String>,
    pub pillars: Vec<PillarAssessment>,
    pub behavioral_penalty: BehavioralPenaltyAssessment,
    #[serde(default)]
    pub transport_forensics: ProviderTransportForensics,
    pub structural_caps_applied: Vec<String>,
    pub separation: AnalyticalSeparationNote,
    pub last_decided_at_ms: u64,
    pub last_reviewed_at_ms: u64,
    pub next_review_due_ms: u64,
}

/// Compact row for the official Ratings Registry table.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderRegistryEntry {
    pub provider_id: String,
    pub display_name: String,
    pub monogram: String,
    pub color_hex: String,
    pub tier: RankingProviderTier,
    pub tier_label: String,
    pub wire_protocol: String,
    pub billing_hint: String,
    pub is_local: bool,
    pub observed_live: bool,
    pub current_rating: CreditRating,
    pub rating_classification: String,
    pub grade_category: String,
    pub status: RatingStatus,
    pub outlook: RatingOutlook,
    pub creditwatch: CreditWatchDirection,
    pub authority: DecisionAuthority,
    pub committee_override: bool,
    pub algorithmic_indicated_rating: CreditRating,
    pub evidence_sufficiency: EvidenceSufficiency,
    pub observed_turns: u64,
    pub active_models_count: usize,
    pub catalog_models_count: usize,
    pub behavioral_notch_penalty: u8,
    pub pillar_bands: Vec<(PillarId, PillarBand)>,
    #[serde(default)]
    pub transport_forensics: ProviderTransportForensics,
    pub external_evidence_count: usize,
    pub active_triggers_count: usize,
    pub last_action_type: Option<RatingActionType>,
    pub last_decided_at_ms: u64,
    pub headline_rationale: String,
}

/// Real-time surveillance trigger surfaced by Market Surveillance & CreditWatch engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurveillanceTrigger {
    pub trigger_id: String,
    pub provider_id: String,
    pub provider_display_name: String,
    pub current_rating: CreditRating,
    pub suggested_creditwatch: CreditWatchDirection,
    pub severity: String,
    pub category: String,
    pub pillar: PillarId,
    pub origin: EvidenceOrigin,
    pub headline: String,
    pub detail: String,
    pub metric_badge: String,
    pub already_on_creditwatch: bool,
    pub detected_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparativePeerRow {
    pub provider_id: String,
    pub display_name: String,
    pub monogram: String,
    pub color_hex: String,
    pub tier_label: String,
    pub current_rating: CreditRating,
    pub outlook: RatingOutlook,
    pub creditwatch: CreditWatchDirection,
    pub evidence_sufficiency: EvidenceSufficiency,
    pub observed_turns: u64,
    pub verified_ship_rate: f64,
    pub p50_ms: u64,
    pub p95_ms: u64,
    pub tail_ratio: Option<f64>,
    pub behavioral_notch_penalty: u8,
    pub strongest_pillar: PillarId,
    pub weakest_pillar: PillarId,
    pub differentiating_driver: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparativeCreditReport {
    pub report_id: String,
    pub generated_at_ms: u64,
    pub methodology_version: String,
    pub title: String,
    pub executive_summary: String,
    pub key_findings: Vec<String>,
    pub rating_dispersion_note: String,
    pub peers: Vec<ComparativePeerRow>,
    pub methodology_paragraphs: Vec<PublicationParagraph>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RatingScaleDefinition {
    pub code: String,
    pub classification: String,
    pub grade_category: String,
    pub credit_rank: u8,
    pub definition: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MethodologyPillarSpec {
    pub pillar: PillarId,
    pub numeral: String,
    pub title: String,
    pub mandate: String,
    pub indicators: Vec<String>,
    pub interaction_rule: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MethodologySpec {
    pub agency_name: String,
    pub motto: String,
    pub version: String,
    pub effective_date: String,
    pub thesis: String,
    pub governance_statement: String,
    pub rating_scale: Vec<RatingScaleDefinition>,
    pub pillars: Vec<MethodologyPillarSpec>,
    pub non_linear_rules: Vec<String>,
    pub behavioral_penalty_rules: Vec<String>,
    pub evidence_integrity_rules: Vec<String>,
    pub separation_of_concepts: AnalyticalSeparationNote,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreditTransitionSummary {
    pub total_assignments: usize,
    pub total_affirmations: usize,
    pub total_upgrades: usize,
    pub total_downgrades: usize,
    pub total_suspensions: usize,
    pub total_withdrawals: usize,
    pub rising_stars_count: usize,
    pub fallen_angels_count: usize,
    pub net_drift_notches: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgencyDistributionStats {
    pub total_providers: usize,
    pub rated_providers: usize,
    pub investment_grade_count: usize,
    pub speculative_grade_count: usize,
    pub default_count: usize,
    pub not_rated_count: usize,
    pub active_creditwatch_count: usize,
    pub positive_outlook_count: usize,
    pub negative_outlook_count: usize,
    pub total_rating_actions: usize,
    pub total_publications: usize,
    pub external_evidence_count: usize,
    pub surveillance_triggers_count: usize,
    pub rating_counts: Vec<(String, usize)>,
    #[serde(default)]
    pub transitions: CreditTransitionSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditWatchOverviewResponse {
    pub schema: String,
    pub agency_name: String,
    pub motto: String,
    pub methodology_version: String,
    pub generated_at_ms: u64,
    pub observed_turns_total: u64,
    pub stats: AgencyDistributionStats,
    pub registry: Vec<ProviderRegistryEntry>,
    pub active_creditwatch: Vec<CreditWatchCase>,
    pub resolved_creditwatch: Vec<CreditWatchCase>,
    pub recent_actions: Vec<RatingActionRecord>,
    pub publications: Vec<CreditPublication>,
    pub surveillance_triggers: Vec<SurveillanceTrigger>,
    pub external_evidence: Vec<ExternalEvidenceRecord>,
    pub comparative: ComparativeCreditReport,
    pub methodology: MethodologySpec,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderCreditProfileResponse {
    pub schema: String,
    pub generated_at_ms: u64,
    pub opinion: ProviderCreditOpinion,
    pub actions: Vec<RatingActionRecord>,
    pub creditwatch_cases: Vec<CreditWatchCase>,
    pub publications: Vec<CreditPublication>,
    pub external_evidence: Vec<ExternalEvidenceRecord>,
    pub surveillance_triggers: Vec<SurveillanceTrigger>,
}

// ---------------------------------------------------------------------------
// Committee & Analyst Desk Request Contracts
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct CommitteeActionRequest {
    pub provider_id: String,
    pub action_type: String,
    pub new_rating: Option<String>,
    pub new_outlook: Option<String>,
    pub committee_chair: Option<String>,
    pub rationale: String,
    #[serde(default)]
    pub triggering_events: Vec<String>,
    pub analyst_notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlaceCreditWatchRequest {
    pub provider_id: String,
    pub direction: String,
    pub analytical_basis: String,
    #[serde(default)]
    pub trigger_events: Vec<String>,
    #[serde(default)]
    pub monitoring_criteria: Vec<String>,
    pub expected_resolution_window: Option<String>,
    pub initiated_by: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResolveCreditWatchRequest {
    pub resolution_summary: String,
    pub resulting_action_type: Option<String>,
    pub resulting_rating: Option<String>,
    pub resulting_outlook: Option<String>,
    pub committee_chair: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SubmitExternalEvidenceRequest {
    pub provider_id: String,
    pub pillar: String,
    pub category: String,
    pub severity: String,
    pub headline: String,
    pub detail: String,
    pub source_reference: Option<String>,
    pub submitted_by: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RunPeriodicReviewRequest {
    pub provider_id: Option<String>,
    pub reviewer: Option<String>,
    pub apply_algorithmic_actions: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResolveExternalEvidenceRequest {
    pub resolution_note: String,
    pub resolved_by: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseOverrideRequest {
    pub provider_id: String,
    pub committee_chair: Option<String>,
    pub rationale: Option<String>,
}
