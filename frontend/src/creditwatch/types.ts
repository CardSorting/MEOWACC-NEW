// [LAYER: UI]
/**
 * Institutional TypeScript contracts for **MEOW/ACC CreditWatch — Independent Provider Ratings Agency**
 * (`meowacc.creditwatch/v1`, methodology `CW-METH-2026.1`).
 */

import type { RankingProviderTier } from '@/rankings/providers/types';

export type CreditRatingCode =
  | 'AAA'
  | 'AA'
  | 'A'
  | 'BBB'
  | 'BB'
  | 'B'
  | 'CCC'
  | 'CC'
  | 'C'
  | 'D'
  | 'NR';

export type RatingStatus = 'active' | 'suspended' | 'withdrawn' | 'not_rated';

export type RatingOutlook = 'positive' | 'stable' | 'negative' | 'not_meaningful';

export type CreditWatchDirection = 'none' | 'positive' | 'negative' | 'developing';

export type CreditWatchCaseStatus = 'active' | 'resolved';

export type EvidenceOrigin =
  | 'observed_telemetry'
  | 'derived_indicator'
  | 'external_evidence'
  | 'analyst_judgment'
  | 'algorithmic_conclusion';

export type EvidenceSufficiency = 'insufficient' | 'preliminary' | 'moderate' | 'high';

export type PillarId =
  | 'operational_reliability'
  | 'execution_consistency'
  | 'infrastructure_resilience'
  | 'commercial_integrity'
  | 'platform_governance'
  | 'behavioral_risk';

export type PillarBand =
  | 'prime'
  | 'strong'
  | 'adequate'
  | 'constrained'
  | 'weak'
  | 'impaired'
  | 'unassessed';

export type RatingActionType =
  | 'assigned'
  | 'affirmed'
  | 'upgraded'
  | 'downgraded'
  | 'placed_under_review'
  | 'resolved_review'
  | 'outlook_changed'
  | 'suspended'
  | 'withdrawn';

export type DecisionAuthority = 'algorithmic_surveillance' | 'rating_committee';

export type PublicationKind =
  | 'credit_opinion'
  | 'rating_action_report'
  | 'credit_watch_bulletin'
  | 'periodic_credit_review'
  | 'comparative_credit_analysis';

export interface EvidenceItem {
  origin: EvidenceOrigin;
  pillar: PillarId;
  label: string;
  value: string;
  detail: string;
  observed_at_ms: number | null;
}

export interface PillarAssessment {
  pillar: PillarId;
  numeral: string;
  title: string;
  band: PillarBand;
  signal_score: number | null;
  primary_origin: EvidenceOrigin;
  contextual_role: string;
  summary: string;
  key_observations: string[];
  limitations: string[];
  evidence: EvidenceItem[];
}

export interface BehavioralPenaltyAssessment {
  severity: string;
  frequency_count: number;
  duration_buckets: number;
  materiality: string;
  recovery_status: string;
  classification: string;
  raw_notch_penalty: number;
  deduplicated_notch_penalty: number;
  correlation_dedup_note: string;
  latency_tail_ratio: number | null;
  bucket_latency_cv: number | null;
  ship_rate_swing_pct: number | null;
  drivers: string[];
}

export interface PublicationParagraph {
  heading: string;
  body: string;
  origin: EvidenceOrigin;
}

export interface RatingActionRecord {
  action_id: string;
  provider_id: string;
  provider_display_name: string;
  action_type: RatingActionType;
  authority: DecisionAuthority;
  committee_chair: string;
  methodology_version: string;
  previous_rating: CreditRatingCode;
  new_rating: CreditRatingCode;
  previous_outlook: RatingOutlook;
  new_outlook: RatingOutlook;
  creditwatch_direction: CreditWatchDirection;
  analytical_rationale: string;
  supporting_evidence: EvidenceItem[];
  triggering_events: string[];
  observation_window_start_ms: number | null;
  observation_window_end_ms: number | null;
  observed_turns: number;
  evidence_sufficiency: EvidenceSufficiency;
  confidence_assessment: string;
  decided_at_ms: number;
  publication_id: string;
  record_sha256: string;
}

export interface CreditWatchCase {
  case_id: string;
  provider_id: string;
  provider_display_name: string;
  rating_at_placement: CreditRatingCode;
  direction: CreditWatchDirection;
  status: CreditWatchCaseStatus;
  authority: DecisionAuthority;
  placed_at_ms: number;
  resolved_at_ms: number | null;
  expected_resolution_window: string;
  trigger_events: string[];
  analytical_basis: string;
  monitoring_criteria: string[];
  placement_bulletin_id: string;
  resolution_bulletin_id: string | null;
  resolution_action_id: string | null;
  resolution_summary: string | null;
}

export interface ExternalEvidenceRecord {
  evidence_id: string;
  provider_id: string;
  pillar: PillarId;
  category: string;
  severity: 'low' | 'medium' | 'high' | 'critical' | string;
  headline: string;
  detail: string;
  source_reference: string;
  submitted_by: string;
  observed_at_ms: number;
  recorded_at_ms: number;
  active: boolean;
  resolved_at_ms?: number | null;
  resolution_note?: string | null;
}

export interface CreditPublication {
  publication_id: string;
  kind: PublicationKind;
  provider_id: string | null;
  provider_display_name: string | null;
  title: string;
  subtitle: string;
  dateline: string;
  published_at_ms: number;
  methodology_version: string;
  authority: DecisionAuthority;
  rating_at_publication: CreditRatingCode | null;
  previous_rating: CreditRatingCode | null;
  outlook_at_publication: RatingOutlook | null;
  creditwatch_at_publication: CreditWatchDirection | null;
  related_action_id: string | null;
  related_case_id: string | null;
  summary: string;
  paragraphs: PublicationParagraph[];
  key_metrics: EvidenceItem[];
  disclosures: string[];
  document_sha256: string;
}

export interface ProviderTransportForensics {
  rate_limit_hits: number;
  server_error_hits: number;
  timeout_hits: number;
  network_error_hits: number;
  budget_error_hits: number;
  contract_error_hits: number;
  auth_error_hits: number;
  fallback_model_turns: number;
  provider_failover_turns: number;
  failed_primary_failover_events: number;
  rescue_failover_turns: number;
  backoff_wait_ms_total: number;
  avg_intra_turn_jitter?: number | null;
}

export interface AnalyticalSeparationNote {
  creditworthiness: string;
  operational_performance: string;
  market_sentiment: string;
  economic_productivity: string;
}

export interface ProviderCreditOpinion {
  provider_id: string;
  display_name: string;
  monogram: string;
  color_hex: string;
  tier: RankingProviderTier;
  tier_label: string;
  wire_protocol: string;
  billing_hint: string;
  is_local: boolean;
  current_rating: CreditRatingCode;
  rating_classification: string;
  grade_category: string;
  rating_definition: string;
  status: RatingStatus;
  outlook: RatingOutlook;
  creditwatch: CreditWatchDirection;
  active_creditwatch_case_id: string | null;
  authority: DecisionAuthority;
  committee_override: boolean;
  algorithmic_indicated_rating: CreditRatingCode;
  algorithmic_indicated_outlook: RatingOutlook;
  methodology_version: string;
  evidence_sufficiency: EvidenceSufficiency;
  observation_window_start_ms: number | null;
  observation_window_end_ms: number | null;
  observed_turns: number;
  active_models_count: number;
  catalog_models_count: number;
  distinct_time_buckets: number;
  rating_rationale: PublicationParagraph[];
  principal_strengths: string[];
  principal_weaknesses: string[];
  key_credit_risks: string[];
  upgrade_triggers: string[];
  downgrade_triggers: string[];
  analytical_assumptions: string[];
  evidence_limitations: string[];
  pillars: PillarAssessment[];
  behavioral_penalty: BehavioralPenaltyAssessment;
  transport_forensics?: ProviderTransportForensics;
  structural_caps_applied: string[];
  separation: AnalyticalSeparationNote;
  last_decided_at_ms: number;
  last_reviewed_at_ms: number;
  next_review_due_ms: number;
}

export interface ProviderRegistryEntry {
  provider_id: string;
  display_name: string;
  monogram: string;
  color_hex: string;
  tier: RankingProviderTier;
  tier_label: string;
  wire_protocol: string;
  billing_hint: string;
  is_local: boolean;
  observed_live: boolean;
  current_rating: CreditRatingCode;
  rating_classification: string;
  grade_category: string;
  status: RatingStatus;
  outlook: RatingOutlook;
  creditwatch: CreditWatchDirection;
  authority: DecisionAuthority;
  committee_override: boolean;
  algorithmic_indicated_rating: CreditRatingCode;
  evidence_sufficiency: EvidenceSufficiency;
  observed_turns: number;
  active_models_count: number;
  catalog_models_count: number;
  behavioral_notch_penalty: number;
  pillar_bands: Array<[PillarId, PillarBand]>;
  transport_forensics?: ProviderTransportForensics;
  external_evidence_count: number;
  active_triggers_count: number;
  last_action_type: RatingActionType | null;
  last_decided_at_ms: number;
  headline_rationale: string;
}

export interface SurveillanceTrigger {
  trigger_id: string;
  provider_id: string;
  provider_display_name: string;
  current_rating: CreditRatingCode;
  suggested_creditwatch: CreditWatchDirection;
  severity: string;
  category: string;
  pillar: PillarId;
  origin: EvidenceOrigin;
  headline: string;
  detail: string;
  metric_badge: string;
  already_on_creditwatch: boolean;
  detected_at_ms: number;
}

export interface ComparativePeerRow {
  provider_id: string;
  display_name: string;
  monogram: string;
  color_hex: string;
  tier_label: string;
  current_rating: CreditRatingCode;
  outlook: RatingOutlook;
  creditwatch: CreditWatchDirection;
  evidence_sufficiency: EvidenceSufficiency;
  observed_turns: number;
  verified_ship_rate: number;
  p50_ms: number;
  p95_ms: number;
  tail_ratio: number | null;
  behavioral_notch_penalty: number;
  strongest_pillar: PillarId;
  weakest_pillar: PillarId;
  differentiating_driver: string;
}

export interface ComparativeCreditReport {
  report_id: string;
  generated_at_ms: number;
  methodology_version: string;
  title: string;
  executive_summary: string;
  key_findings: string[];
  rating_dispersion_note: string;
  peers: ComparativePeerRow[];
  methodology_paragraphs: PublicationParagraph[];
}

export interface RatingScaleDefinition {
  code: CreditRatingCode;
  classification: string;
  grade_category: string;
  credit_rank: number;
  definition: string;
}

export interface MethodologyPillarSpec {
  pillar: PillarId;
  numeral: string;
  title: string;
  mandate: string;
  indicators: string[];
  interaction_rule: string;
}

export interface MethodologySpec {
  agency_name: string;
  motto: string;
  version: string;
  effective_date: string;
  thesis: string;
  governance_statement: string;
  rating_scale: RatingScaleDefinition[];
  pillars: MethodologyPillarSpec[];
  non_linear_rules: string[];
  behavioral_penalty_rules: string[];
  evidence_integrity_rules: string[];
  separation_of_concepts: AnalyticalSeparationNote;
}

export interface CreditTransitionSummary {
  total_assignments: number;
  total_affirmations: number;
  total_upgrades: number;
  total_downgrades: number;
  total_suspensions: number;
  total_withdrawals: number;
  rising_stars_count: number;
  fallen_angels_count: number;
  net_drift_notches: number;
}

export interface AgencyDistributionStats {
  total_providers: number;
  rated_providers: number;
  investment_grade_count: number;
  speculative_grade_count: number;
  default_count: number;
  not_rated_count: number;
  active_creditwatch_count: number;
  positive_outlook_count: number;
  negative_outlook_count: number;
  total_rating_actions: number;
  total_publications: number;
  external_evidence_count: number;
  surveillance_triggers_count: number;
  rating_counts: Array<[string, number]>;
  transitions?: CreditTransitionSummary;
}

export interface CreditWatchOverviewResponse {
  schema: string;
  agency_name: string;
  motto: string;
  methodology_version: string;
  generated_at_ms: number;
  observed_turns_total: number;
  stats: AgencyDistributionStats;
  registry: ProviderRegistryEntry[];
  active_creditwatch: CreditWatchCase[];
  resolved_creditwatch: CreditWatchCase[];
  recent_actions: RatingActionRecord[];
  publications: CreditPublication[];
  surveillance_triggers: SurveillanceTrigger[];
  external_evidence: ExternalEvidenceRecord[];
  comparative: ComparativeCreditReport;
  methodology: MethodologySpec;
}

export interface ProviderCreditProfileResponse {
  schema: string;
  generated_at_ms: number;
  opinion: ProviderCreditOpinion;
  actions: RatingActionRecord[];
  creditwatch_cases: CreditWatchCase[];
  publications: CreditPublication[];
  external_evidence: ExternalEvidenceRecord[];
  surveillance_triggers: SurveillanceTrigger[];
}

export interface CommitteeActionPayload {
  provider_id: string;
  action_type: RatingActionType;
  new_rating?: CreditRatingCode;
  new_outlook?: RatingOutlook;
  committee_chair?: string;
  rationale: string;
  triggering_events?: string[];
  analyst_notes?: string;
}

export interface PlaceCreditWatchPayload {
  provider_id: string;
  direction: Exclude<CreditWatchDirection, 'none'>;
  analytical_basis: string;
  trigger_events?: string[];
  monitoring_criteria?: string[];
  expected_resolution_window?: string;
  initiated_by?: string;
}

export interface ResolveCreditWatchPayload {
  resolution_summary: string;
  resulting_action_type?: string;
  resulting_rating?: CreditRatingCode;
  resulting_outlook?: RatingOutlook;
  committee_chair?: string;
}

export interface SubmitExternalEvidencePayload {
  provider_id: string;
  pillar: PillarId;
  category: string;
  severity: 'low' | 'medium' | 'high' | 'critical';
  headline: string;
  detail: string;
  source_reference?: string;
  submitted_by?: string;
}

export interface RunPeriodicReviewPayload {
  provider_id?: string;
  reviewer?: string;
  apply_algorithmic_actions?: boolean;
}

export interface ResolveExternalEvidencePayload {
  resolution_note: string;
  resolved_by?: string;
}

export interface ReleaseOverridePayload {
  provider_id: string;
  committee_chair?: string;
  rationale?: string;
}
