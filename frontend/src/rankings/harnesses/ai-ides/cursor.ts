// [LAYER: UI]
import {
  buildStandardJsonMcpSnippet,
  defineHarnessModule,
  PROVIDER_STRATEGY_LABELS,
} from '../types';

export const cursorHarness = defineHarnessModule({
  id: 'cursor',
  displayName: 'Cursor',
  monogram: 'CR',
  colorHex: '#4c73ff',
  category: 'AI IDE',
  categorySlug: 'ai_ide',
  syncTransport: 'MCP Streamable HTTP',
  providerStrategy: 'multi_provider_router',
  providerStrategyLabel: PROVIDER_STRATEGY_LABELS.multi_provider_router,
  nativeProviders: ['anthropic', 'openai', 'google', 'xai', 'deepseek'],
  supportsByok: true,
  supportsLocalModels: false,
  configPath: '.cursor/mcp.json',
  summary:
    'AI-first code editor synced via Streamable HTTP in `.cursor/mcp.json`, routing across Claude, GPT, Gemini, Grok, and DeepSeek.',
  aliases: ['cursor-ide', 'cursor-agent', 'cursor_ide'],
  buildSetupSnippet: (opts) =>
    buildStandardJsonMcpSnippet('.cursor/mcp.json', 'Cursor Streamable HTTP MCP', 'mcpServers', opts),
});
