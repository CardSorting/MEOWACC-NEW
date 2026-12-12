// [LAYER: UI]
import {
  buildStandardJsonMcpSnippet,
  defineHarnessModule,
  PROVIDER_STRATEGY_LABELS,
} from '../types';

export const customMcpHarness = defineHarnessModule({
  id: 'custom-mcp',
  displayName: 'Custom MCP Harness',
  monogram: 'MC',
  colorHex: '#64748b',
  category: 'Custom MCP',
  categorySlug: 'custom_mcp',
  syncTransport: 'MCP Streamable HTTP',
  providerStrategy: 'multi_provider_router',
  providerStrategyLabel: PROVIDER_STRATEGY_LABELS.multi_provider_router,
  nativeProviders: ['openrouter', 'openai', 'anthropic', 'gemini', 'ollama'],
  supportsByok: true,
  supportsLocalModels: true,
  configPath: 'https://meowacc.com/mcp',
  summary: 'Any bespoke in-house, CI, or open-source coding agent speaking MCP 2025-03-26.',
  aliases: ['custom', 'mcp', 'custom_mcp', 'unknown-harness'],
  matchPriority: 1,
  clientSignatures: [],
  extensionIds: [],
  toolFingerprints: [],
  envMarkers: [],
  buildSetupSnippet: (opts) =>
    buildStandardJsonMcpSnippet(
      'Any MCP 2025-03-26 Client',
      'Generic Streamable HTTP MCP',
      'mcpServers',
      opts,
      { key: 'type', value: 'http' },
    ),
});
