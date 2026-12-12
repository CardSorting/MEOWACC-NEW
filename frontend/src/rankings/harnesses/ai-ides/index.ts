// [LAYER: UI]
import {
  buildStandardJsonMcpSnippet,
  type RankingHarnessGuide,
  type RankingHarnessModule,
} from '../types';

const AI_IDE_GUIDES: RankingHarnessGuide[] = [
  {
    id: 'cursor',
    displayName: 'Cursor',
    monogram: 'CR',
    colorHex: '#4c73ff',
    category: 'AI IDE',
    categorySlug: 'ai_ide',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '.cursor/mcp.json',
    summary: 'AI-first code editor synced via Streamable HTTP in `.cursor/mcp.json`.',
    aliases: ['cursor-ide', 'cursor-agent', 'cursor_ide'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        '.cursor/mcp.json',
        'Cursor Streamable HTTP MCP',
        'mcpServers',
        opts,
      ),
  },
  {
    id: 'windsurf',
    displayName: 'Windsurf',
    monogram: 'WS',
    colorHex: '#06b6d4',
    category: 'AI IDE',
    categorySlug: 'ai_ide',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '~/.codeium/windsurf/mcp_config.json',
    summary: 'Cascade agentic IDE synced via remote MCP server configuration.',
    aliases: ['codeium-windsurf', 'cascade', 'windsurf-ide'],
    buildSetupSnippet: ({ endpointUrl, harnessSlug, bearerToken }) => {
      const headers: Record<string, string> = { 'X-MEOWACC-Harness': harnessSlug };
      if (bearerToken?.trim()) headers.Authorization = `Bearer ${bearerToken.trim()}`;
      return {
        format: 'json',
        fileHint: '~/.codeium/windsurf/mcp_config.json',
        title: 'Windsurf Cascade MCP Config',
        code: JSON.stringify(
          {
            mcpServers: {
              meowacc: {
                serverUrl: endpointUrl,
                headers,
              },
            },
          },
          null,
          2,
        ),
        postNote: 'Refresh MCP servers in Windsurf Cascade Settings to activate live sync.',
      };
    },
  },
  {
    id: 'antigravity',
    displayName: 'Antigravity',
    monogram: 'AG',
    colorHex: '#8b5cf6',
    category: 'AI IDE',
    categorySlug: 'ai_ide',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '~/.gemini/antigravity/mcp_config.json',
    summary: 'Google DeepMind agentic IDE & CLI synced natively via MCP Streamable HTTP.',
    aliases: ['antigravity-ide', 'agy', 'agy-cli', 'google-antigravity'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        '~/.gemini/antigravity/mcp_config.json',
        'Antigravity MCP Config',
        'mcpServers',
        opts,
        { key: 'type', value: 'http' },
      ),
  },
  {
    id: 'zed-ai',
    displayName: 'Zed AI',
    monogram: 'ZD',
    colorHex: '#3b82f6',
    category: 'AI IDE',
    categorySlug: 'ai_ide',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '~/.config/zed/settings.json',
    summary: 'High-speed native Rust editor with built-in MCP context server support.',
    aliases: ['zed', 'zed-editor', 'zed_ai'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        '~/.config/zed/settings.json',
        'Zed AI Context Server',
        'context_servers',
        opts,
      ),
  },
  {
    id: 'kiro',
    displayName: 'Kiro',
    monogram: 'KR',
    colorHex: '#9333ea',
    category: 'AI IDE',
    categorySlug: 'ai_ide',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '.kiro/settings/mcp.json',
    summary: 'Spec-driven agentic IDE synced via workspace `.kiro/settings/mcp.json`.',
    aliases: ['kiro-ide', 'aws-kiro'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        '.kiro/settings/mcp.json',
        'Kiro Workspace MCP Config',
        'mcpServers',
        opts,
      ),
  },
  {
    id: 'trae',
    displayName: 'Trae',
    monogram: 'TR',
    colorHex: '#e11d48',
    category: 'AI IDE',
    categorySlug: 'ai_ide',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '.trae/mcp.json',
    summary: 'Adaptive AI IDE with Streamable HTTP MCP server integration.',
    aliases: ['trae-ide', 'trae-ai'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        '.trae/mcp.json',
        'Trae MCP Config',
        'mcpServers',
        opts,
      ),
  },
];

export const AI_IDE_HARNESS_MODULES: RankingHarnessModule[] = AI_IDE_GUIDES.map((g) => ({
  id: g.id,
  displayName: g.displayName,
  guide: () => g,
}));
