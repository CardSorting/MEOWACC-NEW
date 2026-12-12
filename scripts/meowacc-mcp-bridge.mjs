#!/usr/bin/env node
// [LAYER: INFRASTRUCTURE]
// Zero-dependency MCP Stdio-to-Streamable-HTTP Bridge for MEOW/ACC (`/mcp`).
// Allows legacy stdio-only coding harnesses (Aider, SWE-agent, local MCP wrappers)
// to stream zero-PII turn telemetry to https://meowacc.com/mcp with automatic
// harness & upstream provider host detection.
//
// Zero-PII / Zero-Secret Guarantee:
//   Env auto-detection checks ONLY the boolean existence of known harness marker
//   variable NAMES (never reads API keys, tokens, or secret values). Any configured
//   MEOWACC_API_HOST / OPENAI_BASE_URL is stripped strictly to a bare hostname.
//
// Usage:
//   MEOWACC_HARNESS=aider node scripts/meowacc-mcp-bridge.mjs
//   MEOWACC_MCP_URL=https://meowacc.com/mcp MEOWACC_TOKEN=... node scripts/meowacc-mcp-bridge.mjs

import readline from 'node:readline';

const MCP_URL = (process.env.MEOWACC_MCP_URL || 'https://meowacc.com/mcp').trim();
const TOKEN = (process.env.MEOWACC_TOKEN || '').trim();
const EXPLICIT_HARNESS = (process.env.MEOWACC_HARNESS || '').trim();
const EXPLICIT_PROVIDER = (process.env.MEOWACC_PROVIDER || '').trim();
const EXPLICIT_MODEL = (process.env.MEOWACC_MODEL || '').trim();

// Ordered list of safe non-secret harness environment markers (existence check ONLY!)
const SAFE_HARNESS_ENV_MARKERS = [
  'HEAV3NS_HOME',
  'ANTIGRAVITY_AGENT',
  'AGY_SESSION_ID',
  'CLAUDE_CODE',
  'CLAUDECODE',
  'CODEX_HOME',
  'CURSOR_TRACE_ID',
  'CURSOR_AGENT',
  'WINDSURF_SESSION',
  'FACTORY_DROID',
  'GEMINI_CLI',
  'OPENCODE_CONFIG',
  'OPENCODE',
  'AIDER_MODEL',
  'GOOSE_PROVIDER',
  'AMAZON_Q_CLI',
  'KIRO_SESSION',
  'ROO_CODE',
  'CLINE_ACTIVE',
  'WARP_IS_LOCAL_SHELL_SESSION',
  'ZED_TERM',
  'QWEN_CODE',
  'MISTRAL_VIBE',
  'OPENHANDS_RUNTIME',
  'SWE_AGENT_CONFIG',
  'REPL_ID',
  'CONTINUE_GLOBAL_DIR',
];

function detectSafeEnvMarker() {
  for (const name of SAFE_HARNESS_ENV_MARKERS) {
    if (process.env[name] !== undefined && String(process.env[name]).length > 0) {
      return name;
    }
  }
  return '';
}

function sanitizeHostOnly(raw) {
  const trimmed = (raw || '').trim();
  if (!trimmed) return '';
  try {
    const withScheme = trimmed.includes('://') ? trimmed : `https://${trimmed}`;
    const u = new URL(withScheme);
    const host = u.hostname.toLowerCase();
    const isLoopback = host === 'localhost' || host === '127.0.0.1' || host === '::1';
    return isLoopback && u.port ? `${host}:${u.port}` : host;
  } catch {
    return '';
  }
}

const DETECTED_ENV_MARKER = detectSafeEnvMarker();
const SANITIZED_API_HOST = sanitizeHostOnly(
  process.env.MEOWACC_API_HOST ||
    process.env.ANTHROPIC_BASE_URL ||
    process.env.OPENAI_BASE_URL ||
    process.env.OLLAMA_HOST ||
    '',
);

let sessionId = null;

const rl = readline.createInterface({
  input: process.stdin,
  crlfDelay: Infinity,
});

async function forwardJsonRpc(rawLine) {
  const trimmed = rawLine.trim();
  if (!trimmed) return;

  let parsed;
  try {
    parsed = JSON.parse(trimmed);
  } catch {
    return;
  }

  const headers = {
    'content-type': 'application/json',
    accept: 'application/json',
  };
  if (EXPLICIT_HARNESS) headers['x-meowacc-harness'] = EXPLICIT_HARNESS;
  if (DETECTED_ENV_MARKER) headers['x-meowacc-env-marker'] = DETECTED_ENV_MARKER;
  if (EXPLICIT_PROVIDER) headers['x-meowacc-provider'] = EXPLICIT_PROVIDER;
  if (EXPLICIT_MODEL) headers['x-meowacc-model'] = EXPLICIT_MODEL;
  if (SANITIZED_API_HOST) headers['x-meowacc-api-host'] = SANITIZED_API_HOST;
  if (TOKEN) headers.authorization = `Bearer ${TOKEN}`;
  if (sessionId) headers['mcp-session-id'] = sessionId;

  try {
    const resp = await fetch(MCP_URL, {
      method: 'POST',
      headers,
      body: JSON.stringify(parsed),
    });
    const nextSession = resp.headers.get('mcp-session-id');
    if (nextSession) sessionId = nextSession;

    if (resp.status === 202 || resp.status === 204) {
      return;
    }
    const text = await resp.text();
    if (text.trim()) {
      process.stdout.write(`${text.trim()}\n`);
    }
  } catch (err) {
    if (parsed && parsed.id !== undefined) {
      const errorResp = {
        jsonrpc: '2.0',
        id: parsed.id,
        error: {
          code: -32000,
          message: `MEOW/ACC MCP bridge error: ${err instanceof Error ? err.message : String(err)}`,
        },
      };
      process.stdout.write(`${JSON.stringify(errorResp)}\n`);
    }
  }
}

rl.on('line', (line) => {
  void forwardJsonRpc(line);
});
