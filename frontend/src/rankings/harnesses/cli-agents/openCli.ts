// [LAYER: UI]
import {
  buildStandardJsonMcpSnippet,
  defineHarnessModule,
  PROVIDER_STRATEGY_LABELS,
} from '../types';

export const openCliHarnesses = [
  defineHarnessModule({
    id: 'opencode',
    displayName: 'OpenCode',
    monogram: 'OC',
    colorHex: '#38bdf8',
    category: 'CLI Agent',
    categorySlug: 'cli_agent',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'multi_provider_router',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.multi_provider_router,
    nativeProviders: ['openrouter', 'anthropic', 'openai', 'gemini', 'ollama'],
    supportsByok: true,
    supportsLocalModels: true,
    configPath: 'opencode.json',
    summary:
      'Open-source terminal TUI coding agent with multi-provider routing and native remote MCP server support.',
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
  }),
  defineHarnessModule({
    id: 'aider',
    displayName: 'Aider',
    monogram: 'AD',
    colorHex: '#22c55e',
    category: 'CLI Agent',
    categorySlug: 'cli_agent',
    syncTransport: 'MCP Stdio Bridge',
    providerStrategy: 'byok_and_local',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.byok_and_local,
    nativeProviders: ['anthropic', 'openai', 'deepseek', 'openrouter', 'ollama'],
    supportsByok: true,
    supportsLocalModels: true,
    configPath: '.aider.conf.yml',
    summary:
      'Git-native terminal AI pair programmer supporting 50+ BYOK and local providers via MEOW/ACC MCP stdio bridge.',
    aliases: ['aider-chat', 'aider_chat'],
    buildSetupSnippet: ({ endpointUrl, harnessSlug, bearerToken }) => {
      const tokenEnv = bearerToken?.trim() ? `MEOWACC_TOKEN="${bearerToken.trim()}" \\\n` : '';
      return {
        format: 'bash',
        fileHint: 'Terminal · Stdio-to-HTTP Bridge',
        title: 'Aider / Stdio MCP Bridge',
        code: `${tokenEnv}MEOWACC_MCP_URL="${endpointUrl}" \\\nMEOWACC_HARNESS="${harnessSlug}" \\\nnode scripts/meowacc-mcp-bridge.mjs`,
        postNote:
          'Bridges stdin/stdout JSON-RPC 2.0 directly to MEOW/ACC Streamable HTTP `/mcp` with zero external npm dependencies.',
      };
    },
  }),
  defineHarnessModule({
    id: 'amp',
    displayName: 'Amp',
    monogram: 'AM',
    colorHex: '#f97316',
    category: 'CLI Agent',
    categorySlug: 'cli_agent',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'multi_provider_router',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.multi_provider_router,
    nativeProviders: ['anthropic', 'openai', 'gemini'],
    supportsByok: false,
    supportsLocalModels: false,
    configPath: '~/.config/amp/settings.json',
    summary: 'Sourcegraph coding agent synced via `amp.mcpServers` with multi-frontier routing.',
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
  }),
  defineHarnessModule({
    id: 'goose',
    displayName: 'Goose',
    monogram: 'GS',
    colorHex: '#14b8a6',
    category: 'CLI Agent',
    categorySlug: 'cli_agent',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'byok_and_local',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.byok_and_local,
    nativeProviders: ['anthropic', 'openai', 'gemini', 'openrouter', 'ollama'],
    supportsByok: true,
    supportsLocalModels: true,
    configPath: '~/.config/goose/config.yaml',
    summary:
      'Block extensible open-source developer agent with BYOK, local runtimes, and Streamable HTTP MCP extensions.',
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
  }),
  defineHarnessModule({
    id: 'amazon-q',
    displayName: 'Amazon Q CLI',
    monogram: 'AQ',
    colorHex: '#ff9900',
    category: 'CLI Agent',
    categorySlug: 'cli_agent',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'lab_first_byok',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.lab_first_byok,
    nativeProviders: ['amazon-bedrock', 'anthropic'],
    supportsByok: false,
    supportsLocalModels: false,
    configPath: '~/.aws/amazonq/mcp.json',
    summary:
      'AWS terminal developer agent synced via `~/.aws/amazonq/mcp.json`, routed via Amazon Bedrock.',
    aliases: ['amazonq', 'aws-q-developer', 'q-cli', 'q-developer'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        '~/.aws/amazonq/mcp.json',
        'Amazon Q CLI MCP Config',
        'mcpServers',
        opts,
        { key: 'type', value: 'http' },
      ),
  }),
];
