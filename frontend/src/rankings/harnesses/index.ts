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
}

export const rankingHarnessFactory = new RankingHarnessFactory([
  ...NATIVE_HARNESS_MODULES,
  ...CLI_AGENT_HARNESS_MODULES,
  ...AI_IDE_HARNESS_MODULES,
  ...IDE_EXTENSION_HARNESS_MODULES,
  ...CLOUD_CUSTOM_HARNESS_MODULES,
]);
