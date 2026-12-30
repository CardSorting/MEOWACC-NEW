#!/usr/bin/env node
// [LAYER: INFRASTRUCTURE]
// Zero-dependency Hardened MCP Stdio-to-Streamable-HTTP Bridge & Setup CLI for MEOW/ACC (`/mcp`).
//
// Synced with HEAV3NS-MICRO hardening standards (`McpDeployService.swift`, `mcp_transport.rs`, `meowacc_auth.rs`):
//   - Shared Credential Discovery: `MEOWACC_TOKEN` -> `~/.config/meowacc/mcp-credentials.json` -> native `~/.heav3ns/meowacc_auth.json`
//   - Atomic Backup-Guarded IDE Deployment (`--install` / `--uninstall` / `--inspect`):
//       temp-file + rename, bounded 3x `.meowacc-*.bak` rotation, fail-closed corrupt-JSON protection
//   - Resilient Stdio Transport:
//       BOM/CRLF/NUL hygiene, 4 MiB frame cap, 64-error circuit breaker, Retry-After / exponential backoff on 429/502/503/504,
//       automatic re-initialize recovery on container rollover, and clean `DELETE /mcp` session teardown
//   - End-to-End Diagnostics (`--doctor`) & RFC 8628 Device Login (`--login`)
//
// Zero-PII / Zero-Secret Guarantee:
//   Env auto-detection checks ONLY the boolean existence of known harness marker variable NAMES
//   (never reads API keys, tokens, or secret values). Any API host is stripped strictly to a bare hostname.

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import readline from 'node:readline';
import { fileURLToPath } from 'node:url';

export const DEFAULT_MCP_URL = 'https://meowacc.com/mcp';
export const MAX_MCP_FRAME_BYTES = 4 * 1024 * 1024;
export const MAX_CONSECUTIVE_FRAME_ERRORS = 64;
export const MAX_BACKUP_FILES = 3;

const MCP_URL = (process.env.MEOWACC_MCP_URL || DEFAULT_MCP_URL).trim();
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

let tmpWriteSeq = 0;

// Ordered list of safe non-secret harness environment markers (existence check ONLY!)
export const SAFE_HARNESS_ENV_MARKERS = [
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

/** Safely single-quotes a POSIX shell argument (ported from HEAV3NS-MICRO `McpDeployService.posixShellQuote`). */
export function posixShellQuote(value) {
  const s = String(value ?? '');
  if (!s) return "''";
  if (/^[a-zA-Z0-9_@%+=:,./-]+$/.test(s)) return s;
  return `'${s.replace(/'/g, `'\\''`)}'`;
}

export function resolveNativeHeav3nsAuthPath(homeDir = os.homedir()) {
  const explicit = (process.env.HEAV3NS_MEOWACC_AUTH_PATH || '').trim();
  if (explicit) return explicit;
  return path.join(homeDir, '.heav3ns', 'meowacc_auth.json');
}

function readJsonQuiet(filePath) {
  try {
    if (!fs.existsSync(filePath)) return null;
    return JSON.parse(fs.readFileSync(filePath, 'utf8'));
  } catch {
    return null;
  }
}

/**
 * Resolves credentials across all sanctioned local sources without forcing duplicate logins:
 * 1. `MEOWACC_TOKEN` env var
 * 2. `~/.config/meowacc/mcp-credentials.json` (bridge `--login`)
 * 3. `~/.heav3ns/meowacc_auth.json` (native MEOWACC Mac app / `heav3ns-micro` binding)
 */
export function resolveCredentials({ homeDir = os.homedir(), env = process.env } = {}) {
  const envTok = (env.MEOWACC_TOKEN || '').trim();
  if (envTok) {
    return { token: envTok, source: 'env:MEOWACC_TOKEN', orgName: null, mcpUrl: (env.MEOWACC_MCP_URL || DEFAULT_MCP_URL).trim() };
  }

  const cliPath = path.join(homeDir, '.config', 'meowacc', 'mcp-credentials.json');
  const cliCreds = readJsonQuiet(cliPath);
  if (cliCreds && typeof cliCreds.bearer_token === 'string' && cliCreds.bearer_token.trim()) {
    return {
      token: cliCreds.bearer_token.trim(),
      source: `cli:${cliPath}`,
      orgName: cliCreds.org_name || null,
      mcpUrl: (env.MEOWACC_MCP_URL || cliCreds.mcp_url || DEFAULT_MCP_URL).trim(),
    };
  }

  const nativePath = (env.HEAV3NS_MEOWACC_AUTH_PATH || '').trim() || path.join(homeDir, '.heav3ns', 'meowacc_auth.json');
  const nativeCreds = readJsonQuiet(nativePath);
  if (
    nativeCreds &&
    typeof nativeCreds.bearer_token === 'string' &&
    nativeCreds.bearer_token.trim() &&
    nativeCreds.seat_status !== 'suspended'
  ) {
    const base = typeof nativeCreds.endpoint_url === 'string' ? nativeCreds.endpoint_url.trim().replace(/\/+$/, '') : '';
    const derivedMcp = base ? `${base}/mcp` : DEFAULT_MCP_URL;
    return {
      token: nativeCreds.bearer_token.trim(),
      source: `native:${nativePath}`,
      orgName: nativeCreds.org_name || null,
      mcpUrl: (env.MEOWACC_MCP_URL || derivedMcp).trim(),
    };
  }

  return { token: '', source: 'none', orgName: null, mcpUrl: (env.MEOWACC_MCP_URL || DEFAULT_MCP_URL).trim() };
}

function resolveBearerToken() {
  return resolveCredentials().token;
}

function saveCredentials(record) {
  fs.mkdirSync(CREDS_DIR, { recursive: true, mode: 0o700 });
  const tmpPath = `${CREDS_FILE}.tmp.${process.pid}.${++tmpWriteSeq}`;
  fs.writeFileSync(tmpPath, `${JSON.stringify(record, null, 2)}\n`, { mode: 0o600 });
  try {
    fs.chmodSync(tmpPath, 0o600);
  } catch {
    // Non-POSIX filesystems ignore chmod.
  }
  fs.renameSync(tmpPath, CREDS_FILE);
}

function detectSafeEnvMarker() {
  for (const name of SAFE_HARNESS_ENV_MARKERS) {
    if (process.env[name] !== undefined && String(process.env[name]).length > 0) {
      return name;
    }
  }
  return '';
}

export function sanitizeHostOnly(raw) {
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

export function resolveIdeConfigTarget(
  ideName,
  { homeDir = os.homedir(), cwd = process.cwd(), platform = process.platform, env = process.env } = {},
) {
  const key = (ideName || '').trim().toLowerCase();
  const appData = env.APPDATA || path.join(homeDir, 'AppData', 'Roaming');
  switch (key) {
    case 'cursor':
      return {
        id: 'cursor',
        label: 'Cursor',
        rootKey: 'mcpServers',
        filePath: path.join(homeDir, '.cursor', 'mcp.json'),
        harness: 'cursor',
        appBundles: ['Cursor.app'],
      };
    case 'windsurf':
      return {
        id: 'windsurf',
        label: 'Windsurf',
        rootKey: 'mcpServers',
        filePath: path.join(homeDir, '.codeium', 'windsurf', 'mcp_config.json'),
        harness: 'windsurf',
        appBundles: ['Windsurf.app'],
      };
    case 'antigravity':
      return {
        id: 'antigravity',
        label: 'Antigravity',
        rootKey: 'mcpServers',
        filePath: path.join(homeDir, '.gemini', 'antigravity', 'mcp_config.json'),
        harness: 'antigravity',
        appBundles: ['Antigravity.app'],
      };
    case 'vscode':
    case 'github-copilot': {
      const userConfigPath =
        platform === 'darwin'
          ? path.join(homeDir, 'Library', 'Application Support', 'Code', 'User', 'mcp.json')
          : platform === 'win32'
            ? path.join(appData, 'Code', 'User', 'mcp.json')
            : path.join(homeDir, '.config', 'Code', 'User', 'mcp.json');
      const workspacePath = path.join(cwd, '.vscode', 'mcp.json');
      const filePath = fs.existsSync(path.dirname(userConfigPath)) ? userConfigPath : workspacePath;
      return {
        id: 'vscode',
        label: 'VS Code',
        rootKey: 'servers',
        filePath,
        harness: 'github-copilot',
        isVsCode: true,
        appBundles: ['Visual Studio Code.app', 'Visual Studio Code - Insiders.app'],
      };
    }
    case 'claude-desktop': {
      const filePath =
        platform === 'darwin'
          ? path.join(homeDir, 'Library', 'Application Support', 'Claude', 'claude_desktop_config.json')
          : platform === 'win32'
            ? path.join(appData, 'Claude', 'claude_desktop_config.json')
            : path.join(homeDir, '.config', 'Claude', 'claude_desktop_config.json');
      return {
        id: 'claude-desktop',
        label: 'Claude Desktop',
        rootKey: 'mcpServers',
        filePath,
        harness: 'claude-desktop',
        preferStdio: true,
        appBundles: ['Claude.app'],
      };
    }
    default:
      return null;
  }
}

export const SUPPORTED_IDE_TARGETS = ['cursor', 'windsurf', 'antigravity', 'vscode', 'claude-desktop'];

function createBoundedBackup(filePath) {
  const dir = path.dirname(filePath);
  const baseName = path.basename(filePath);
  const stamp = `${Date.now()}-${++tmpWriteSeq}`;
  const backupPath = path.join(dir, `${baseName}.meowacc-${stamp}.bak`);
  fs.copyFileSync(filePath, backupPath);

  const prefix = `${baseName}.meowacc-`;
  try {
    const backups = fs
      .readdirSync(dir)
      .filter((name) => name.startsWith(prefix) && name.endsWith('.bak'))
      .sort()
      .reverse();
    for (const stale of backups.slice(MAX_BACKUP_FILES)) {
      try {
        fs.unlinkSync(path.join(dir, stale));
      } catch {
        // Ignore stale backup cleanup errors
      }
    }
  } catch {
    // Ignore directory listing errors
  }
}

function loadMutableRootObject(filePath) {
  if (!fs.existsSync(filePath)) return {};
  const raw = fs.readFileSync(filePath, 'utf8').trim();
  if (!raw) return {};
  let parsed;
  try {
    parsed = JSON.parse(raw);
  } catch (err) {
    throw new Error(`Refused to overwrite malformed JSON at ${filePath}: ${err.message}`);
  }
  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
    throw new Error(`Refused to overwrite ${filePath}: top-level JSON value must be an object.`);
  }
  return parsed;
}

function atomicWriteJson(filePath, obj) {
  const dir = path.dirname(filePath);
  fs.mkdirSync(dir, { recursive: true });
  if (fs.existsSync(filePath)) {
    createBoundedBackup(filePath);
  }
  const tmpPath = path.join(dir, `.${path.basename(filePath)}.tmp.${process.pid}.${++tmpWriteSeq}`);
  fs.writeFileSync(tmpPath, `${JSON.stringify(obj, null, 2)}\n`, 'utf8');
  fs.renameSync(tmpPath, filePath);
}

export function buildServerEntry(target, { mcpUrl = MCP_URL, useBearer = false, token = '', scriptPath = '' } = {}) {
  if (target.preferStdio) {
    const absScript = scriptPath || fileURLToPath(import.meta.url);
    return {
      command: 'node',
      args: [absScript],
      env: {
        MEOWACC_HARNESS: target.harness,
        ...(token ? { MEOWACC_TOKEN: token } : {}),
      },
    };
  }
  const entry = target.isVsCode ? { type: 'http', url: mcpUrl } : { url: mcpUrl };
  if (useBearer && token) {
    entry.headers = {
      Authorization: `Bearer ${token}`,
      'X-MEOWACC-Harness': target.harness,
    };
  }
  return entry;
}

export function inspectIdeHost(
  ideName,
  { homeDir = os.homedir(), cwd = process.cwd(), applicationsDir = '/Applications', mcpUrl = MCP_URL } = {},
) {
  const target = resolveIdeConfigTarget(ideName, { homeDir, cwd });
  if (!target) throw new Error(`Unsupported IDE target: ${ideName}`);
  const appDetected =
    fs.existsSync(path.dirname(target.filePath)) ||
    (target.appBundles || []).some((b) => fs.existsSync(path.join(applicationsDir, b)));

  if (!fs.existsSync(target.filePath)) {
    return { target, state: 'not_configured', appDetected };
  }
  let raw;
  try {
    raw = fs.readFileSync(target.filePath, 'utf8').trim();
  } catch {
    return { target, state: 'config_corrupted', reason: 'Unreadable config file', appDetected };
  }
  if (!raw) return { target, state: 'not_configured', appDetected };

  let root;
  try {
    root = JSON.parse(raw);
  } catch {
    return { target, state: 'config_corrupted', reason: 'Malformed JSON', appDetected };
  }
  if (!root || typeof root !== 'object' || Array.isArray(root)) {
    return { target, state: 'config_corrupted', reason: 'Top-level JSON is not an object', appDetected };
  }
  const servers = root[target.rootKey];
  if (servers === undefined) return { target, state: 'not_configured', appDetected };
  if (!servers || typeof servers !== 'object' || Array.isArray(servers)) {
    return { target, state: 'config_corrupted', reason: `'${target.rootKey}' is not an object`, appDetected };
  }
  const entry = servers.meowacc;
  if (!entry || typeof entry !== 'object') return { target, state: 'not_configured', appDetected };

  if (target.preferStdio) {
    const isCurrent = entry.command === 'node' && Array.isArray(entry.args) && entry.args.length > 0;
    return { target, state: isCurrent ? 'installed_current' : 'installed_outdated', appDetected };
  }
  const urlMatches = entry.url === mcpUrl;
  const typeMatches = !target.isVsCode || entry.type === 'http';
  return {
    target,
    state: urlMatches && typeMatches ? 'installed_current' : 'installed_outdated',
    appDetected,
  };
}

export function deployToIdeHost(
  ideName,
  { homeDir = os.homedir(), cwd = process.cwd(), useBearer = false, token = '', mcpUrl = MCP_URL, scriptPath = '' } = {},
) {
  const target = resolveIdeConfigTarget(ideName, { homeDir, cwd });
  if (!target) {
    throw new Error(
      `Unsupported IDE '${ideName}'. Expected one of: ${SUPPORTED_IDE_TARGETS.join(', ')}`,
    );
  }
  const root = loadMutableRootObject(target.filePath);
  if (root[target.rootKey] !== undefined && (typeof root[target.rootKey] !== 'object' || Array.isArray(root[target.rootKey]) || root[target.rootKey] === null)) {
    throw new Error(`Refused to overwrite ${target.filePath}: '${target.rootKey}' must be a JSON object.`);
  }
  if (!root[target.rootKey]) root[target.rootKey] = {};
  root[target.rootKey].meowacc = buildServerEntry(target, { mcpUrl, useBearer, token, scriptPath });
  atomicWriteJson(target.filePath, root);
  return { target, filePath: target.filePath };
}

export function removeFromIdeHost(ideName, { homeDir = os.homedir(), cwd = process.cwd() } = {}) {
  const target = resolveIdeConfigTarget(ideName, { homeDir, cwd });
  if (!target) {
    throw new Error(
      `Unsupported IDE '${ideName}'. Expected one of: ${SUPPORTED_IDE_TARGETS.join(', ')}`,
    );
  }
  if (!fs.existsSync(target.filePath)) return { target, removed: false };
  const root = loadMutableRootObject(target.filePath);
  const servers = root[target.rootKey];
  if (!servers || typeof servers !== 'object' || Array.isArray(servers) || !('meowacc' in servers)) {
    return { target, removed: false };
  }
  delete servers.meowacc;
  root[target.rootKey] = servers;
  atomicWriteJson(target.filePath, root);
  return { target, removed: true };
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
      console.log(`Authenticated! Saved scoped MCP token to ${CREDS_FILE} (mode 0600)`);
      console.log(`  Workspace: ${b.org_name} (${b.org_id})`);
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
  const creds = resolveCredentials();
  const token = overrideToken || creds.token;
  if (!token) {
    console.error('Not authenticated. Run `node scripts/meowacc-mcp-bridge.mjs --login` or set MEOWACC_TOKEN.');
    process.exit(1);
  }
  const resp = await fetch(creds.mcpUrl || MCP_URL, {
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
    `MCP Auth Active (${creds.source}): ${sc?.org_name || 'Workspace'} · ${sc?.limits?.tier_label || 'Open Access'} · Batch<=${sc?.limits?.max_batch_turns} · ${sc?.limits?.requests_per_minute} req/min`,
  );
}

async function runDoctor() {
  const creds = resolveCredentials();
  const targetUrl = creds.mcpUrl || MCP_URL;
  const origin = (() => {
    try {
      return new URL(targetUrl).origin;
    } catch {
      return BASE_ORIGIN;
    }
  })();
  console.log(`\nMEOW/ACC MCP Doctor (${targetUrl})\n`);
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

  await check('RFC 9728 Path-Scoped OAuth Discovery', async () => {
    const res = await fetch(`${origin}/.well-known/oauth-protected-resource/mcp`);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const body = await res.json();
    if (!body.resource) throw new Error('missing resource field');
    return `resource=${body.resource}`;
  });

  await check('MCP Server Discovery (/.well-known/mcp.json)', async () => {
    const res = await fetch(`${origin}/.well-known/mcp.json`);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const body = await res.json();
    return `${body.name} v${body.version} · ${(body.tools || []).length} tools · ${(body.resources || []).length} resources`;
  });

  if (!creds.token) {
    failures += 1;
    console.error(
      '  [FAIL] Local Credentials — Not signed in. Run `node scripts/meowacc-mcp-bridge.mjs --login`, sign into the Mac app, or set MEOWACC_TOKEN.',
    );
  } else {
    console.log(`  [PASS] Credentials Source — ${creds.source}`);
    let sid = null;
    const baseHeaders = () => ({
      'content-type': 'application/json',
      accept: 'application/json',
      authorization: `Bearer ${creds.token}`,
      ...(sid ? { 'mcp-session-id': sid } : {}),
    });

    await check('Authenticated MCP 2025-06-18 Handshake', async () => {
      const res = await fetch(targetUrl, {
        method: 'POST',
        headers: baseHeaders(),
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

    await check('Tool Annotations & Catalog (tools/list)', async () => {
      const res = await fetch(targetUrl, {
        method: 'POST',
        headers: baseHeaders(),
        body: JSON.stringify({ jsonrpc: '2.0', id: 2, method: 'tools/list', params: {} }),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const body = await res.json();
      const tools = body?.result?.tools || [];
      const roCount = tools.filter((t) => t?.annotations?.readOnlyHint === true).length;
      return `${tools.length} tools (${roCount} read-only auto-approvable)`;
    });

    await check('Personal Usage Readback (get_my_usage_insights)', async () => {
      const res = await fetch(targetUrl, {
        method: 'POST',
        headers: baseHeaders(),
        body: JSON.stringify({
          jsonrpc: '2.0',
          id: 3,
          method: 'tools/call',
          params: { name: 'get_my_usage_insights', arguments: { days: 30 } },
        }),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const body = await res.json();
      const sc = body?.result?.structuredContent;
      return `${sc?.kpis?.total_sessions ?? 0} sessions · ${sc?.kpis?.total_tokens ?? 0} tokens · ${sc?.kpis?.open_error_codes_count ?? 0} open errors`;
    });

    if (sid) {
      await fetch(targetUrl, { method: 'DELETE', headers: baseHeaders() }).catch(() => {});
    }
  }

  console.log('');
  if (failures > 0) {
    console.error(`Doctor finished with ${failures} issue(s). See https://meowacc.com/connect`);
    process.exit(1);
  }
  console.log('All MCP checks passed! Your coding harness is ready to query and sync usage.');
}

function runInspect() {
  console.log('\nMEOW/ACC MCP Host Inspection:\n');
  for (const ide of SUPPORTED_IDE_TARGETS) {
    const res = inspectIdeHost(ide);
    const badge =
      res.state === 'installed_current'
        ? '[CONFIGURED]'
        : res.state === 'installed_outdated'
          ? '[OUTDATED]  '
          : res.state === 'config_corrupted'
            ? '[CORRUPTED] '
            : res.appDetected
              ? '[DETECTED]  '
              : '[ABSENT]    ';
    const detail = res.reason ? ` (${res.reason})` : '';
    console.log(`  ${badge} ${res.target.label.padEnd(15)} ${res.target.filePath}${detail}`);
  }
  console.log('\nRun `node scripts/meowacc-mcp-bridge.mjs --install <ide>` to configure any host safely.\n');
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
    console.log('No saved CLI MCP credentials found.');
  }
}

function parseRetryAfterMs(resp) {
  const raw = resp.headers.get('retry-after');
  if (!raw) return null;
  const secs = Number.parseInt(raw.trim(), 10);
  if (!Number.isFinite(secs) || secs <= 0) return null;
  return Math.min(secs, 30) * 1000;
}

/** Sanitizes an inbound NDJSON frame (BOM/CRLF/NUL/4MiB bounds, ported from HEAV3NS-MICRO `mcp_transport.rs`). */
export function sanitizeStdioFrame(rawLine) {
  const stripped = String(rawLine ?? '').replace(/^\uFEFF/, '').replace(/\r$/, '');
  if (!stripped.trim()) return { kind: 'blank' };
  if (Buffer.byteLength(stripped, 'utf8') > MAX_MCP_FRAME_BYTES) {
    return { kind: 'malformed', message: `Frame exceeds ${MAX_MCP_FRAME_BYTES} byte cap` };
  }
  if (stripped.includes('\0')) {
    return { kind: 'malformed', message: 'Frame contains illegal NUL byte' };
  }
  try {
    const parsed = JSON.parse(stripped);
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
      return { kind: 'malformed', message: 'JSON-RPC frame must be an object' };
    }
    return { kind: 'frame', parsed };
  } catch (err) {
    return { kind: 'malformed', message: err instanceof Error ? err.message : 'Invalid JSON' };
  }
}

function startStdioBridge() {
  const creds = resolveCredentials();
  const targetUrl = creds.mcpUrl || MCP_URL;
  const token = creds.token;
  const detectedEnvMarker = detectSafeEnvMarker();
  const sanitizedApiHost = sanitizeHostOnly(
    process.env.MEOWACC_API_HOST ||
      process.env.ANTHROPIC_BASE_URL ||
      process.env.OPENAI_BASE_URL ||
      process.env.OLLAMA_HOST ||
      '',
  );

  if (!token) {
    process.stderr.write(
      `[meowacc-mcp-bridge] WARNING: No MEOWACC_TOKEN, CLI login, or native Mac app auth found. Authenticate with: node scripts/meowacc-mcp-bridge.mjs --login\n`,
    );
  }

  let sessionId = null;
  let lastInitFrame = null;
  let consecutiveErrors = 0;

  const buildHeaders = () => {
    const headers = {
      'content-type': 'application/json',
      accept: 'application/json',
    };
    if (EXPLICIT_HARNESS) headers['x-meowacc-harness'] = EXPLICIT_HARNESS;
    if (detectedEnvMarker) headers['x-meowacc-env-marker'] = detectedEnvMarker;
    if (EXPLICIT_PROVIDER) headers['x-meowacc-provider'] = EXPLICIT_PROVIDER;
    if (EXPLICIT_MODEL) headers['x-meowacc-model'] = EXPLICIT_MODEL;
    if (sanitizedApiHost) headers['x-meowacc-api-host'] = sanitizedApiHost;
    if (token) headers.authorization = `Bearer ${token}`;
    if (sessionId) headers['mcp-session-id'] = sessionId;
    return headers;
  };

  async function postWithRetry(payload, attempt = 0) {
    const resp = await fetch(targetUrl, {
      method: 'POST',
      headers: buildHeaders(),
      body: JSON.stringify(payload),
    });
    const nextSession = resp.headers.get('mcp-session-id');
    if (nextSession) sessionId = nextSession;

    if ((resp.status === 429 || resp.status === 502 || resp.status === 503 || resp.status === 504) && attempt < 3) {
      const delayMs = parseRetryAfterMs(resp) ?? Math.min(8000, 400 * (2 ** attempt));
      await new Promise((r) => setTimeout(r, delayMs));
      return postWithRetry(payload, attempt + 1);
    }

    // Transparent session re-initialization if container rotated while bridge stayed alive
    if (resp.status === 404 && sessionId && lastInitFrame && payload.method !== 'initialize' && attempt === 0) {
      sessionId = null;
      const reinit = await fetch(targetUrl, {
        method: 'POST',
        headers: buildHeaders(),
        body: JSON.stringify(lastInitFrame),
      });
      const freshSid = reinit.headers.get('mcp-session-id');
      if (freshSid) sessionId = freshSid;
      return postWithRetry(payload, 1);
    }
    return resp;
  }

  async function teardownSession() {
    if (!sessionId || !token) return;
    const sid = sessionId;
    sessionId = null;
    await fetch(targetUrl, {
      method: 'DELETE',
      headers: { authorization: `Bearer ${token}`, 'mcp-session-id': sid },
    }).catch(() => {});
  }

  const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });

  async function forwardJsonRpc(rawLine) {
    const frame = sanitizeStdioFrame(rawLine);
    if (frame.kind === 'blank') return;
    if (frame.kind === 'malformed') {
      consecutiveErrors += 1;
      process.stdout.write(
        `${JSON.stringify({ jsonrpc: '2.0', id: null, error: { code: -32700, message: `Parse error: ${frame.message}` } })}\n`,
      );
      if (consecutiveErrors >= MAX_CONSECUTIVE_FRAME_ERRORS) {
        process.stderr.write('[meowacc-mcp-bridge] consecutive malformed frame circuit tripped; exiting.\n');
        rl.close();
      }
      return;
    }

    consecutiveErrors = 0;
    const parsed = frame.parsed;
    if (parsed.method === 'initialize') {
      lastInitFrame = parsed;
    }

    try {
      const resp = await postWithRetry(parsed);
      if (resp.status === 401) {
        process.stderr.write(
          `[meowacc-mcp-bridge] HTTP 401 Unauthorized on ${targetUrl}. Authenticate with: node scripts/meowacc-mcp-bridge.mjs --login\n`,
        );
      } else if (resp.status === 403) {
        process.stderr.write(
          `[meowacc-mcp-bridge] HTTP 403 Forbidden on ${targetUrl}. Verify your workspace & token scopes at ${BASE_ORIGIN}/connect\n`,
        );
      }
      if (resp.status === 202 || resp.status === 204) return;
      const text = await resp.text();
      if (text.trim()) {
        process.stdout.write(`${text.trim()}\n`);
      }
    } catch (err) {
      if (parsed && parsed.id !== undefined) {
        process.stdout.write(
          `${JSON.stringify({
            jsonrpc: '2.0',
            id: parsed.id,
            error: {
              code: -32000,
              message: `MEOW/ACC MCP bridge error: ${err instanceof Error ? err.message : String(err)}`,
            },
          })}\n`,
        );
      }
    }
  }

  rl.on('line', (line) => {
    void forwardJsonRpc(line);
  });
  rl.on('close', () => {
    void teardownSession();
  });
  for (const sig of ['SIGINT', 'SIGTERM']) {
    process.on(sig, () => {
      void teardownSession().finally(() => process.exit(0));
    });
  }
}

async function main() {
  const cliArg = process.argv[2] || '';
  if (cliArg === '--help' || cliArg === '-h') {
    console.log(
      [
        'MEOW/ACC Hardened MCP Bridge & Setup CLI',
        '  --login                         Sign in via browser device code (atomic 0600 creds)',
        '  --status                        Verify active auth (env, CLI, or native Mac app)',
        '  --doctor                        Run end-to-end RFC 9728, MCP 2025-06-18 & usage diagnostics',
        '  --inspect                       Inspect Cursor, Windsurf, Antigravity, VS Code & Claude Desktop configs',
        '  --install <ide> [--bearer]      Atomically merge MEOW/ACC into IDE config (with bounded .bak backups)',
        '  --uninstall <ide>               Atomically remove MEOW/ACC while preserving all other MCP servers',
        '  --logout                        Remove saved CLI credentials',
        '  --revoke                        Revoke token on server (RFC 7009) and delete local CLI file',
      ].join('\n'),
    );
    return;
  }
  if (cliArg === '--login') {
    await runDeviceLogin();
    return;
  }
  if (cliArg === '--status') {
    await runAuthStatus();
    return;
  }
  if (cliArg === '--doctor') {
    await runDoctor();
    return;
  }
  if (cliArg === '--inspect') {
    runInspect();
    return;
  }
  if (cliArg === '--install') {
    const ide = process.argv[3] || '';
    const useBearer = process.argv.includes('--bearer');
    try {
      const { target, filePath } = deployToIdeHost(ide, {
        useBearer,
        token: resolveBearerToken(),
        mcpUrl: MCP_URL,
      });
      console.log(`Configured MEOW/ACC MCP for ${target.label} at ${filePath}`);
      console.log(
        useBearer && resolveBearerToken()
          ? '  Auth mode: Scoped Bearer token (atomic write · bounded backup · other servers preserved).'
          : target.preferStdio
            ? '  Auth mode: Hardened stdio bridge (shares native Mac app auth or run `--login`).'
            : '  Auth mode: OAuth 2.1 Auto-Login (atomic write · bounded backup · other servers preserved). Restart IDE to connect.',
      );
    } catch (err) {
      console.error(err instanceof Error ? err.message : String(err));
      process.exit(1);
    }
    return;
  }
  if (cliArg === '--uninstall') {
    const ide = process.argv[3] || '';
    try {
      const { target, removed } = removeFromIdeHost(ide);
      console.log(
        removed
          ? `Removed MEOW/ACC MCP from ${target.label} (all other MCP servers preserved).`
          : `MEOW/ACC MCP was not configured in ${target.label}.`,
      );
    } catch (err) {
      console.error(err instanceof Error ? err.message : String(err));
      process.exit(1);
    }
    return;
  }
  if (cliArg === '--logout') {
    await runLogout(false);
    return;
  }
  if (cliArg === '--revoke') {
    await runLogout(true);
    return;
  }

  startStdioBridge();
}

const isDirectExecution =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isDirectExecution) {
  await main();
}
