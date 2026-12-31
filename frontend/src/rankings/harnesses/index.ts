// [LAYER: UI]
import { AI_IDE_HARNESS_MODULES } from './ai-ides';
import { lookupWithFallback } from '../../lib/uiFormatters';
import { CLI_AGENT_HARNESS_MODULES } from './cli-agents';
import { CLOUD_CUSTOM_HARNESS_MODULES } from './cloud-custom';
import { IDE_EXTENSION_HARNESS_MODULES } from './ide-extensions';
import { NATIVE_HARNESS_MODULES } from './native';
import {
  classifyProviderAndModelClient,
  type ProviderClassificationPreview,
} from './providerClassifier';
import type {
  HarnessMcpSetupOptions,
  HarnessMcpSetupSnippet,
  RankingHarnessGuide,
  RankingHarnessModule,
} from './types';

export * from './types';
export * from './classifier';
export * from './providerClassifier';

function normalizeHarnessLookup(raw: string): string {
  return raw
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
}

/**
 * Modular Frontend Harness Factory (1:1 mirror of Rust `RankingHarnessFactory`, 39 harnesses).
 */
export class RankingHarnessFactory {
  private readonly guides = new Map<string, RankingHarnessGuide>();
  private readonly aliases = new Map<string, string>();
  private readonly order: string[] = [];

  constructor(modules: RankingHarnessModule[]) {
    for (const mod of modules) {
      this.register(mod);
    }
  }

  register(mod: RankingHarnessModule): void {
    const g = mod.guide();
    if (!this.guides.has(g.id)) {
      this.order.push(g.id);
    }
    this.guides.set(g.id, g);
    this.aliases.set(normalizeHarnessLookup(g.id), g.id);
    for (const alias of g.aliases) {
      this.aliases.set(normalizeHarnessLookup(alias), g.id);
    }
  }

  normalizeId(raw: string): string {
    const norm = normalizeHarnessLookup(raw);
    if (!norm) return 'meowacc';
    return this.aliases.get(norm) ?? norm;
  }

  getGuide(raw: string): RankingHarnessGuide {
    return lookupWithFallback(this.guides, this.normalizeId(raw), 'custom-mcp');
  }

  catalogGuides(): RankingHarnessGuide[] {
    return this.order
      .map((id) => this.guides.get(id))
      .filter((g): g is RankingHarnessGuide => Boolean(g));
  }

  buildSetupSnippet(
    harnessId: string,
    opts: Omit<HarnessMcpSetupOptions, 'harnessSlug'> & { customHarnessSlug?: string },
  ): HarnessMcpSetupSnippet {
    const guide = this.getGuide(harnessId);
    const slug = opts.customHarnessSlug?.trim()
      ? normalizeHarnessLookup(opts.customHarnessSlug) || guide.id
      : guide.id;
    return guide.buildSetupSnippet({
      endpointUrl: opts.endpointUrl,
      harnessSlug: slug,
      bearerToken: opts.bearerToken?.trim() || 'YOUR_MEOWACC_TOKEN',
    });
  }

  classifyProviderForHarnessAndModel(
    rawHarness: string,
    rawProvider: string | undefined,
    rawModel: string,
    apiHost?: string,
  ): ProviderClassificationPreview {
    const harnessId = this.normalizeId(rawHarness);
    const guide = this.getGuide(harnessId);
    return classifyProviderAndModelClient({
      harnessId,
      explicitProvider: rawProvider,
      apiHost,
      rawModel,
      harnessDefaultProvider: guide.nativeProviders[0] ?? 'openrouter',
    });
  }

  inferProviderForHarnessAndModel(
    rawHarness: string,
    rawProvider: string | undefined,
    rawModel: string,
    apiHost?: string,
  ): string {
    return this.classifyProviderForHarnessAndModel(rawHarness, rawProvider, rawModel, apiHost)
      .providerId;
  }
}

export const rankingHarnessFactory = new RankingHarnessFactory([
  ...NATIVE_HARNESS_MODULES,
  ...CLI_AGENT_HARNESS_MODULES,
  ...AI_IDE_HARNESS_MODULES,
  ...IDE_EXTENSION_HARNESS_MODULES,
  ...CLOUD_CUSTOM_HARNESS_MODULES,
]);
