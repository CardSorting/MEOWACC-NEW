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
  configPath: string;
  summary: string;
  aliases: string[];
  buildSetupSnippet: (opts: HarnessMcpSetupOptions) => HarnessMcpSetupSnippet;
}

export interface RankingHarnessModule {
  readonly id: string;
  readonly displayName: string;
  guide(): RankingHarnessGuide;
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
      'Reload your harness MCP tools list. Your agent can immediately call `report_turn_telemetry` and `get_harness_rankings` with zero PII.',
  };
}
