// [LAYER: UI]
/**
 * 1:1 TypeScript mirror of `src/domain/telemetry/harnesses/classifier.rs`.
 * Used by the `/harnesses` interactive MCP Auto-Classifier Preview.
 */

export type HarnessClassificationSource =
  | 'explicit_arg'
  | 'explicit_header'
  | 'mcp_client_info'
  | 'http_user_agent'
  | 'http_referer_origin'
  | 'runtime_tool_fingerprint'
  | 'fallback';

export interface HarnessClassificationPreview {
  harnessId: string;
  harnessVersion: string;
  source: HarnessClassificationSource;
  confidence: number;
  matchedSignal: string;
}

const GENERIC_TOKENS = new Set([
  '',
  'auto',
  'default',
  'unknown',
  'none',
  'mcp',
  'custom',
  'custom-mcp',
  'mcp-client',
  'agent',
  'ai-agent',
  'llm',
]);

const SIGNATURE_RULES: Array<[string[], string]> = [
  [['heav3ns', 'heavens-code', 'meowacc-native'], 'heav3ns-code'],
  [['antigravity', 'agy-cli', 'agy/'], 'antigravity'],
  [['claude-code', 'claudecode', 'claude_code', 'claude-cli'], 'claude-code'],
  [['claude-desktop', 'claude-ai', 'claude desktop'], 'claude-desktop'],
  [['codex-cli', 'codex-mcp', 'codex-rs', 'openai-codex', 'codex/'], 'codex-cli'],
  [['gemini-cli', 'google-gemini-cli'], 'gemini-cli'],
  [['amazon-q', 'amazonq', 'aws-q-developer', 'q-cli'], 'amazon-q'],
  [['roo-code', 'roo-cline', 'roocode', 'rooveterinaryinc'], 'roo-code'],
  [['kilo-code', 'kilocode'], 'kilo-code'],
  [['cline', 'claude-dev', 'saoudrizwan'], 'cline'],
  [['cursor', 'cursor-vscode', 'cursor.sh', 'cursor.com'], 'cursor'],
  [['windsurf', 'codeium', 'cascade'], 'windsurf'],
  [['kiro', 'aws-kiro'], 'kiro'],
  [['trae', 'trae-ide'], 'trae'],
  [['junie', 'jetbrains', 'intellij', 'pycharm', 'webstorm', 'rustrover'], 'jetbrains-junie'],
  [['zed', 'zed-editor', 'zed-assistant', 'zed.dev'], 'zed-ai'],
  [['opencode', 'open-code', 'sst-opencode'], 'opencode'],
  [['aider', 'aider-desk', 'aider.chat'], 'aider'],
  [['sourcegraph-amp', 'ampcode', 'amp-cli', 'amp/'], 'amp'],
  [['goose', 'block-goose'], 'goose'],
  [['continue.dev', 'continuedev', 'continue-dev', 'continue/'], 'continue'],
  [['augmentcode', 'augment-code', 'augment.com'], 'augment-code'],
  [['openhands', 'open-hands', 'all-hands', 'opendevin'], 'openhands'],
  [['devin', 'cognition.ai', 'cognition-devin'], 'devin'],
  [
    [
      'github-copilot',
      'copilot-chat',
      'vscode-copilot',
      'visual studio code',
      'vscode',
      'vscode-webview',
    ],
    'github-copilot',
  ],
];

export function extractSemverToken(raw: string): string {
  for (const part of raw.split(/[\s();]+/)) {
    const candidate = part.includes('/') ? part.split('/').pop() ?? '' : part;
    const trimmed = candidate.replace(/^v/i, '').trim();
    if (/^\d+\.\d+[0-9a-zA-Z.+-]{0,18}$/.test(trimmed)) {
      return trimmed;
    }
  }
  return '';
}

function matchSignature(raw: string): string | null {
  const lower = raw.trim().toLowerCase();
  if (!lower || GENERIC_TOKENS.has(lower)) return null;
  for (const [needles, canonicalId] of SIGNATURE_RULES) {
    if (needles.some((n) => lower.includes(n))) {
      return canonicalId;
    }
  }
  return null;
}

export function classifyHarnessClientPreview(input: {
  explicitHeader?: string;
  clientSignal?: string;
}): HarnessClassificationPreview {
  const signal = (input.clientSignal ?? '').trim();
  const header = (input.explicitHeader ?? '').trim();

  if (signal) {
    const matched = matchSignature(signal);
    const version = extractSemverToken(signal);
    const isUa = signal.includes('/');
    if (matched) {
      return {
        harnessId: matched,
        harnessVersion: version,
        source: isUa ? 'http_user_agent' : 'mcp_client_info',
        confidence: isUa ? 0.85 : 0.95,
        matchedSignal: `${isUa ? 'ua' : 'clientInfo'}:${signal}`,
      };
    }
    const slug = signal
      .toLowerCase()
      .replace(/\/.*$/, '')
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '');
    if (slug && !GENERIC_TOKENS.has(slug)) {
      return {
        harnessId: slug.slice(0, 48),
        harnessVersion: version,
        source: 'mcp_client_info',
        confidence: 0.9,
        matchedSignal: `clientInfo.custom:${signal}`,
      };
    }
  }

  if (header && !GENERIC_TOKENS.has(header.toLowerCase())) {
    return {
      harnessId: matchSignature(header) ?? header.toLowerCase(),
      harnessVersion: '',
      source: 'explicit_header',
      confidence: 0.98,
      matchedSignal: `header:${header}`,
    };
  }

  return {
    harnessId: 'custom-mcp',
    harnessVersion: '',
    source: 'fallback',
    confidence: 0.3,
    matchedSignal: 'fallback:custom-mcp',
  };
}
