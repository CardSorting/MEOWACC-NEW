// [LAYER: UI]
import {
  buildStandardJsonMcpSnippet,
  defineHarnessModule,
  PROVIDER_STRATEGY_LABELS,
} from '../types';

export const clineFamilyHarnesses = [
  defineHarnessModule({
    id: 'cline',
    displayName: 'Cline',
    monogram: 'CL',
    colorHex: '#ec4899',
    category: 'IDE Extension',
    categorySlug: 'ide_extension',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'byok_and_local',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.byok_and_local,
    nativeProviders: ['openrouter', 'anthropic', 'openai', 'gemini', 'ollama'],
    supportsByok: true,
    supportsLocalModels: true,
    configPath: 'cline_mcp_settings.json',
    summary:
      'Autonomous VS Code coding agent with BYOK/OpenRouter/local routing and native Streamable HTTP MCP reporting.',
    aliases: ['claude-dev', 'cline-vscode'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        'cline_mcp_settings.json',
        'Cline Streamable HTTP MCP',
        'mcpServers',
        opts,
        { key: 'type', value: 'streamableHttp' },
      ),
  }),
  defineHarnessModule({
    id: 'roo-code',
    displayName: 'Roo Code',
    monogram: 'RC',
    colorHex: '#f43f5e',
    category: 'IDE Extension',
    categorySlug: 'ide_extension',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'byok_and_local',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.byok_and_local,
    nativeProviders: ['openrouter', 'anthropic', 'openai', 'deepseek', 'ollama'],
    supportsByok: true,
    supportsLocalModels: true,
    configPath: '.roo/mcp.json',
    summary:
      'Multi-mode agentic VS Code extension synced via `.roo/mcp.json` with per-mode provider profiles.',
    aliases: ['roo', 'roocode', 'roo-cline', 'roo_code'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet('.roo/mcp.json', 'Roo Code MCP Config', 'mcpServers', opts, {
        key: 'type',
        value: 'streamable-http',
      }),
  }),
  defineHarnessModule({
    id: 'kilo-code',
    displayName: 'Kilo Code',
    monogram: 'KC',
    colorHex: '#eab308',
    category: 'IDE Extension',
    categorySlug: 'ide_extension',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'multi_provider_router',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.multi_provider_router,
    nativeProviders: ['openrouter', 'anthropic', 'openai', 'gemini', 'ollama'],
    supportsByok: true,
    supportsLocalModels: true,
    configPath: '.kilocode/mcp.json',
    summary:
      'Agentic IDE extension supporting multi-provider routing and live MEOW/ACC MCP turn telemetry.',
    aliases: ['kilo', 'kilocode', 'kilo_code'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        '.kilocode/mcp.json',
        'Kilo Code MCP Config',
        'mcpServers',
        opts,
        { key: 'type', value: 'streamable-http' },
      ),
  }),
];
