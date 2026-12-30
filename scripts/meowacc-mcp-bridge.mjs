#!/usr/bin/env node
// [LAYER: INFRASTRUCTURE]
// Zero-dependency MCP Stdio-to-Streamable-HTTP Bridge & Setup CLI for MEOW/ACC (`/mcp`).
// Supports authenticated Open Access MCP sessions via:
//   1. `MEOWACC_TOKEN=meow_tok_...` (scoped workspace token from https://meowacc.com/account/tokens)
//   2. Interactive RFC 8628 Device Login:
//        node scripts/meowacc-mcp-bridge.mjs --login
//      (caches seat-bound token at ~/.config/meowacc/mcp-credentials.json with mode 0600)
//   3. End-to-End Diagnostics & Auto-Installer:
//        node scripts/meowacc-mcp-bridge.mjs --doctor
//        node scripts/meowacc-mcp-bridge.mjs --install cursor|windsurf|vscode|claude-desktop|antigravity
//   4. Status / Logout / Revoke:
//        node scripts/meowacc-mcp-bridge.mjs --status
//        node scripts/meowacc-mcp-bridge.mjs --logout
//        node scripts/meowacc-mcp-bridge.mjs --revoke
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
  console.log('\nMEOW/ACC MCP Authentication (Open Access · Free Account · Zero-PII)');
  console.log(`  1. Open: ${verifyUrl}`);
  console.log(`  2. Confirm code: ${started.user_code}`);
  console.log('  3. Sign in with your MEOW/ACC account and approve to connect your harness.\n');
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

async function runDoctor() {
  console.log(`\nMEOW/ACC MCP Doctor (${MCP_URL})\n`);
  let failures = 0;

  const check = async (label, fn) => {
    const t0 = Date.now();
    try {
      const detail = await fn();
      console.log(`  [PASS] ${label} (${Date.now() - t0}ms) — ${detail}`);
    } catch (err) {
      failures += 1;
      console.error(`  [FAIL] ${label} — ${err instanceof Error ? err.message : String(err)}`);
    }
  };

  await check('RFC 9728 OAuth Protected Resource Discovery', async () => {
    const res = await fetch(`${BASE_ORIGIN}/.well-known/oauth-protected-resource/mcp`);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const body = await res.json();
    if (body.resource !== MCP_URL && !body.resource) throw new Error('missing resource field');
    return `resource=${body.resource}`;
  });

  await check('MCP Server Discovery (/.well-known/mcp.json)', async () => {
    const res = await fetch(`${BASE_ORIGIN}/.well-known/mcp.json`);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const body = await res.json();
    return `${body.name} v${body.version} · ${(body.tools || []).length} tools · ${(body.resources || []).length} resources`;
  });

  const token = resolveBearerToken();
  if (!token) {
    failures += 1;
    console.error(
      '  [FAIL] Local Credentials — Not signed in. Run `node scripts/meowacc-mcp-bridge.mjs --login` or set MEOWACC_TOKEN.',
    );
  } else {
    let sid = null;
    await check('Authenticated MCP Initialize Handshake', async () => {
      const res = await fetch(MCP_URL, {
        method: 'POST',
        headers: {
          'content-type': 'application/json',
          accept: 'application/json',
          authorization: `Bearer ${token}`,
        },
        body: JSON.stringify({
          jsonrpc: '2.0',
          id: 1,
          method: 'initialize',
          params: {
            protocolVersion: '2025-06-18',
            clientInfo: { name: 'meowacc-mcp-doctor', version: '1.2.0' },
          },
        }),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      sid = res.headers.get('mcp-session-id');
      const body = await res.json();
      const org = body?.result?._meta?.auth?.org_name || 'Workspace';
      return `protocol=${body?.result?.protocolVersion} · workspace=${org}`;
    });

    await check('Personal Usage Readback (get_my_usage_insights)', async () => {
      const headers = {
        'content-type': 'application/json',
        accept: 'application/json',
        authorization: `Bearer ${token}`,
      };
      if (sid) headers['mcp-session-id'] = sid;
      const res = await fetch(MCP_URL, {
        method: 'POST',
        headers,
        body: JSON.stringify({
          jsonrpc: '2.0',
          id: 2,
          method: 'tools/call',
          params: { name: 'get_my_usage_insights', arguments: { days: 30 } },
        }),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const body = await res.json();
      const sc = body?.result?.structuredContent;
      return `${sc?.kpis?.total_sessions ?? 0} sessions · ${sc?.kpis?.total_tokens ?? 0} tokens · ${sc?.kpis?.open_error_codes_count ?? 0} open errors`;
    });
  }

  console.log('');
  if (failures > 0) {
    console.error(`Doctor finished with ${failures} issue(s). See https://meowacc.com/connect`);
    process.exit(1);
  }
  console.log('All MCP checks passed! Your coding harness is ready to query and sync usage.');
}

function resolveIdeConfigTarget(ideName) {
  const home = os.homedir();
  const key = (ideName || '').trim().toLowerCase();
  const appData = process.env.APPDATA || path.join(home, 'AppData', 'Roaming');
  switch (key) {
    case 'cursor':
      return { label: 'Cursor', rootKey: 'mcpServers', filePath: path.join(home, '.cursor', 'mcp.json'), harness: 'cursor' };
    case 'windsurf':
      return { label: 'Windsurf', rootKey: 'mcpServers', filePath: path.join(home, '.codeium', 'windsurf', 'mcp_config.json'), harness: 'windsurf' };
    case 'antigravity':
      return { label: 'Antigravity', rootKey: 'mcpServers', filePath: path.join(home, '.gemini', 'antigravity', 'mcp_config.json'), harness: 'antigravity' };
    case 'vscode':
    case 'github-copilot':
      return { label: 'VS Code', rootKey: 'servers', filePath: path.join(process.cwd(), '.vscode', 'mcp.json'), harness: 'github-copilot', isVsCode: true };
    case 'claude-desktop': {
      const filePath =
        process.platform === 'darwin'
          ? path.join(home, 'Library', 'Application Support', 'Claude', 'claude_desktop_config.json')
          : process.platform === 'win32'
            ? path.join(appData, 'Claude', 'claude_desktop_config.json')
            : path.join(home, '.config', 'Claude', 'claude_desktop_config.json');
      return { label: 'Claude Desktop', rootKey: 'mcpServers', filePath, harness: 'claude-desktop', preferStdio: true };
    }
    default:
      return null;
  }
}

function runInstall(ideName, useBearerFlag) {
  const target = resolveIdeConfigTarget(ideName);
  if (!target) {
    console.error(
      'Usage: node scripts/meowacc-mcp-bridge.mjs --install <cursor|windsurf|antigravity|vscode|claude-desktop> [--bearer]',
    );
    process.exit(1);
  }
  fs.mkdirSync(path.dirname(target.filePath), { recursive: true });
  let doc = {};
  if (fs.existsSync(target.filePath)) {
    const raw = fs.readFileSync(target.filePath, 'utf8').trim();
    if (raw) {
      try {
        doc = JSON.parse(raw);
      } catch (err) {
        console.error(`Refusing to overwrite invalid JSON at ${target.filePath}: ${err.message}`);
        process.exit(1);
      }
      fs.copyFileSync(target.filePath, `${target.filePath}.bak`);
    }
  }
  if (!doc || typeof doc !== 'object' || Array.isArray(doc)) doc = {};
  if (!doc[target.rootKey] || typeof doc[target.rootKey] !== 'object') {
    doc[target.rootKey] = {};
  }

  const token = resolveBearerToken();
  if (target.preferStdio) {
    const scriptAbs = path.resolve(process.argv[1]);
    doc[target.rootKey].meowacc = {
      command: 'node',
      args: [scriptAbs],
      env: {
        MEOWACC_HARNESS: target.harness,
        ...(token ? { MEOWACC_TOKEN: token } : {}),
      },
    };
  } else if (target.isVsCode) {
    const entry = { type: 'http', url: MCP_URL };
    if (useBearerFlag && token) {
      entry.headers = {
        Authorization: `Bearer ${token}`,
        'X-MEOWACC-Harness': target.harness,
      };
    }
    doc[target.rootKey].meowacc = entry;
  } else {
    const entry = { url: MCP_URL };
    if (useBearerFlag && token) {
      entry.headers = {
        Authorization: `Bearer ${token}`,
        'X-MEOWACC-Harness': target.harness,
      };
    }
    doc[target.rootKey].meowacc = entry;
  }

  fs.writeFileSync(target.filePath, `${JSON.stringify(doc, null, 2)}\n`, 'utf8');
  console.log(`Configured MEOW/ACC MCP for ${target.label} at ${target.filePath}`);
  console.log(
    useBearerFlag && token
      ? '  Auth mode: Scoped Bearer token (existing servers preserved).'
      : target.preferStdio
        ? '  Auth mode: Stdio bridge (run `--login` once if you have not authenticated yet).'
        : '  Auth mode: OAuth 2.1 Auto-Login (existing servers preserved). Restart IDE to connect.',
  );
}

const cliArg = process.argv[2] || '';
if (cliArg === '--help' || cliArg === '-h') {
  console.log(
    [
      'MEOW/ACC MCP Bridge & Setup CLI',
      '  --login                       Sign in via browser device code (saves token 0600)',
      '  --status                      Verify saved auth & workspace limits',
      '  --doctor                      Run full end-to-end MCP discovery & usage diagnostics',
      '  --install <ide> [--bearer]    Safely merge MEOW/ACC into cursor|windsurf|antigravity|vscode|claude-desktop',
      '  --logout                      Remove saved local credentials',
      '  --revoke                      Revoke token on server (RFC 7009) and delete local file',
    ].join('\n'),
  );
  process.exit(0);
} else if (cliArg === '--login') {
  await runDeviceLogin();
  process.exit(0);
} else if (cliArg === '--status') {
  await runAuthStatus();
  process.exit(0);
} else if (cliArg === '--doctor') {
  await runDoctor();
  process.exit(0);
} else if (cliArg === '--install') {
  runInstall(process.argv[3] || '', process.argv.includes('--bearer'));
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
    `[meowacc-mcp-bridge] WARNING: No MEOWACC_TOKEN or saved login found. Authenticate with your free MEOW/ACC account: node scripts/meowacc-mcp-bridge.mjs --login\n`,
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
        `[meowacc-mcp-bridge] HTTP 403 Forbidden on ${MCP_URL}. Verify your account seat status and token scopes at ${BASE_ORIGIN}/auth\n`,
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
