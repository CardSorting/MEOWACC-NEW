// [LAYER: UI]
import { defineHarnessModule, PROVIDER_STRATEGY_LABELS } from '../types';

export const heav3nsCodeHarness = defineHarnessModule({
  id: 'meowacc',
  displayName: 'MEOWACC',
  monogram: 'MA',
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
    'Native Rust DAG coding harness with zero-PII structural receipt streaming, 65-provider routing, and GLXB v3 sharded sync.',
  aliases: [
    'heav3ns-code',
    'heav3ns',
    'heav3ns-micro',
    'heavens',
    'heavens-code',
    'meowacc-code',
    'meowacc-native',
    'meowacc-vs',
  ],
  matchPriority: 100,
  clientSignatures: [
    'meowacc',
    'meowacc-code',
    'meowacc-native',
    'meowacc-runtime',
    'meowacc-vs',
    'heav3ns',
    'heav3ns-code',
    'heavens-code',
    'heav3ns-micro',
  ],
  extensionIds: ['meowacc.meowacc', 'meowacc.meowacc-vs', 'meowacc.heav3ns-code'],
  toolFingerprints: ['cas_snapshot', 'cas_undo', 'pod_swarm', 'dag_dispatch'],
  envMarkers: ['HEAV3NS_HOME', 'HEAV3NS_WORKSPACE_ID', 'HEAV3NS_MICRO'],
  buildSetupSnippet: ({ endpointUrl }) => ({
    format: 'bash',
    fileHint: '~/.heav3ns/config.toml',
    title: 'Native MEOWACC Sync (Built-In)',
    code: `# MEOWACC streams GLXB v3 telemetry natively.\n# Optional: also expose MEOW/ACC MCP tools inside MEOWACC sessions:\nheav3ns mcp add meowacc --url ${endpointUrl}`,
    postNote:
      'All local MEOWACC turns are automatically attributed to `meowacc` with exact provider, model, KV-cache, and DAG telemetry.',
  }),
});
