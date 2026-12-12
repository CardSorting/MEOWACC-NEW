// [LAYER: UI]
import {
  buildStandardJsonMcpSnippet,
  type RankingHarnessGuide,
  type RankingHarnessModule,
} from '../types';

const EXTENSION_GUIDES: RankingHarnessGuide[] = [
  {
    id: 'cline',
    displayName: 'Cline',
    monogram: 'CL',
    colorHex: '#ec4899',
    category: 'IDE Extension',
    categorySlug: 'ide_extension',
    syncTransport: 'MCP Streamable HTTP',
    configPath: 'cline_mcp_settings.json',
    summary: 'Autonomous VS Code coding agent with native Streamable HTTP MCP reporting.',
    aliases: ['claude-dev', 'cline-vscode'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        'cline_mcp_settings.json',
        'Cline Streamable HTTP MCP',
        'mcpServers',
        opts,
        { key: 'type', value: 'streamableHttp' },
      ),
  },
  {
    id: 'roo-code',
    displayName: 'Roo Code',
    monogram: 'RC',
    colorHex: '#f43f5e',
    category: 'IDE Extension',
    categorySlug: 'ide_extension',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '.roo/mcp.json',
    summary: 'Multi-mode agentic VS Code extension synced via `.roo/mcp.json`.',
    aliases: ['roo', 'roocode', 'roo-cline', 'roo_code'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        '.roo/mcp.json',
        'Roo Code MCP Config',
        'mcpServers',
        opts,
        { key: 'type', value: 'streamable-http' },
      ),
  },
  {
    id: 'github-copilot',
    displayName: 'GitHub Copilot',
    monogram: 'GH',
    colorHex: '#6e7681',
    category: 'IDE Extension',
    categorySlug: 'ide_extension',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '.vscode/mcp.json',
    summary: 'VS Code Copilot Agent Mode synced via `.vscode/mcp.json` HTTP server.',
    aliases: ['copilot', 'vscode-copilot', 'gh-copilot', 'github_copilot'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        '.vscode/mcp.json',
        'VS Code Copilot Agent MCP',
        'servers',
        opts,
        { key: 'type', value: 'http' },
      ),
  },
  {
    id: 'continue',
    displayName: 'Continue',
    monogram: 'CN',
    colorHex: '#a855f7',
    category: 'IDE Extension',
    categorySlug: 'ide_extension',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '.continue/mcpServers/meowacc.yaml',
    summary: 'Open-source IDE autopilot synced via `.continue/mcpServers`.',
    aliases: ['continue-dev', 'continuedev'],
    buildSetupSnippet: ({ endpointUrl, harnessSlug, bearerToken }) => {
      const authLine = bearerToken?.trim()
        ? `\n      Authorization: "Bearer ${bearerToken.trim()}"`
        : '';
      return {
        format: 'yaml',
        fileHint: '.continue/mcpServers/meowacc.yaml',
        title: 'Continue.dev MCP Server',
        code: `name: MEOW/ACC Telemetry\nversion: 0.0.1\nschema: v1\nmcpServers:\n  - name: meowacc\n    type: streamable-http\n    url: "${endpointUrl}"\n    requestOptions:\n      headers:\n        X-MEOWACC-Harness: "${harnessSlug}"${authLine}`,
        postNote: 'Continue reloads `.continue/mcpServers/` automatically.',
      };
    },
  },
  {
    id: 'kilo-code',
    displayName: 'Kilo Code',
    monogram: 'KC',
    colorHex: '#eab308',
    category: 'IDE Extension',
    categorySlug: 'ide_extension',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '.kilocode/mcp.json',
    summary: 'Agentic IDE extension supporting live MEOW/ACC MCP turn telemetry.',
    aliases: ['kilo', 'kilocode', 'kilo_code'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        '.kilocode/mcp.json',
        'Kilo Code MCP Config',
        'mcpServers',
        opts,
        { key: 'type', value: 'streamable-http' },
      ),
  },
  {
    id: 'augment-code',
    displayName: 'Augment Code',
    monogram: 'AU',
    colorHex: '#0ea5e9',
    category: 'IDE Extension',
    categorySlug: 'ide_extension',
    syncTransport: 'MCP Streamable HTTP',
    configPath: 'Augment MCP Settings',
    summary: 'Context-engine coding agent with remote Streamable HTTP MCP support.',
    aliases: ['augment', 'augmentcode', 'augment_code'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        'Augment MCP Settings (JSON)',
        'Augment Code MCP Config',
        'mcpServers',
        opts,
        { key: 'type', value: 'http' },
      ),
  },
];

export const IDE_EXTENSION_HARNESS_MODULES: RankingHarnessModule[] = EXTENSION_GUIDES.map((g) => ({
  id: g.id,
  displayName: g.displayName,
  guide: () => g,
}));
