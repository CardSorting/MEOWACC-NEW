// [LAYER: UI]
import {
  buildStandardJsonMcpSnippet,
  type RankingHarnessGuide,
  type RankingHarnessModule,
} from '../types';

const CLI_GUIDES: RankingHarnessGuide[] = [
  {
    id: 'claude-code',
    displayName: 'Claude Code',
    monogram: 'CC',
    colorHex: '#d97706',
    category: 'CLI Agent',
    categorySlug: 'cli_agent',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '~/.claude.json',
    summary: 'Anthropic terminal coding agent synced via `claude mcp add --transport http`.',
    aliases: ['claude', 'claudecode', 'claude_code', 'anthropic-claude-code'],
    buildSetupSnippet: ({ endpointUrl, harnessSlug, bearerToken }) => {
      const authFlag = bearerToken?.trim()
        ? ` \\\n  --header "Authorization: Bearer ${bearerToken.trim()}"`
        : '';
      return {
        format: 'bash',
        fileHint: 'Terminal · ~/.claude.json',
        title: 'Claude Code CLI One-Liner',
        code: `claude mcp add --transport http meowacc ${endpointUrl} \\\n  --header "X-MEOWACC-Harness: ${harnessSlug}"${authFlag}`,
        postNote:
          'Verify with `claude mcp list`. Claude Code automatically discovers `report_turn_telemetry` and `get_harness_rankings`.',
      };
    },
  },
  {
    id: 'codex-cli',
    displayName: 'Codex CLI',
    monogram: 'CX',
    colorHex: '#10b981',
    category: 'CLI Agent',
    categorySlug: 'cli_agent',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '~/.codex/config.toml',
    summary: 'OpenAI local coding agent synced via `[mcp_servers.meowacc]` in config.toml.',
    aliases: ['codex', 'openai-codex', 'openai-codex-cli', 'codex_cli'],
    buildSetupSnippet: ({ endpointUrl, harnessSlug, bearerToken }) => {
      const authLine = bearerToken?.trim()
        ? `\n"Authorization" = "Bearer ${bearerToken.trim()}"`
        : '';
      return {
        format: 'toml',
        fileHint: '~/.codex/config.toml',
        title: 'Codex CLI Remote MCP Server',
        code: `[mcp_servers.meowacc]\nurl = "${endpointUrl}"\n\n[mcp_servers.meowacc.http_headers]\n"X-MEOWACC-Harness" = "${harnessSlug}"${authLine}`,
        postNote:
          'Start Codex CLI and run `/mcp` to confirm `meowacc` is connected and streaming zero-PII turns.',
      };
    },
  },
  {
    id: 'opencode',
    displayName: 'OpenCode',
    monogram: 'OC',
    colorHex: '#38bdf8',
    category: 'CLI Agent',
    categorySlug: 'cli_agent',
    syncTransport: 'MCP Streamable HTTP',
    configPath: 'opencode.json',
    summary: 'Open-source terminal TUI coding agent with native remote MCP server support.',
    aliases: ['open-code', 'open_code', 'sst-opencode'],
    buildSetupSnippet: ({ endpointUrl, harnessSlug, bearerToken }) => {
      const headers: Record<string, string> = { 'X-MEOWACC-Harness': harnessSlug };
      if (bearerToken?.trim()) headers.Authorization = `Bearer ${bearerToken.trim()}`;
      return {
        format: 'json',
        fileHint: 'opencode.json',
        title: 'OpenCode Remote MCP Config',
        code: JSON.stringify(
          {
            mcp: {
              meowacc: {
                type: 'remote',
                url: endpointUrl,
                headers,
                enabled: true,
              },
            },
          },
          null,
          2,
        ),
        postNote: 'OpenCode picks up `opencode.json` automatically on next launch.',
      };
    },
  },
  {
    id: 'gemini-cli',
    displayName: 'Gemini CLI',
    monogram: 'GM',
    colorHex: '#4285f4',
    category: 'CLI Agent',
    categorySlug: 'cli_agent',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '~/.gemini/settings.json',
    summary: 'Google open-source terminal agent synced via `mcpServers` remote HTTP config.',
    aliases: ['gemini', 'google-gemini-cli', 'gemini_cli'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        '~/.gemini/settings.json',
        'Gemini CLI MCP Config',
        'mcpServers',
        opts,
        { key: 'type', value: 'http' },
      ),
  },
  {
    id: 'aider',
    displayName: 'Aider',
    monogram: 'AD',
    colorHex: '#22c55e',
    category: 'CLI Agent',
    categorySlug: 'cli_agent',
    syncTransport: 'MCP Stdio Bridge',
    configPath: '.aider.conf.yml',
    summary: 'Git-native terminal AI pair programmer synced via MEOW/ACC MCP stdio bridge.',
    aliases: ['aider-chat', 'aider_chat'],
    buildSetupSnippet: ({ endpointUrl, harnessSlug, bearerToken }) => {
      const tokenEnv = bearerToken?.trim()
        ? `MEOWACC_TOKEN="${bearerToken.trim()}" \\\n`
        : '';
      return {
        format: 'bash',
        fileHint: 'Terminal · Stdio-to-HTTP Bridge',
        title: 'Aider / Stdio MCP Bridge',
        code: `${tokenEnv}MEOWACC_MCP_URL="${endpointUrl}" \\\nMEOWACC_HARNESS="${harnessSlug}" \\\nnode scripts/meowacc-mcp-bridge.mjs`,
        postNote:
          'Bridges stdin/stdout JSON-RPC 2.0 directly to MEOW/ACC Streamable HTTP `/mcp` with zero external npm dependencies.',
      };
    },
  },
  {
    id: 'amp',
    displayName: 'Amp',
    monogram: 'AM',
    colorHex: '#f97316',
    category: 'CLI Agent',
    categorySlug: 'cli_agent',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '~/.config/amp/settings.json',
    summary: 'Sourcegraph coding agent synced via `amp.mcpServers`.',
    aliases: ['sourcegraph-amp', 'amp-cli'],
    buildSetupSnippet: ({ endpointUrl, harnessSlug, bearerToken }) => {
      const headers: Record<string, string> = { 'X-MEOWACC-Harness': harnessSlug };
      if (bearerToken?.trim()) headers.Authorization = `Bearer ${bearerToken.trim()}`;
      return {
        format: 'json',
        fileHint: '~/.config/amp/settings.json',
        title: 'Amp MCP Server Config',
        code: JSON.stringify(
          {
            'amp.mcpServers': {
              meowacc: {
                url: endpointUrl,
                headers,
              },
            },
          },
          null,
          2,
        ),
        postNote: 'Amp automatically connects to Streamable HTTP MCP endpoints on startup.',
      };
    },
  },
  {
    id: 'goose',
    displayName: 'Goose',
    monogram: 'GS',
    colorHex: '#14b8a6',
    category: 'CLI Agent',
    categorySlug: 'cli_agent',
    syncTransport: 'MCP Streamable HTTP',
    configPath: '~/.config/goose/config.yaml',
    summary: 'Block extensible open-source developer agent with MCP extension support.',
    aliases: ['block-goose', 'goose-cli'],
    buildSetupSnippet: ({ endpointUrl, harnessSlug, bearerToken }) => {
      const authLine = bearerToken?.trim()
        ? `\n      Authorization: "Bearer ${bearerToken.trim()}"`
        : '';
      return {
        format: 'yaml',
        fileHint: '~/.config/goose/config.yaml',
        title: 'Goose MCP Extension',
        code: `extensions:\n  meowacc:\n    type: streamable_http\n    uri: "${endpointUrl}"\n    enabled: true\n    headers:\n      X-MEOWACC-Harness: "${harnessSlug}"${authLine}`,
        postNote: 'Run `goose session` to verify MEOW/ACC tools are loaded.',
      };
    },
  },
];

export const CLI_AGENT_HARNESS_MODULES: RankingHarnessModule[] = CLI_GUIDES.map((g) => ({
  id: g.id,
  displayName: g.displayName,
  guide: () => g,
}));
