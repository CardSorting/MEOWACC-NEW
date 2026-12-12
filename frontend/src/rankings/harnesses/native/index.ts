// [LAYER: UI]
import type { RankingHarnessGuide, RankingHarnessModule } from '../types';

const HEAV3NS_GUIDE: RankingHarnessGuide = {
  id: 'heav3ns-code',
  displayName: 'HEAV3NS-CODE',
  monogram: 'HC',
  colorHex: '#ff4fa3',
  category: 'Native Runtime',
  categorySlug: 'native_runtime',
  syncTransport: 'Native GLXB v3',
  configPath: '~/.heav3ns/config.toml',
  summary:
    'Native Rust DAG coding harness with zero-PII HEAV3NS-MICRO receipt streaming and GLXB v3 sharded sync.',
  aliases: ['heav3ns', 'heav3ns-micro', 'heavens', 'heavens-code', 'meowacc'],
  buildSetupSnippet: ({ endpointUrl }) => ({
    format: 'bash',
    fileHint: '~/.heav3ns/config.toml',
    title: 'Native HEAV3NS-CODE Sync (Built-In)',
    code: `# HEAV3NS-CODE streams GLXB v3 telemetry natively.\n# Optional: also expose MEOW/ACC MCP tools inside HEAV3NS sessions:\nheav3ns mcp add meowacc --url ${endpointUrl}`,
    postNote:
      'All local HEAV3NS-MICRO turns are automatically attributed to `heav3ns-code` with exact KV-cache & DAG telemetry.',
  }),
};

export const NATIVE_HARNESS_MODULES: RankingHarnessModule[] = [
  {
    id: HEAV3NS_GUIDE.id,
    displayName: HEAV3NS_GUIDE.displayName,
    guide: () => HEAV3NS_GUIDE,
  },
];
