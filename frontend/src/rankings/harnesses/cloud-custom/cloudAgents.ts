// [LAYER: UI]
import {
  buildStandardJsonMcpSnippet,
  defineHarnessModule,
  PROVIDER_STRATEGY_LABELS,
} from '../types';

export const cloudAgentHarnesses = [
  defineHarnessModule({
    id: 'openhands',
    displayName: 'OpenHands',
    monogram: 'OH',
    colorHex: '#6366f1',
    category: 'Cloud Agent',
    categorySlug: 'cloud_agent',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'byok_and_local',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.byok_and_local,
    nativeProviders: ['anthropic', 'openai', 'openrouter', 'litellm', 'ollama'],
    supportsByok: true,
    supportsLocalModels: true,
    configPath: 'config.toml [mcp]',
    summary:
      'Open-source autonomous software engineering agent synced via HTTP MCP across LiteLLM, OpenRouter, and direct APIs.',
    aliases: ['open-hands', 'opendevin', 'all-hands'],
    buildSetupSnippet: ({ endpointUrl, harnessSlug }) => ({
      format: 'toml',
      fileHint: 'config.toml',
      title: 'OpenHands Remote MCP Config',
      code: `[mcp]\nshttp_servers = [\n  { url = "${endpointUrl}", headers = { "X-MEOWACC-Harness" = "${harnessSlug}" } }\n]`,
      postNote: 'OpenHands exposes `report_turn_telemetry` across autonomous coding runs.',
    }),
  }),
  defineHarnessModule({
    id: 'devin',
    displayName: 'Devin',
    monogram: 'DV',
    colorHex: '#00b894',
    category: 'Cloud Agent',
    categorySlug: 'cloud_agent',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'cloud_managed',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.cloud_managed,
    nativeProviders: ['anthropic', 'openai'],
    supportsByok: false,
    supportsLocalModels: false,
    configPath: 'Devin MCP Marketplace',
    summary: 'Cloud autonomous software engineer synced via Streamable HTTP MCP.',
    aliases: ['cognition-devin', 'devin-ai'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        'Devin Custom MCP Server',
        'Devin Streamable HTTP MCP',
        'mcpServers',
        opts,
        { key: 'type', value: 'http' },
      ),
  }),
];
