// [LAYER: UI]
import {
  buildStandardJsonMcpSnippet,
  defineHarnessModule,
  PROVIDER_STRATEGY_LABELS,
} from '../types';

export const geminiCliHarness = defineHarnessModule({
  id: 'gemini-cli',
  displayName: 'Gemini CLI',
  monogram: 'GM',
  colorHex: '#4285f4',
  category: 'CLI Agent',
  categorySlug: 'cli_agent',
  syncTransport: 'MCP Streamable HTTP',
  providerStrategy: 'lab_first_byok',
  providerStrategyLabel: PROVIDER_STRATEGY_LABELS.lab_first_byok,
  nativeProviders: ['gemini', 'google-vertex'],
  supportsByok: true,
  supportsLocalModels: false,
  configPath: '~/.gemini/settings.json',
  summary:
    'Google open-source terminal agent synced via `mcpServers` remote HTTP config; routes through Gemini API and Vertex AI.',
  aliases: ['gemini', 'google-gemini-cli', 'gemini_cli'],
  matchPriority: 95,
  clientSignatures: ['gemini-cli', 'google-gemini-cli', 'gemini-cli-mcp', '@google/gemini-cli'],
  extensionIds: [],
  toolFingerprints: ['read_many_files', 'run_shell_command', 'save_memory', 'google_web_search'],
  envMarkers: ['GEMINI_CLI', 'GEMINI_CLI_SYSTEM_SETTINGS_PATH'],
  buildSetupSnippet: (opts) =>
    buildStandardJsonMcpSnippet(
      '~/.gemini/settings.json',
      'Gemini CLI MCP Config',
      'mcpServers',
      opts,
      { key: 'type', value: 'http' },
    ),
});
