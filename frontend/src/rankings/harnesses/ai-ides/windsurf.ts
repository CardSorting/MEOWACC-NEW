// [LAYER: UI]
import { defineHarnessModule, PROVIDER_STRATEGY_LABELS } from '../types';

export const windsurfHarness = defineHarnessModule({
  id: 'windsurf',
  displayName: 'Windsurf',
  monogram: 'WS',
  colorHex: '#06b6d4',
  category: 'AI IDE',
  categorySlug: 'ai_ide',
  syncTransport: 'MCP Streamable HTTP',
  providerStrategy: 'multi_provider_router',
  providerStrategyLabel: PROVIDER_STRATEGY_LABELS.multi_provider_router,
  nativeProviders: ['anthropic', 'openai', 'gemini', 'xai', 'deepseek'],
  supportsByok: false,
  supportsLocalModels: false,
  configPath: '~/.codeium/windsurf/mcp_config.json',
  summary: 'Cascade agentic IDE synced via remote MCP server configuration across frontier cloud providers.',
  aliases: ['codeium-windsurf', 'cascade', 'windsurf-ide'],
  matchPriority: 92,
  clientSignatures: ['windsurf', 'codeium', 'cascade', 'windsurf-ide', 'codeium.com'],
  extensionIds: ['codeium.windsurf', 'codeium.codeium'],
  toolFingerprints: ['find_by_name', 'grep_search', 'write_to_file', 'run_command', 'command_status'],
  envMarkers: ['WINDSURF_SESSION', 'CODEIUM_WINDSURF'],
  buildSetupSnippet: ({ endpointUrl, harnessSlug, bearerToken }) => {
    const headers: Record<string, string> = { 'X-MEOWACC-Harness': harnessSlug };
    if (bearerToken?.trim()) headers.Authorization = `Bearer ${bearerToken.trim()}`;
    return {
      format: 'json',
      fileHint: '~/.codeium/windsurf/mcp_config.json',
      title: 'Windsurf Cascade MCP Config',
      code: JSON.stringify(
        {
          mcpServers: {
            meowacc: {
              serverUrl: endpointUrl,
              headers,
            },
          },
        },
        null,
        2,
      ),
      postNote: 'Refresh MCP servers in Windsurf Cascade Settings to activate live sync.',
    };
  },
});
