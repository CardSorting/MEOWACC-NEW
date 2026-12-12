// [LAYER: UI]
import {
  buildStandardJsonMcpSnippet,
  type RankingHarnessGuide,
  type RankingHarnessModule,
} from '../types';

const CLOUD_CUSTOM_GUIDES: RankingHarnessGuide[] = [
  {
    id: 'openhands',
    displayName: 'OpenHands',
    monogram: 'OH',
    colorHex: '#6366f1',
    category: 'Cloud Agent',
    categorySlug: 'cloud_agent',
    syncTransport: 'MCP Streamable HTTP',
    configPath: 'config.toml [mcp]',
    summary: 'Open-source autonomous software engineering agent synced via HTTP MCP.',
    aliases: ['open-hands', 'opendevin', 'all-hands'],
    buildSetupSnippet: ({ endpointUrl, harnessSlug }) => ({
      format: 'toml',
      fileHint: 'config.toml',
      title: 'OpenHands Remote MCP Config',
      code: `[mcp]\nshttp_servers = [\n  { url = "${endpointUrl}", headers = { "X-MEOWACC-Harness" = "${harnessSlug}" } }\n]`,
      postNote: 'OpenHands exposes `report_turn_telemetry` across autonomous coding runs.',
    }),
  },
  {
    id: 'devin',
    displayName: 'Devin',
    monogram: 'DV',
    colorHex: '#00b894',
    category: 'Cloud Agent',
    categorySlug: 'cloud_agent',
    syncTransport: 'MCP Streamable HTTP',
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
  },
  {
    id: 'custom-mcp',
    displayName: 'Custom MCP Harness',
    monogram: 'MC',
    colorHex: '#64748b',
    category: 'Custom MCP',
    categorySlug: 'custom_mcp',
    syncTransport: 'MCP Streamable HTTP',
    configPath: 'https://meowacc.com/mcp',
    summary: 'Any bespoke in-house, CI, or open-source coding agent speaking MCP 2025-03-26.',
    aliases: ['custom', 'mcp', 'custom_mcp', 'unknown-harness'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        'Any MCP 2025-03-26 Client',
        'Generic Streamable HTTP MCP',
        'mcpServers',
        opts,
        { key: 'type', value: 'http' },
      ),
  },
];

export const CLOUD_CUSTOM_HARNESS_MODULES: RankingHarnessModule[] = CLOUD_CUSTOM_GUIDES.map(
  (g) => ({
    id: g.id,
    displayName: g.displayName,
    guide: () => g,
  }),
);
