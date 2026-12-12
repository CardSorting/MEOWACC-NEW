// [LAYER: UI]
export type RankingProviderTier =
  | 'flagship'
  | 'subscription_hub'
  | 'fast_router'
  | 'local_custom';

export type RankingWireProtocol =
  | 'open_ai_responses'
  | 'open_ai_codex'
  | 'open_ai_chat'
  | 'anthropic_messages'
  | 'gemini_native'
  | 'local_open_ai'
  | 'custom_open_ai';

export interface RankingProviderAccent {
  /** Primary brand hex used in Market Share bars, charts, and pills. */
  colorHex: string;
  /** Subtle dark-plate surface tint for monogram badges. */
  bg: string;
  /** Tinted 1px border harmonized with Ink Dissection Plates. */
  border: string;
  /** High-contrast foreground ink for the monogram mark. */
  text: string;
}

export interface RankingModelGuide {
  /** Canonical upstream model slug (e.g. "gpt-6-luna", "claude-sonnet-5.5"). */
  id: string;
  /** Human-friendly display name shown alongside the canonical slug. */
  label: string;
  /** Short role cue (e.g. "Balanced Frontier", "Agentic Coding", "Subscription"). */
  role: string;
  /** Plain-English guidance on where this model shines in HEAV3NS-MICRO. */
  summary: string;
  /** Known model slug aliases normalized to `id`. */
  aliases?: string[];
  /** Nominal context window in tokens. */
  contextWindowTokens: number;
}

export interface RankingProviderGuide {
  id: string;
  displayName: string;
  monogram: string;
  accent: RankingProviderAccent;
  tier: RankingProviderTier;
  wireProtocol: RankingWireProtocol;
  isLocal: boolean;
  bestFor: string;
  billingHint: string;
  docsUrl: string;
  aliases: string[];
  models: RankingModelGuide[];
}

export interface RankingProviderModule {
  readonly id: string;
  readonly displayName: string;
  guide(): RankingProviderGuide;
}

export interface ResolvedRankingModel {
  providerId: string;
  providerDisplayName: string;
  providerMonogram: string;
  providerAccent: RankingProviderAccent;
  providerTier: RankingProviderTier;
  wireProtocol: RankingWireProtocol;
  isLocal: boolean;
  billingHint: string;
  modelId: string;
  modelLabel: string;
  modelRole: string;
  modelSummary: string;
  contextWindowTokens: number;
  isCatalogModel: boolean;
}

export interface RankingProviderDirectoryEntry {
  guide: RankingProviderGuide;
  observedTurns: number;
  observedModels: number;
  verifiedShipShare: number;
  rawTokenShare: number;
  shareIllusionDelta: number;
  active: boolean;
}

export interface RankingProviderGroup {
  tier: RankingProviderTier;
  title: string;
  shortLabel: string;
  subtitle: string;
  providers: RankingProviderDirectoryEntry[];
}
