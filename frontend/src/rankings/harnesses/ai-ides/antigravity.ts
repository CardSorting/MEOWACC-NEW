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
  nativeProviders: ['gemini', 'anthropic', 'openai'],
  supportsByok: true,
  supportsLocalModels: false,
  configPath: '~/.gemini/antigravity/mcp_config.json',
  summary:
    'Google DeepMind agentic IDE & CLI synced natively via MCP Streamable HTTP across Gemini and frontier partner models.',
  aliases: ['antigravity-ide', 'agy', 'agy-cli', 'google-antigravity'],
  matchPriority: 97,
  clientSignatures: ['antigravity', 'agy-cli', 'agy/', 'google-antigravity', 'antigravity-ide'],
  extensionIds: ['google.antigravity'],
  toolFingerprints: ['invoke_subagent', 'run_workflow', 'update_steps', 'update_focus', 'call_mcp_tool'],
  envMarkers: ['ANTIGRAVITY_AGENT', 'AGY_SESSION_ID', 'AGY_ACCOUNT'],
  buildSetupSnippet: (opts) =>
    buildStandardJsonMcpSnippet(
      '~/.gemini/antigravity/mcp_config.json',
      'Antigravity MCP Config',
      'mcpServers',
      opts,
      { key: 'type', value: 'http' },
    ),
});
