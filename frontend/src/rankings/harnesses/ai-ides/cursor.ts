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
  nativeProviders: ['anthropic', 'openai', 'gemini', 'xai', 'deepseek'],
  supportsByok: true,
  supportsLocalModels: false,
  configPath: '.cursor/mcp.json',
  summary:
    'AI-first code editor synced via Streamable HTTP in `.cursor/mcp.json`, routing across Claude, GPT, Gemini, Grok, and DeepSeek.',
  aliases: ['cursor-ide', 'cursor-agent', 'cursor_ide'],
  matchPriority: 92,
  clientSignatures: ['cursor-vscode', 'cursor-agent', 'cursor-ide', 'cursor.sh', 'cursor.com', 'cursor/', 'cursor'],
  extensionIds: ['anysphere.cursor', 'anysphere.cursor-always-local'],
  toolFingerprints: ['codebase_search', 'run_terminal_cmd', 'edit_file', 'list_dir', 'grep_search'],
  envMarkers: ['CURSOR_TRACE_ID', 'CURSOR_CLI', 'CURSOR_AGENT'],
  buildSetupSnippet: (opts) =>
    buildStandardJsonMcpSnippet('.cursor/mcp.json', 'Cursor Streamable HTTP MCP', 'mcpServers', opts),
});
