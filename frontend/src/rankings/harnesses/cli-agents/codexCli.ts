// [LAYER: UI]
import { defineHarnessModule, PROVIDER_STRATEGY_LABELS } from '../types';

export const codexCliHarness = defineHarnessModule({
  id: 'codex-cli',
  displayName: 'Codex CLI',
  monogram: 'CX',
  colorHex: '#10b981',
  category: 'CLI Agent',
  categorySlug: 'cli_agent',
  syncTransport: 'MCP Streamable HTTP',
  providerStrategy: 'lab_first_byok',
  providerStrategyLabel: PROVIDER_STRATEGY_LABELS.lab_first_byok,
  nativeProviders: ['openai-codex', 'openai', 'azure', 'ollama'],
  supportsByok: true,
  supportsLocalModels: true,
  configPath: '~/.codex/config.toml',
  summary:
    'OpenAI local coding agent synced via `[mcp_servers.meowacc]`; routes through OpenAI Codex subscription, OpenAI Responses API, Azure, or local runtimes.',
  aliases: ['codex', 'openai-codex', 'openai-codex-cli', 'codex_cli'],
  matchPriority: 96,
  clientSignatures: ['codex-cli', 'codex-mcp', 'codex-rs', 'codex_cli_rs', 'openai-codex', 'codex/'],
  extensionIds: ['openai.chatgpt'],
  toolFingerprints: ['apply_patch', 'shell_command', 'update_plan', 'exec_command'],
  envMarkers: ['CODEX_HOME', 'CODEX_SANDBOX', 'CODEX_THREAD_ID'],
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
});
