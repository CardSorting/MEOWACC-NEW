// [LAYER: UI]
import type { ProviderShareEntry } from './curatedTypes';
import { lookupWithFallback } from '../lib/uiFormatters';
import {
  AnthropicRankingModule,
  CerebrasRankingModule,
  createEcosystemRankingModules,
  CustomRankingModule,
  DeepSeekRankingModule,
  FireworksRankingModule,
  GeminiRankingModule,
  GroqRankingModule,
  LiteLlmRankingModule,
  MistralRankingModule,
  OllamaRankingModule,
  OpenAiCodexRankingModule,
  OpenAiRankingModule,
  OpenRouterRankingModule,
  TogetherRankingModule,
  XaiRankingModule,
  type RankingProviderDirectoryEntry,
  type RankingProviderGroup,
  type RankingProviderGuide,
  type RankingProviderModule,
  type RankingProviderTier,
  type RankingWireProtocol,
  type ResolvedRankingModel,
} from './providers';

const TIER_ORDER: RankingProviderTier[] = [
  'flagship',
  'subscription_hub',
  'fast_router',
  'local_custom',
];

const TIER_METADATA: Record<
  RankingProviderTier,
  { id: RankingProviderTier; title: string; shortLabel: string; subtitle: string }
> = {
  flagship: {
    id: 'flagship',
    title: 'Direct Model Labs',
    shortLabel: 'Direct Labs',
    subtitle: 'First-party lab endpoints with native prompt-cache reuse and metered billing.',
  },
  subscription_hub: {
    id: 'subscription_hub',
    title: 'Subscription Engines',
    shortLabel: 'Subscriptions',
    subtitle: 'OAuth seat-backed coding transports like OpenAI Codex with non-metered quotas.',
  },
  fast_router: {
    id: 'fast_router',
    title: 'Fast & Multi-Model Hubs',
    shortLabel: 'Fast & Hubs',
    subtitle: 'Sub-second open-weights acceleration and single-key multi-lab fallback routers.',
  },
  local_custom: {
    id: 'local_custom',
    title: 'Local & Self-Hosted',
    shortLabel: 'Local & Custom',
    subtitle: '$0/token private models on Apple Silicon, Ollama, or self-hosted LiteLLM proxies.',
  },
};

function humanizeSlug(slug: string): string {
  const trimmed = slug.trim();
  if (!trimmed) return 'Unknown Model';
  return trimmed
    .split(/[-_/]+/)
    .filter(Boolean)
    .map((part) => {
      const lower = part.toLowerCase();
      if (lower === 'gpt') return 'GPT';
      if (lower === 'o3' || lower === 'o4') return lower;
      if (lower === 'ai' || lower === 'xl') return part.toUpperCase();
      return part.charAt(0).toUpperCase() + part.slice(1);
    })
    .join(' ');
}

/**
 * Frontend `RankingProviderFactory` (mirroring `dreambees-alpha`'s `ByokProviderFactory`):
 * single canonical registry for every provider and model displayed in MEOW/ACC Rankings —
 * deterministic brand colors, monograms, tier grouping, alias normalization, and rich search.
 */
class RankingProviderFactory {
  private readonly modules = new Map<string, RankingProviderModule>();
  private readonly aliases = new Map<string, string>();
  private readonly order: string[] = [];

  constructor() {
    this.register(new OpenAiRankingModule());
    this.register(new OpenAiCodexRankingModule());
    this.register(new AnthropicRankingModule());
    this.register(new GeminiRankingModule());
    this.register(new DeepSeekRankingModule());
    this.register(new XaiRankingModule());
    this.register(new MistralRankingModule());
    this.register(new OpenRouterRankingModule());
    this.register(new GroqRankingModule());
    this.register(new CerebrasRankingModule());
    this.register(new TogetherRankingModule());
    this.register(new FireworksRankingModule());
    this.register(new OllamaRankingModule());
    this.register(new LiteLlmRankingModule());
    for (const mod of createEcosystemRankingModules()) {
      this.register(mod);
    }
    this.register(new CustomRankingModule());
  }

  register(provider: RankingProviderModule): void {
    const id = provider.id.trim().toLowerCase();
    if (!this.modules.has(id)) {
      this.order.push(id);
    }
    this.modules.set(id, provider);
    this.aliases.set(id, id);
    const guide = provider.guide();
    for (const alias of guide.aliases) {
      this.aliases.set(alias.trim().toLowerCase(), id);
    }
  }

  normalizeProviderId(rawProvider: string): string {
    const cleaned = rawProvider.trim().toLowerCase();
    if (!cleaned) return 'custom';
    return this.aliases.get(cleaned) ?? cleaned;
  }

  get(providerId: string): RankingProviderModule {
    return lookupWithFallback(this.modules, this.normalizeProviderId(providerId), 'custom');
  }

  getGuide(providerId: string): RankingProviderGuide {
    const normalized = this.normalizeProviderId(providerId);
    const known = this.modules.get(normalized);
    if (known) {
      return known.guide();
    }
    const fallback = this.modules.get('custom')!.guide();
    const monogram =
      normalized
        .replace(/[^a-z0-9]/gi, '')
        .slice(0, 2)
        .toUpperCase() || 'CU';
    return {
      ...fallback,
      id: normalized,
      displayName: humanizeSlug(normalized),
      monogram,
    };
  }

  resolveModel(providerId: string, modelId: string): ResolvedRankingModel {
    const guide = this.getGuide(providerId);
    const cleanModel = modelId.trim();
    const lowerModel = cleanModel.toLowerCase();
    const matched = guide.models.find(
      (m) =>
        m.id.toLowerCase() === lowerModel ||
        (m.aliases ?? []).some((a) => a.toLowerCase() === lowerModel),
    );
    return {
      providerId: guide.id,
      providerDisplayName: guide.displayName,
      providerMonogram: guide.monogram,
      providerAccent: guide.accent,
      providerTier: guide.tier,
      wireProtocol: guide.wireProtocol,
      isLocal: guide.isLocal,
      billingHint: guide.billingHint,
      modelId: matched ? matched.id : cleanModel,
      modelLabel: matched ? matched.label : humanizeSlug(cleanModel),
      modelRole: matched ? matched.role : guide.isLocal ? 'Local Model' : 'Observed Model',
      modelSummary: matched
        ? matched.summary
        : `Measured directly from HEAV3NS-MICRO turns routed through ${guide.displayName}.`,
      contextWindowTokens: matched ? matched.contextWindowTokens : 128_000,
      isCatalogModel: Boolean(matched),
    };
  }

  providerColor(providerId: string): string {
    return this.getGuide(providerId).accent.colorHex;
  }

  tierMeta(tier: RankingProviderTier) {
    return TIER_METADATA[tier];
  }

  allTiers() {
    return TIER_ORDER.map((t) => TIER_METADATA[t]);
  }

  registeredCount(): number {
    return this.order.filter((id) => id !== 'custom').length;
  }

  catalogGuides(): RankingProviderGuide[] {
    return this.order
      .filter((id) => id !== 'custom')
      .map((id) => this.modules.get(id)!.guide());
  }

  /**
   * Joins the factory's registered provider modules with live observed `ProviderShareEntry[]`
   * telemetry and groups them by workflow tier.
   */
  groupDirectoryByTier(
    observedProviders: ProviderShareEntry[],
    tierFilter: 'all' | RankingProviderTier = 'all',
    query = '',
  ): RankingProviderGroup[] {
    const needle = query.trim().toLowerCase();
    const shareById = new Map<string, ProviderShareEntry>();
    for (const entry of observedProviders) {
      shareById.set(this.normalizeProviderId(entry.provider), entry);
    }

    const seen = new Set<string>();
    const allEntries: RankingProviderDirectoryEntry[] = [];

    for (const guide of this.catalogGuides()) {
      seen.add(guide.id);
      const observed = shareById.get(guide.id);
      allEntries.push({
        guide,
        observedTurns: observed?.turns ?? 0,
        observedModels: observed?.model_count ?? 0,
        verifiedShipShare: observed?.verified_ship_share ?? 0,
        rawTokenShare: observed?.raw_token_share ?? 0,
        shareIllusionDelta: observed?.share_illusion_delta ?? 0,
        active: Boolean(observed && observed.turns > 0),
      });
    }

    for (const observed of observedProviders) {
      const norm = this.normalizeProviderId(observed.provider);
      if (seen.has(norm)) continue;
      seen.add(norm);
      const guide = this.getGuide(norm);
      allEntries.push({
        guide,
        observedTurns: observed.turns,
        observedModels: observed.model_count,
        verifiedShipShare: observed.verified_ship_share,
        rawTokenShare: observed.raw_token_share,
        shareIllusionDelta: observed.share_illusion_delta,
        active: observed.turns > 0,
      });
    }

    const buckets = new Map<RankingProviderTier, RankingProviderDirectoryEntry[]>();
    for (const tier of TIER_ORDER) {
      buckets.set(tier, []);
    }

    for (const item of allEntries) {
      if (tierFilter !== 'all' && item.guide.tier !== tierFilter) continue;
      if (needle) {
        const hay = [
          item.guide.id,
          item.guide.displayName,
          item.guide.bestFor,
          item.guide.billingHint,
          ...item.guide.aliases,
          ...item.guide.models.flatMap((m) => [m.id, m.label, m.role]),
        ]
          .join(' ')
          .toLowerCase();
        if (!hay.includes(needle)) continue;
      }
      buckets.get(item.guide.tier)?.push(item);
    }

    const groups: RankingProviderGroup[] = [];
    for (const tier of TIER_ORDER) {
      const items = buckets.get(tier) ?? [];
      if (items.length === 0) continue;
      // Show active telemetry providers first within each tier
      items.sort((a, b) => {
        if (a.active !== b.active) return a.active ? -1 : 1;
        return b.observedTurns - a.observedTurns;
      });
      const meta = TIER_METADATA[tier];
      groups.push({
        tier,
        title: meta.title,
        shortLabel: meta.shortLabel,
        subtitle: meta.subtitle,
        providers: items,
      });
    }
    return groups;
  }

  matchesModelSearch(
    row: { provider: string; model: string; archetype?: string; take_home?: string },
    query: string,
  ): boolean {
    const needle = query.trim().toLowerCase();
    if (!needle) return true;
    const resolved = this.resolveModel(row.provider, row.model);
    const hay = [
      row.provider,
      row.model,
      resolved.providerId,
      resolved.providerDisplayName,
      resolved.providerMonogram,
      resolved.billingHint,
      resolved.modelId,
      resolved.modelLabel,
      resolved.modelRole,
      resolved.modelSummary,
      row.archetype ?? '',
      row.take_home ?? '',
    ]
      .join(' ')
      .toLowerCase();
    return hay.includes(needle);
  }

  formatWireProtocol(protocol: RankingWireProtocol): string {
    switch (protocol) {
      case 'open_ai_responses':
        return 'OpenAI /responses';
      case 'open_ai_codex':
        return 'Codex OAuth Responses';
      case 'open_ai_chat':
        return 'OpenAI /chat/completions';
      case 'anthropic_messages':
        return 'Anthropic /v1/messages';
      case 'gemini_native':
        return 'Gemini Native API';
      case 'local_open_ai':
        return 'Local OpenAI Server';
      case 'custom_open_ai':
        return 'Custom OpenAI Proxy';
    }
  }
}

export const rankingProviderFactory = new RankingProviderFactory();
