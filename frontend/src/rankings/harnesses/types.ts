// [LAYER: UI]
export type HarnessCategorySlug =
  | 'native_runtime'
  | 'cli_agent'
  | 'ai_ide'
  | 'ide_extension'
  | 'cloud_agent'
  | 'custom_mcp';

export type HarnessSyncTransport =
  | 'Native GLXB v3'
  | 'MCP Streamable HTTP'
  | 'MCP Stdio Bridge';

export type HarnessProviderStrategy =
  | 'multi_provider_router'
  | 'lab_first_byok'
  | 'byok_and_local'
  | 'cloud_managed';

export const PROVIDER_STRATEGY_LABELS: Record<HarnessProviderStrategy, string> = {
  multi_provider_router: 'Multi-Provider Router',
  lab_first_byok: 'Lab-First + BYOK',
  byok_and_local: 'BYOK + Local Sovereign',
  cloud_managed: 'Cloud Managed',
};

export interface HarnessMcpSetupOptions {
  endpointUrl: string;
  harnessSlug: string;
  bearerToken?: string;
}

export interface HarnessMcpSetupSnippet {
  format: 'bash' | 'json' | 'toml' | 'yaml';
  fileHint: string;
  title: string;
  code: string;
  postNote: string;
}

export interface RankingHarnessGuide {
  id: string;
  displayName: string;
  monogram: string;
  colorHex: string;
  category: string;
  categorySlug: HarnessCategorySlug;
  syncTransport: HarnessSyncTransport;
  providerStrategy: HarnessProviderStrategy;
  providerStrategyLabel: string;
  nativeProviders: string[];
  supportsByok: boolean;
  supportsLocalModels: boolean;
  configPath: string;
  summary: string;
  aliases: string[];
  matchPriority: number;
  clientSignatures: string[];
  extensionIds: string[];
  toolFingerprints: string[];
  envMarkers: string[];
  buildSetupSnippet: (opts: HarnessMcpSetupOptions) => HarnessMcpSetupSnippet;
}

export interface RankingHarnessModule {
  readonly id: string;
  readonly displayName: string;
  guide(): RankingHarnessGuide;
}

export function defineHarnessModule(guide: RankingHarnessGuide): RankingHarnessModule {
  return {
    id: guide.id,
    displayName: guide.displayName,
    guide: () => guide,
  };
}

export function buildStandardJsonMcpSnippet(
  fileHint: string,
  title: string,
  rootKey: 'mcpServers' | 'servers' | 'context_servers',
  opts: HarnessMcpSetupOptions,
  typeField?: { key: 'type' | 'transport'; value: string },
): HarnessMcpSetupSnippet {
  const headers: Record<string, string> = {
    'X-MEOWACC-Harness': opts.harnessSlug,
  };
  if (opts.bearerToken?.trim()) {
    headers.Authorization = `Bearer ${opts.bearerToken.trim()}`;
  }
  const serverEntry: Record<string, unknown> = {
    ...(typeField ? { [typeField.key]: typeField.value } : {}),
    url: opts.endpointUrl,
    headers,
  };
  const payload = {
    [rootKey]: {
      meowacc: serverEntry,
    },
  };
  return {
    format: 'json',
    fileHint,
    title,
    code: JSON.stringify(payload, null, 2),
    postNote:
      'Reload your harness MCP tools list. Your agent can immediately call `report_turn_telemetry` (or `report_turn_batch`) with automatic harness, provider, and api_host classification.',
  };
}
