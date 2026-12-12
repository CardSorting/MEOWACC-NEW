// [LAYER: UI]
import {
  buildStandardJsonMcpSnippet,
  defineHarnessModule,
  PROVIDER_STRATEGY_LABELS,
} from '../types';

export const copilotAndIdeHarnesses = [
  defineHarnessModule({
    id: 'github-copilot',
    displayName: 'GitHub Copilot',
    monogram: 'GH',
    colorHex: '#6e7681',
    category: 'IDE Extension',
    categorySlug: 'ide_extension',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'multi_provider_router',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.multi_provider_router,
    nativeProviders: ['openai', 'anthropic', 'gemini', 'xai'],
    supportsByok: true,
    supportsLocalModels: false,
    configPath: '.vscode/mcp.json',
    summary:
      'VS Code Copilot Agent Mode synced via `.vscode/mcp.json` across OpenAI, Anthropic, Gemini, and xAI.',
    aliases: ['copilot', 'vscode-copilot', 'gh-copilot', 'github_copilot'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet('.vscode/mcp.json', 'VS Code Copilot Agent MCP', 'servers', opts, {
        key: 'type',
        value: 'http',
      }),
  }),
  defineHarnessModule({
    id: 'continue',
    displayName: 'Continue',
    monogram: 'CN',
    colorHex: '#a855f7',
    category: 'IDE Extension',
    categorySlug: 'ide_extension',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'byok_and_local',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.byok_and_local,
    nativeProviders: ['ollama', 'anthropic', 'openai', 'mistral', 'openrouter'],
    supportsByok: true,
    supportsLocalModels: true,
    configPath: '.continue/mcpServers/meowacc.yaml',
    summary:
      'Open-source IDE autopilot with deep local/Ollama and BYOK provider configs synced via `.continue/mcpServers`.',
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
  }),
  defineHarnessModule({
    id: 'augment-code',
    displayName: 'Augment Code',
    monogram: 'AU',
    colorHex: '#0ea5e9',
    category: 'IDE Extension',
    categorySlug: 'ide_extension',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'multi_provider_router',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.multi_provider_router,
    nativeProviders: ['anthropic', 'openai'],
    supportsByok: false,
    supportsLocalModels: false,
    configPath: 'Augment MCP Settings',
    summary: 'Context-engine coding agent with remote Streamable HTTP MCP support across frontier labs.',
    aliases: ['augment', 'augmentcode', 'augment_code'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        'Augment MCP Settings (JSON)',
        'Augment Code MCP Config',
        'mcpServers',
        opts,
        { key: 'type', value: 'http' },
      ),
  }),
];
