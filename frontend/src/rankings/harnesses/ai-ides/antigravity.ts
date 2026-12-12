// [LAYER: UI]
import {
  buildStandardJsonMcpSnippet,
  defineHarnessModule,
  PROVIDER_STRATEGY_LABELS,
} from '../types';

export const antigravityHarness = defineHarnessModule({
  id: 'antigravity',
  displayName: 'Antigravity',
  monogram: 'AG',
  colorHex: '#8b5cf6',
  category: 'AI IDE',
  categorySlug: 'ai_ide',
  syncTransport: 'MCP Streamable HTTP',
  providerStrategy: 'lab_first_byok',
  providerStrategyLabel: PROVIDER_STRATEGY_LABELS.lab_first_byok,
  nativeProviders: ['google', 'anthropic', 'openai'],
  supportsByok: true,
  supportsLocalModels: false,
  configPath: '~/.gemini/antigravity/mcp_config.json',
  summary:
    'Google DeepMind agentic IDE & CLI synced natively via MCP Streamable HTTP across Gemini and frontier partner models.',
  aliases: ['antigravity-ide', 'agy', 'agy-cli', 'google-antigravity'],
  buildSetupSnippet: (opts) =>
    buildStandardJsonMcpSnippet(
      '~/.gemini/antigravity/mcp_config.json',
      'Antigravity MCP Config',
      'mcpServers',
      opts,
      { key: 'type', value: 'http' },
    ),
});
