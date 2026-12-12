// [LAYER: UI]
import { defineHarnessModule, PROVIDER_STRATEGY_LABELS } from '../types';

export const heav3nsCodeHarness = defineHarnessModule({
  id: 'heav3ns-code',
  displayName: 'HEAV3NS-CODE',
  monogram: 'HC',
  colorHex: '#ff4fa3',
  category: 'Native Runtime',
  categorySlug: 'native_runtime',
  syncTransport: 'Native GLXB v3',
  providerStrategy: 'multi_provider_router',
  providerStrategyLabel: PROVIDER_STRATEGY_LABELS.multi_provider_router,
  nativeProviders: ['openai-codex', 'openai', 'anthropic', 'gemini', 'openrouter', 'ollama'],
  supportsByok: true,
  supportsLocalModels: true,
  configPath: '~/.heav3ns/config.toml',
  summary:
    'Native Rust DAG coding harness with zero-PII HEAV3NS-MICRO receipt streaming, 65-provider routing, and GLXB v3 sharded sync.',
  aliases: ['heav3ns', 'heav3ns-micro', 'heavens', 'heavens-code', 'meowacc', 'meowacc-native'],
  matchPriority: 100,
  clientSignatures: ['heav3ns', 'heavens-code', 'heav3ns-micro', 'meowacc-native', 'meowacc-runtime'],
  extensionIds: ['meowacc.heav3ns-code'],
  toolFingerprints: ['cas_snapshot', 'cas_undo', 'pod_swarm', 'dag_dispatch'],
  envMarkers: ['HEAV3NS_HOME', 'HEAV3NS_WORKSPACE_ID', 'HEAV3NS_MICRO'],
  buildSetupSnippet: ({ endpointUrl }) => ({
    format: 'bash',
    fileHint: '~/.heav3ns/config.toml',
    title: 'Native HEAV3NS-CODE Sync (Built-In)',
    code: `# HEAV3NS-CODE streams GLXB v3 telemetry natively.\n# Optional: also expose MEOW/ACC MCP tools inside HEAV3NS sessions:\nheav3ns mcp add meowacc --url ${endpointUrl}`,
    postNote:
      'All local HEAV3NS-MICRO turns are automatically attributed to `heav3ns-code` with exact provider, model, KV-cache, and DAG telemetry.',
  }),
});
