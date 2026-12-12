// [LAYER: UI]
import { defineHarnessModule, PROVIDER_STRATEGY_LABELS } from '../types';

export const claudeCodeHarness = defineHarnessModule({
  id: 'claude-code',
  displayName: 'Claude Code',
  monogram: 'CC',
  colorHex: '#d97706',
  category: 'CLI Agent',
  categorySlug: 'cli_agent',
  syncTransport: 'MCP Streamable HTTP',
  providerStrategy: 'lab_first_byok',
  providerStrategyLabel: PROVIDER_STRATEGY_LABELS.lab_first_byok,
  nativeProviders: ['anthropic', 'claude-subscription', 'amazon-bedrock', 'google-vertex'],
  supportsByok: true,
  supportsLocalModels: false,
  configPath: '~/.claude.json',
  summary:
    'Anthropic terminal coding agent synced via `claude mcp add --transport http`; routes primarily through Anthropic API, Claude Subscription, Bedrock, and Vertex.',
  aliases: ['claude', 'claudecode', 'claude_code', 'anthropic-claude-code'],
  matchPriority: 96,
  clientSignatures: ['claude-code', 'claudecode', 'claude_code', 'claude-cli', 'anthropic/claude-code', 'claude.ai/code'],
  extensionIds: ['anthropic.claude-code'],
  toolFingerprints: ['MultiEdit', 'TodoWrite', 'NotebookEdit', 'Bash', 'WebFetch', 'LS'],
  envMarkers: ['CLAUDE_CODE', 'CLAUDECODE', 'CLAUDE_CODE_ENTRYPOINT'],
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
        'Verify with `claude mcp list`. Claude Code automatically discovers `report_turn_telemetry` and `get_harness_detail`.',
    };
  },
});
