#!/usr/bin/env node
// [LAYER: INFRASTRUCTURE]
// Zero-dependency MCP Stdio-to-Streamable-HTTP Bridge for MEOW/ACC (`/mcp`).
// Supports authenticated, tier-gated MCP sessions via:
//   1. `MEOWACC_TOKEN=meow_tok_...` (scoped workspace token from https://meowacc.com/account/tokens)
//   2. Interactive RFC 8628 Device Login:
//        node scripts/meowacc-mcp-bridge.mjs --login
//      (caches seat-bound token at ~/.config/meowacc/mcp-credentials.json with mode 0600)
//   3. Status / Logout:
//        node scripts/meowacc-mcp-bridge.mjs --status
//        node scripts/meowacc-mcp-bridge.mjs --logout
//
// Zero-PII / Zero-Secret Guarantee:
//   Env auto-detection checks ONLY the boolean existence of known harness marker
//   variable NAMES (never reads API keys, tokens, or secret values). Any configured
//   MEOWACC_API_HOST / OPENAI_BASE_URL is stripped strictly to a bare hostname.

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import readline from 'node:readline';

const MCP_URL = (process.env.MEOWACC_MCP_URL || 'https://meowacc.com/mcp').trim();
const BASE_ORIGIN = (() => {
  try {
    return new URL(MCP_URL).origin;
  } catch {
    return 'https://meowacc.com';
  }
})();
const CREDS_DIR = path.join(os.homedir(), '.config', 'meowacc');
const CREDS_FILE = path.join(CREDS_DIR, 'mcp-credentials.json');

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

function loadSavedCredentials() {
  try {
    if (!fs.existsSync(CREDS_FILE)) return null;
    const parsed = JSON.parse(fs.readFileSync(CREDS_FILE, 'utf8'));
    if (parsed && typeof parsed.bearer_token === 'string' && parsed.bearer_token.trim()) {
      return parsed;
    }
  } catch {
    return null;
  }
  return null;
}

function saveCredentials(record) {
  fs.mkdirSync(CREDS_DIR, { recursive: true, mode: 0o700 });
  fs.writeFileSync(CREDS_FILE, `${JSON.stringify(record, null, 2)}\n`, { mode: 0o600 });
  try {
    fs.chmodSync(CREDS_FILE, 0o600);
  } catch {
    // Non-POSIX filesystems ignore chmod.
  }
}

function resolveBearerToken() {
  const envTok = (process.env.MEOWACC_TOKEN || '').trim();
  if (envTok) return envTok;
  return loadSavedCredentials()?.bearer_token?.trim() || '';
}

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

function tryOpenBrowser(url) {
  if (process.env.MEOWACC_NO_OPEN === '1') return;
  try {
    const cmd =
      process.platform === 'darwin'
        ? ['open', [url]]
        : process.platform === 'win32'
          ? ['cmd', ['/c', 'start', '', url]]
          : ['xdg-open', [url]];
    const child = spawn(cmd[0], cmd[1], { detached: true, stdio: 'ignore' });
    child.unref();
  } catch {
    // Headless environments fall back cleanly to printed URL.
  }
}

async function runDeviceLogin() {
  const clientName = `MEOWACC MCP Bridge (${EXPLICIT_HARNESS || detectSafeEnvMarker() || 'cli'})`;
  const startResp = await fetch(`${BASE_ORIGIN}/api/auth/device/start`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({
      client_name: clientName,
      os_family: process.platform === 'darwin' ? 'macos' : process.platform,
      arch: process.arch,
      app_version: '1.2.0',
    }),
  });
  if (!startResp.ok) {
    const txt = await startResp.text();
    console.error(`Failed to start device login (${startResp.status}): ${txt}`);
    process.exit(1);
  }
  const started = await startResp.json();
  const verifyUrl = started.verification_uri || `${BASE_ORIGIN}/auth/device?code=${started.user_code}`;
  console.log('\nMEOW/ACC MCP Authentication (Active Tier Required: Solo, Studio, or Enterprise)');
  console.log(`  1. Open: ${verifyUrl}`);
  console.log(`  2. Confirm code: ${started.user_code}`);
  console.log('  3. Sign in with an account that has an active tier attached and approve.\n');
  tryOpenBrowser(verifyUrl);

  const intervalMs = Math.max(2000, Number(started.interval_secs || started.interval_seconds || 2) * 1000);
  const deadline = Date.now() + Math.max(60, Number(started.expires_in_secs || started.expires_in_seconds || 600)) * 1000;

  while (Date.now() < deadline) {
    await new Promise((r) => setTimeout(r, intervalMs));
    const pollResp = await fetch(`${BASE_ORIGIN}/api/auth/device/poll`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ device_code: started.device_code }),
    });
    if (!pollResp.ok) {
      const txt = await pollResp.text();
      console.error(`Device poll error (${pollResp.status}): ${txt}`);
      process.exit(1);
    }
    const polled = await pollResp.json();
    if (polled.status === 'approved' && polled.binding?.bearer_token) {
      const b = polled.binding;
      saveCredentials({
        bearer_token: b.bearer_token,
        token_id: b.token_id,
        account_id: b.account_id,
        email: b.email,
        org_id: b.org_id,
        org_name: b.org_name,
        plan_tier: b.plan_tier,
        seat_id: b.seat_id,
        mcp_url: MCP_URL,
        saved_at: new Date().toISOString(),
      });
      console.log(`Authenticated! Saved scoped MCP token to ${CREDS_FILE}`);
      console.log(`  Workspace: ${b.org_name} (${b.org_id}) · Tier: ${b.plan_tier}`);
      console.log('  Verifying live MCP tier entitlement…');
      await runAuthStatus(b.bearer_token);
      process.exit(0);
    }
    if (polled.status === 'expired') {
      console.error('Device login code expired. Run --login again.');
      process.exit(1);
    }
  }
  console.error('Timed out waiting for device approval.');
  process.exit(1);
}

async function runAuthStatus(overrideToken = '') {
  const token = overrideToken || resolveBearerToken();
  if (!token) {
    console.error('Not authenticated. Run `node scripts/meowacc-mcp-bridge.mjs --login` or set MEOWACC_TOKEN.');
    process.exit(1);
  }
  const resp = await fetch(MCP_URL, {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      accept: 'application/json',
      authorization: `Bearer ${token}`,
    },
    body: JSON.stringify({
      jsonrpc: '2.0',
      id: 1,
      method: 'tools/call',
      params: { name: 'get_mcp_account_tier', arguments: {} },
    }),
  });
  const body = await resp.json().catch(() => ({}));
  if (!resp.ok) {
    console.error(`MCP Auth Check Failed (HTTP ${resp.status}):`, body?.error?.message || JSON.stringify(body));
    process.exit(1);
  }
  const sc = body?.result?.structuredContent;
  console.log(
    `MCP Auth Active: ${sc?.org_name || 'Workspace'} · Tier=${sc?.tier_label || sc?.tier} (${sc?.subscription_status}) · Batch≤${sc?.limits?.max_batch_turns} · ${sc?.limits?.requests_per_minute} req/min`,
  );
}

async function runLogout(revokeRemote = false) {
  const savedTok = resolveBearerToken();
  if (revokeRemote && savedTok) {
    await fetch(`${BASE_ORIGIN}/oauth/revoke`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ token: savedTok }),
    }).catch(() => {});
    console.log('Revoked token on MEOW/ACC server via RFC 7009 /oauth/revoke.');
  }
  if (fs.existsSync(CREDS_FILE)) {
    fs.unlinkSync(CREDS_FILE);
    console.log(`Removed saved MCP credentials at ${CREDS_FILE}`);
  } else {
    console.log('No saved MCP credentials found.');
  }
}

const cliArg = process.argv[2] || '';
if (cliArg === '--login') {
  await runDeviceLogin();
  process.exit(0);
} else if (cliArg === '--status') {
  await runAuthStatus();
  process.exit(0);
} else if (cliArg === '--logout') {
  await runLogout(false);
  process.exit(0);
} else if (cliArg === '--revoke') {
  await runLogout(true);
  process.exit(0);
}

const TOKEN = resolveBearerToken();
const DETECTED_ENV_MARKER = detectSafeEnvMarker();
const SANITIZED_API_HOST = sanitizeHostOnly(
  process.env.MEOWACC_API_HOST ||
    process.env.ANTHROPIC_BASE_URL ||
    process.env.OPENAI_BASE_URL ||
    process.env.OLLAMA_HOST ||
    '',
);

if (!TOKEN) {
  process.stderr.write(
    `[meowacc-mcp-bridge] WARNING: No MEOWACC_TOKEN or saved login found. Authenticated requests to ${MCP_URL} require an active Solo/Studio/Enterprise tier. Run: node scripts/meowacc-mcp-bridge.mjs --login\n`,
  );
}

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

    if (resp.status === 401) {
      process.stderr.write(
        `[meowacc-mcp-bridge] HTTP 401 Unauthorized on ${MCP_URL}. Authenticate with: node scripts/meowacc-mcp-bridge.mjs --login\n`,
      );
    } else if (resp.status === 403) {
      process.stderr.write(
        `[meowacc-mcp-bridge] HTTP 403 Forbidden on ${MCP_URL}. Attach an active Solo ($0), Studio, or Enterprise tier at ${BASE_ORIGIN}/onboarding/plan\n`,
      );
    }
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
