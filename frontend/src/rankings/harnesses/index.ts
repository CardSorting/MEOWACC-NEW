// [LAYER: UI]
import { AI_IDE_HARNESS_MODULES } from './ai-ides';
import { CLI_AGENT_HARNESS_MODULES } from './cli-agents';
import { CLOUD_CUSTOM_HARNESS_MODULES } from './cloud-custom';
import { IDE_EXTENSION_HARNESS_MODULES } from './ide-extensions';
import { NATIVE_HARNESS_MODULES } from './native';
import type {
  HarnessMcpSetupOptions,
  HarnessMcpSetupSnippet,
  RankingHarnessGuide,
  RankingHarnessModule,
} from './types';

export * from './types';
export * from './classifier';

function normalizeHarnessLookup(raw: string): string {
  return raw
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
}

/**
 * Modular Frontend Harness Factory (1:1 mirror of Rust `RankingHarnessFactory`).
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
    if (!norm) return 'heav3ns-code';
    return this.aliases.get(norm) ?? norm;
  }

  getGuide(raw: string): RankingHarnessGuide {
    const id = this.normalizeId(raw);
    return (
      this.guides.get(id) ??
      this.guides.get('custom-mcp')!
    );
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
      bearerToken: opts.bearerToken,
    });
  }

  /**
   * 1:1 mirror of Rust `RankingHarnessFactory::infer_provider_for_harness_and_model`:
   * predicts the exact canonical upstream provider exchange from `(harness, rawProvider, model)`.
   */
  inferProviderForHarnessAndModel(
    rawHarness: string,
    rawProvider: string | undefined,
    rawModel: string,
  ): string {
    const explicit = (rawProvider ?? '').trim();
    const explicitLower = explicit.toLowerCase();
    if (
      explicit &&
      explicitLower !== 'auto' &&
      explicitLower !== 'default' &&
      explicitLower !== 'unknown' &&
      explicitLower !== 'none'
    ) {
      return explicitLower;
    }

    const harnessId = this.normalizeId(rawHarness);
    const m = rawModel.trim().toLowerCase();
    if (m.includes('/')) {
      const vendor = m.split('/')[0];
      if (vendor === 'google') return 'gemini';
      if (vendor === 'x-ai') return 'xai';
      if (vendor === 'mistralai') return 'mistral';
      if (vendor === 'meta-llama') return 'openrouter';
      if (
        ['anthropic', 'openai', 'gemini', 'deepseek', 'xai', 'mistral', 'qwen', 'cohere'].includes(
          vendor,
        )
      ) {
        return vendor;
      }
    }
    if (m.includes('claude')) return 'anthropic';
    if (m.includes('codex') || (harnessId === 'codex-cli' && m.includes('gpt'))) {
      return 'openai-codex';
    }
    if (m.includes('gpt') || /^o[0-9]/.test(m)) return 'openai';
    if (m.includes('gemini')) return 'gemini';
    if (m.includes('deepseek')) return 'deepseek';
    if (m.includes('grok')) return 'xai';
    if (m.includes('mistral') || m.includes('codestral') || m.includes('devstral')) {
      return 'mistral';
    }
    if (m.includes('qwen')) return 'qwen';
    if (m.includes('kimi')) return 'moonshot';
    if (m.includes('glm')) return 'zhipu';
    if (m.includes('llama') || m.includes(':latest')) return 'ollama';

    const guide = this.getGuide(harnessId);
    return guide.nativeProviders[0] ?? 'openrouter';
  }
}

export const rankingHarnessFactory = new RankingHarnessFactory([
  ...NATIVE_HARNESS_MODULES,
  ...CLI_AGENT_HARNESS_MODULES,
  ...AI_IDE_HARNESS_MODULES,
  ...IDE_EXTENSION_HARNESS_MODULES,
  ...CLOUD_CUSTOM_HARNESS_MODULES,
]);
