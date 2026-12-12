// [LAYER: UI]
import {
  buildStandardJsonMcpSnippet,
  defineHarnessModule,
  PROVIDER_STRATEGY_LABELS,
} from '../types';

export const zedAndEmergingHarnesses = [
  defineHarnessModule({
    id: 'zed-ai',
    displayName: 'Zed AI',
    monogram: 'ZD',
    colorHex: '#3b82f6',
    category: 'AI IDE',
    categorySlug: 'ai_ide',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'byok_and_local',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.byok_and_local,
    nativeProviders: ['anthropic', 'openai', 'google', 'ollama', 'openrouter'],
    supportsByok: true,
    supportsLocalModels: true,
    configPath: '~/.config/zed/settings.json',
    summary:
      'High-speed native Rust editor with built-in MCP context servers, BYOK keys, and local Ollama routing.',
    aliases: ['zed', 'zed-editor', 'zed_ai'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        '~/.config/zed/settings.json',
        'Zed AI Context Server',
        'context_servers',
        opts,
      ),
  }),
  defineHarnessModule({
    id: 'kiro',
    displayName: 'Kiro',
    monogram: 'KR',
    colorHex: '#9333ea',
    category: 'AI IDE',
    categorySlug: 'ai_ide',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'lab_first_byok',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.lab_first_byok,
    nativeProviders: ['amazon-bedrock', 'anthropic'],
    supportsByok: false,
    supportsLocalModels: false,
    configPath: '.kiro/settings/mcp.json',
    summary:
      'Spec-driven agentic IDE synced via workspace `.kiro/settings/mcp.json`, routed via AWS Bedrock & Anthropic.',
    aliases: ['kiro-ide', 'aws-kiro'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet(
        '.kiro/settings/mcp.json',
        'Kiro Workspace MCP Config',
        'mcpServers',
        opts,
      ),
  }),
  defineHarnessModule({
    id: 'trae',
    displayName: 'Trae',
    monogram: 'TR',
    colorHex: '#e11d48',
    category: 'AI IDE',
    categorySlug: 'ai_ide',
    syncTransport: 'MCP Streamable HTTP',
    providerStrategy: 'multi_provider_router',
    providerStrategyLabel: PROVIDER_STRATEGY_LABELS.multi_provider_router,
    nativeProviders: ['anthropic', 'openai', 'deepseek', 'google'],
    supportsByok: true,
    supportsLocalModels: false,
    configPath: '.trae/mcp.json',
    summary:
      'Adaptive AI IDE with Streamable HTTP MCP server integration across frontier and DeepSeek models.',
    aliases: ['trae-ide', 'trae-ai'],
    buildSetupSnippet: (opts) =>
      buildStandardJsonMcpSnippet('.trae/mcp.json', 'Trae MCP Config', 'mcpServers', opts),
  }),
];
