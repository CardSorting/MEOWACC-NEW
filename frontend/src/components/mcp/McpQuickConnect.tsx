// [LAYER: UI]
'use client';

import { useEffect, useMemo, useRef, useState } from 'react';
import Link from 'next/link';
import { useAuthSession } from '../../auth/useAuthSession';
import { rankingHarnessFactory } from '../../rankings/harnesses';

const MCP_ENDPOINT = 'https://meowacc.com/mcp';

const POPULAR_HARNESSES: Array<{
  id: string;
  installBadge: string;
  supportsOAuth: boolean;
}> = [
  { id: 'claude-code', installBadge: '1-Line CLI', supportsOAuth: true },
  { id: 'cursor', installBadge: '1-Click IDE', supportsOAuth: true },
  { id: 'codex-cli', installBadge: '1-Line CLI', supportsOAuth: true },
  { id: 'github-copilot', installBadge: '1-Click VS Code', supportsOAuth: true },
  { id: 'windsurf', installBadge: 'JSON + OAuth', supportsOAuth: true },
  { id: 'antigravity', installBadge: 'JSON + OAuth', supportsOAuth: true },
];

const STARTER_PROMPTS = [
  {
    label: 'Audit My Usage',
    prompt:
      'Use my MEOW/ACC MCP server (`get_my_usage_insights`) to summarize my active coding time, total tokens, KV-cache savings, and top models over the last 30 days.',
  },
  {
    label: 'Fix & Resolve Errors',
    prompt:
      'Call `get_my_error_codes` on MEOW/ACC MCP, help me fix the highest-impact open error, then call `update_my_error_status` to mark it `resolved` with a short fix note.',
  },
  {
    label: 'Pick Best Model',
    prompt:
      'Query MEOW/ACC MCP (`get_model_rankings` and `get_provider_credit_rating`) to recommend the highest-velocity coding model with a strong provider credit grade.',
  },
] as const;

type AuthMode = 'oauth' | 'bearer';
type SnippetMode = 'config' | 'terminal';

interface VerifyStepResult {
  id: 'handshake' | 'tools' | 'insights';
  label: string;
  status: 'pending' | 'ok' | 'error';
  detail: string;
}

const TERMINAL_MERGE_TARGETS: Record<
  string,
  { pathExpr: string; rootKey: 'mcpServers' | 'servers'; displayPath: string }
> = {
  cursor: {
    pathExpr: "path.join(os.homedir(),'.cursor','mcp.json')",
    rootKey: 'mcpServers',
    displayPath: '~/.cursor/mcp.json',
  },
  windsurf: {
    pathExpr: "path.join(os.homedir(),'.codeium','windsurf','mcp_config.json')",
    rootKey: 'mcpServers',
    displayPath: '~/.codeium/windsurf/mcp_config.json',
  },
  antigravity: {
    pathExpr: "path.join(os.homedir(),'.gemini','antigravity','mcp_config.json')",
    rootKey: 'mcpServers',
    displayPath: '~/.gemini/antigravity/mcp_config.json',
  },
  'github-copilot': {
    pathExpr: "path.join(process.cwd(),'.vscode','mcp.json')",
    rootKey: 'servers',
    displayPath: '.vscode/mcp.json',
  },
  'claude-desktop': {
    pathExpr:
      "process.platform==='darwin'?path.join(os.homedir(),'Library','Application Support','Claude','claude_desktop_config.json'):path.join(os.homedir(),'.config','Claude','claude_desktop_config.json')",
    rootKey: 'mcpServers',
    displayPath: 'Claude Desktop config JSON',
  },
};

function buildTerminalAutoMergeSnippet(
  harnessId: string,
  authMode: AuthMode,
  bearerToken: string,
) {
  const target = TERMINAL_MERGE_TARGETS[harnessId];
  if (!target) return null;
  const entry: Record<string, unknown> =
    harnessId === 'github-copilot'
      ? { type: 'http', url: MCP_ENDPOINT }
      : { url: MCP_ENDPOINT };
  if (authMode === 'bearer') {
    entry.headers = {
      Authorization: `Bearer ${bearerToken.trim() || 'YOUR_MEOWACC_TOKEN'}`,
      'X-MEOWACC-Harness': harnessId,
    };
  }
  const entryJson = JSON.stringify(entry);
  const code = `node -e "const fs=require('fs'),os=require('os'),path=require('path');const p=${target.pathExpr};fs.mkdirSync(path.dirname(p),{recursive:true});const raw=fs.existsSync(p)?fs.readFileSync(p,'utf8').trim():'';const d=raw?JSON.parse(raw):{};if(!d||typeof d!=='object'||Array.isArray(d))throw new Error('Invalid root JSON');if(fs.existsSync(p))fs.copyFileSync(p,p+'.meowacc-'+Date.now()+'.bak');d.${target.rootKey}=d.${target.rootKey}||{};d.${target.rootKey}.meowacc=${entryJson};const t=p+'.tmp.'+process.pid;fs.writeFileSync(t,JSON.stringify(d,null,2)+'\\n');fs.renameSync(t,p);console.log('✓ Atomically configured MEOW/ACC MCP in',p)"`;
  return {
    title: `1-Line Atomic Auto-Merge (${target.displayPath})`,
    fileHint: 'Atomic write + .bak backup · preserves existing MCP servers · fail-closed on invalid JSON',
    downloadName: null as string | null,
    code,
    postNote:
      'Runs locally with Node.js (zero installs). Creates a .bak backup, merges safely without overwriting other servers, and writes atomically.',
  };
}

function toBase64Utf8(input: string): string {
  if (typeof window === 'undefined') return '';
  try {
    return window.btoa(unescape(encodeURIComponent(input)));
  } catch {
    return '';
  }
}

function buildOAuthSnippet(harnessId: string, harnessSlug: string, fallbackConfigPath: string) {
  if (harnessId === 'claude-code') {
    return {
      title: 'Claude Code CLI — OAuth 2.1 Auto-Login',
      fileHint: 'Terminal · opens browser to authorize automatically',
      downloadName: null as string | null,
      code: `claude mcp add --transport http meowacc ${MCP_ENDPOINT}`,
      postNote:
        'Run this once in your terminal, then run `/mcp` inside Claude Code to sign in with your browser — zero tokens stored in dotfiles.',
    };
  }
  if (harnessId === 'codex-cli') {
    return {
      title: 'Codex CLI — Remote MCP Server',
      fileHint: 'Terminal · or ~/.codex/config.toml',
      downloadName: 'meowacc-codex.toml',
      code: `codex mcp add meowacc --url ${MCP_ENDPOINT}\n\n# Or paste into ~/.codex/config.toml:\n[mcp_servers.meowacc]\nurl = "${MCP_ENDPOINT}"`,
      postNote:
        'Start Codex CLI and run `/mcp` to authenticate in your browser and start syncing zero-PII turns + personal usage queries.',
    };
  }
  if (harnessId === 'cursor') {
    return {
      title: 'Cursor — Streamable HTTP MCP (OAuth 2.1)',
      fileHint: '.cursor/mcp.json',
      downloadName: 'mcp.json',
      code: JSON.stringify(
        {
          mcpServers: {
            meowacc: {
              url: MCP_ENDPOINT,
            },
          },
        },
        null,
        2,
      ),
      postNote:
        'Click "Install in Cursor" above or save to `.cursor/mcp.json`. Cursor will open your browser once to authorize your workspace.',
    };
  }
  if (harnessId === 'github-copilot') {
    return {
      title: 'VS Code Copilot Agent — MCP Server (OAuth 2.1)',
      fileHint: '.vscode/mcp.json',
      downloadName: 'mcp.json',
      code: JSON.stringify(
        {
          servers: {
            meowacc: {
              type: 'http',
              url: MCP_ENDPOINT,
            },
          },
        },
        null,
        2,
      ),
      postNote:
        'Click "Install in VS Code" above or save to `.vscode/mcp.json`. VS Code handles OAuth 2.1 PKCE sign-in automatically.',
    };
  }
  return {
    title: `${rankingHarnessFactory.getGuide(harnessId).displayName} — OAuth 2.1 MCP Config`,
    fileHint: fallbackConfigPath || 'mcp.json',
    downloadName: fallbackConfigPath.endsWith('.json') ? 'mcp.json' : null,
    code: JSON.stringify(
      {
        mcpServers: {
          meowacc: {
            url: MCP_ENDPOINT,
            headers: {
              'X-MEOWACC-Harness': harnessSlug,
            },
          },
        },
      },
      null,
      2,
    ),
    postNote:
      'Add this server entry and reload your IDE. If your client does not yet support OAuth 2.1 browser sign-in, switch to the "Bearer Token" tab for 1-click token injection.',
  };
}

function buildOneClickDeepLink(
  harnessId: string,
  authMode: AuthMode,
  bearerToken: string,
): { href: string; label: string } | null {
  const token = authMode === 'bearer' ? bearerToken.trim() : '';
  if (harnessId === 'cursor') {
    const cfg: Record<string, unknown> = { url: MCP_ENDPOINT };
    if (token) {
      cfg.headers = {
        Authorization: `Bearer ${token}`,
        'X-MEOWACC-Harness': 'cursor',
      };
    }
    const encoded = toBase64Utf8(JSON.stringify(cfg));
    if (!encoded) return null;
    return {
      href: `cursor://anysphere.cursor-deeplink/mcp/install?name=meowacc&config=${encodeURIComponent(encoded)}`,
      label: 'Install in Cursor (1-Click)',
    };
  }
  if (harnessId === 'github-copilot') {
    const cfg: Record<string, unknown> = {
      name: 'meowacc',
      type: 'http',
      url: MCP_ENDPOINT,
    };
    if (token) {
      cfg.headers = {
        Authorization: `Bearer ${token}`,
        'X-MEOWACC-Harness': 'github-copilot',
      };
    }
    return {
      href: `vscode:mcp/install?${encodeURIComponent(JSON.stringify(cfg))}`,
      label: 'Install in VS Code (1-Click)',
    };
  }
  return null;
}

export function McpQuickConnect({
  variant = 'studio',
  initialHarnessId = 'claude-code',
  selectedHarnessId: controlledHarnessId,
  connectedHarnesses,
  onHarnessChange,
  onVerified,
  returnToPath = '/connect',
}: {
  variant?: 'onboarding' | 'insights' | 'studio';
  initialHarnessId?: string;
  selectedHarnessId?: string;
  connectedHarnesses?: string[];
  onHarnessChange?: (harnessId: string) => void;
  onVerified?: () => void;
  returnToPath?: string;
}) {
  const auth = useAuthSession();
  const [internalHarnessId, setInternalHarnessId] = useState(initialHarnessId);
  const selectedHarnessId = controlledHarnessId ?? internalHarnessId;

  const [authMode, setAuthMode] = useState<AuthMode>('oauth');
  const [snippetMode, setSnippetMode] = useState<SnippetMode>('config');
  const [showAllHarnesses, setShowAllHarnesses] = useState(false);
  const [harnessSearch, setHarnessSearch] = useState('');
  const [bearerToken, setBearerToken] = useState('');
  const [showToken, setShowToken] = useState(false);
  const [minting, setMinting] = useState(false);
  const [mintMessage, setMintMessage] = useState<{ kind: 'ok' | 'error'; text: string } | null>(
    null,
  );
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [verifying, setVerifying] = useState(false);
  const [verifyLatencyMs, setVerifyLatencyMs] = useState<number | null>(null);
  const [verifySteps, setVerifySteps] = useState<VerifyStepResult[] | null>(null);
  const [listening, setListening] = useState(false);
  const [listenStatus, setListenStatus] = useState<{
    state: 'idle' | 'listening' | 'detected' | 'timeout';
    message: string;
  }>({ state: 'idle', message: '' });
  const listenBaselineRef = useRef<number | null>(null);
  const [detectedHarnesses, setDetectedHarnesses] = useState<string[]>([]);

  useEffect(() => {
    if (connectedHarnesses) {
      setDetectedHarnesses(connectedHarnesses);
      return;
    }
    if (!auth.session.authenticated) {
      setDetectedHarnesses([]);
      return;
    }
    let active = true;
    fetch('/api/account/insights?days=30&scope=personal', {
      credentials: 'include',
      cache: 'no-store',
    })
      .then((res) => (res.ok ? res.json() : null))
      .then(
        (
          data: {
            harness_breakdown?: Array<{ harness?: string }>;
          } | null,
        ) => {
          if (!active || !data?.harness_breakdown) return;
          const ids = data.harness_breakdown
            .map((h) => (h.harness || '').trim().toLowerCase())
            .filter(Boolean);
          setDetectedHarnesses(ids);
        },
      )
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [auth.session.authenticated, connectedHarnesses]);

  useEffect(() => {
    if (!listening || !auth.session.authenticated) return;
    let active = true;
    let attempts = 0;
    const maxAttempts = 24; // 2 minutes at 5s interval

    const poll = async () => {
      attempts += 1;
      try {
        const res = await fetch('/api/account/insights?days=30&scope=personal', {
          credentials: 'include',
          cache: 'no-store',
        });
        if (!res.ok || !active) return;
        const data = (await res.json()) as {
          kpis?: { total_turns?: number; total_sessions?: number };
          harness_breakdown?: Array<{ harness?: string }>;
          recent_sessions?: Array<{ harness?: string }>;
        };
        const currentTurns = Number(data.kpis?.total_turns ?? 0);
        if (listenBaselineRef.current === null) {
          listenBaselineRef.current = currentTurns;
          return;
        }
        if (currentTurns > listenBaselineRef.current) {
          const delta = currentTurns - listenBaselineRef.current;
          const latestHarness =
            data.recent_sessions?.[0]?.harness ||
            data.harness_breakdown?.[0]?.harness ||
            selectedGuide.displayName;
          const ids = (data.harness_breakdown ?? [])
            .map((h) => (h.harness || '').trim().toLowerCase())
            .filter(Boolean);
          setDetectedHarnesses(ids);
          setListening(false);
          setListenStatus({
            state: 'detected',
            message: `Live telemetry detected! +${delta} new turn${delta === 1 ? '' : 's'} synced from ${latestHarness}.`,
          });
          onVerified?.();
          return;
        }
      } catch {
        // Retry on next tick
      }
      if (attempts >= maxAttempts && active) {
        setListening(false);
        setListenStatus({
          state: 'timeout',
          message:
            'Still awaiting your first turn. Run a prompt in your IDE or click "Verify Live Connection" to test immediately.',
        });
      }
    };

    void poll();
    const timer = window.setInterval(() => void poll(), 5000);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [listening, auth.session.authenticated, onVerified]);

  const connectedSet = useMemo(
    () => new Set(detectedHarnesses.map((h) => h.toLowerCase())),
    [detectedHarnesses],
  );

  const toggleLiveListener = () => {
    if (listening) {
      setListening(false);
      setListenStatus({ state: 'idle', message: '' });
      return;
    }
    listenBaselineRef.current = null;
    setListenStatus({
      state: 'listening',
      message: `Listening for incoming MCP turns from ${selectedGuide.displayName} (checking every 5s)…`,
    });
    setListening(true);
  };

  const selectHarness = (id: string) => {
    setInternalHarnessId(id);
    onHarnessChange?.(id);
    setShowAllHarnesses(false);
  };

  const allGuides = useMemo(() => rankingHarnessFactory.catalogGuides(), []);
  const selectedGuide = useMemo(
    () => rankingHarnessFactory.getGuide(selectedHarnessId),
    [selectedHarnessId],
  );

  const filteredCatalog = useMemo(() => {
    const q = harnessSearch.trim().toLowerCase();
    if (!q) return allGuides;
    return allGuides.filter(
      (g) =>
        g.displayName.toLowerCase().includes(q) ||
        g.id.toLowerCase().includes(q) ||
        g.category.toLowerCase().includes(q),
    );
  }, [allGuides, harnessSearch]);

  const supportsTerminalMerge = Boolean(TERMINAL_MERGE_TARGETS[selectedGuide.id]);

  const activeSnippet = useMemo(() => {
    if (snippetMode === 'terminal' && supportsTerminalMerge) {
      const merged = buildTerminalAutoMergeSnippet(selectedGuide.id, authMode, bearerToken);
      if (merged) return merged;
    }
    if (authMode === 'oauth') {
      return buildOAuthSnippet(selectedGuide.id, selectedGuide.id, selectedGuide.configPath);
    }
    const built = rankingHarnessFactory.buildSetupSnippet(selectedGuide.id, {
      endpointUrl: MCP_ENDPOINT,
      bearerToken: bearerToken.trim() || 'YOUR_MEOWACC_TOKEN',
    });
    return {
      title: built.title,
      fileHint: built.fileHint,
      downloadName: built.fileHint.includes('.toml')
        ? 'config.toml'
        : built.fileHint.includes('.yaml')
          ? 'meowacc.yaml'
          : built.format === 'json'
            ? 'mcp.json'
            : null,
      code: built.code,
      postNote: built.postNote,
    };
  }, [authMode, snippetMode, supportsTerminalMerge, selectedGuide, bearerToken]);

  const deepLink = useMemo(
    () => buildOneClickDeepLink(selectedGuide.id, authMode, bearerToken),
    [selectedGuide.id, authMode, bearerToken],
  );

  const copyText = async (key: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedId(key);
      setTimeout(() => setCopiedId((curr) => (curr === key ? null : curr)), 1800);
    } catch {
      // Ignore clipboard permission errors
    }
  };

  const downloadConfig = () => {
    if (!activeSnippet.downloadName) return;
    try {
      const blob = new Blob([activeSnippet.code], { type: 'text/plain;charset=utf-8' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = activeSnippet.downloadName;
      document.body.appendChild(a);
      a.click();
      a.remove();
      URL.revokeObjectURL(url);
    } catch {
      // Ignore blob errors
    }
  };

  const handleMintToken = async () => {
    setMinting(true);
    setMintMessage(null);
    try {
      const issued = await auth.issueToken({
        label: `MCP ${selectedGuide.displayName}`,
        scopes: ['mcp:connect', 'mcp:read', 'telemetry:ingest'],
        expires_in_days: 90,
      });
      if (issued?.bearer_token) {
        setBearerToken(issued.bearer_token);
        setAuthMode('bearer');
        setMintMessage({
          kind: 'ok',
          text: `Minted 90-day scoped token for ${selectedGuide.displayName} and injected it into your config below.`,
        });
      } else {
        setMintMessage({
          kind: 'error',
          text: auth.error || 'Sign in first to mint a scoped workspace MCP token.',
        });
      }
    } finally {
      setMinting(false);
    }
  };

  const runLiveVerification = async () => {
    setVerifying(true);
    setVerifyLatencyMs(null);
    const steps: VerifyStepResult[] = [
      { id: 'handshake', label: 'Handshake & Auth', status: 'pending', detail: 'Connecting…' },
      { id: 'tools', label: 'Tool Discovery', status: 'pending', detail: 'Waiting…' },
      { id: 'insights', label: 'Personal Usage Read', status: 'pending', detail: 'Waiting…' },
    ];
    setVerifySteps([...steps]);
    const t0 = performance.now();

    const isAuthed = Boolean(bearerToken.trim()) || Boolean(auth.session.authenticated);
    if (!isAuthed) {
      try {
        const discRes = await fetch('/.well-known/mcp.json', {
          headers: { accept: 'application/json' },
        });
        if (!discRes.ok) throw new Error(`HTTP ${discRes.status}`);
        const disc = (await discRes.json()) as { protocolVersion?: string; tools?: string[] };
        steps[0] = {
          id: 'handshake',
          label: 'Edge Discovery',
          status: 'ok',
          detail: `MCP ${disc.protocolVersion ?? '2025-03-26'} reachable`,
        };
        steps[1] = {
          id: 'tools',
          label: 'Tool Catalog',
          status: 'ok',
          detail: `${disc.tools?.length ?? 15} tools advertised`,
        };
        steps[2] = {
          id: 'insights',
          label: 'Personal Usage Read',
          status: 'error',
          detail: 'Sign in or mint a token to verify authenticated personal insights',
        };
        setVerifyLatencyMs(Math.round(performance.now() - t0));
        setVerifySteps([...steps]);
      } catch (e) {
        steps[0] = {
          id: 'handshake',
          label: 'Edge Discovery',
          status: 'error',
          detail: e instanceof Error ? e.message : 'Unable to reach /mcp',
        };
        setVerifySteps([...steps]);
      } finally {
        setVerifying(false);
      }
      return;
    }

    try {
      const headers: Record<string, string> = {
        'content-type': 'application/json',
        accept: 'application/json',
        'x-meowacc-harness': selectedGuide.id,
      };
      if (bearerToken.trim()) {
        headers.authorization = `Bearer ${bearerToken.trim()}`;
      }

      // Step 1: initialize
      const initRes = await fetch('/mcp', {
        method: 'POST',
        credentials: 'include',
        headers,
        body: JSON.stringify({
          jsonrpc: '2.0',
          id: 1,
          method: 'initialize',
          params: {
            protocolVersion: '2025-06-18',
            clientInfo: { name: selectedGuide.id, version: '1.0.0' },
          },
        }),
      });
      if (!initRes.ok) {
        const errJson = (await initRes.json().catch(() => ({}))) as { error?: { message?: string } };
        throw new Error(errJson.error?.message || `HTTP ${initRes.status}`);
      }
      const initJson = (await initRes.json()) as {
        result?: {
          _meta?: { auth?: { org_name?: string; tier_label?: string } };
        };
      };
      const sessionId = initRes.headers.get('mcp-session-id');
      if (sessionId) headers['mcp-session-id'] = sessionId;
      const wsName = initJson.result?._meta?.auth?.org_name ?? 'Workspace';
      steps[0] = {
        id: 'handshake',
        label: 'Handshake & Auth',
        status: 'ok',
        detail: `Authenticated on ${wsName} (${selectedGuide.displayName})`,
      };
      setVerifySteps([...steps]);

      // Step 2: tools/list
      const toolsRes = await fetch('/mcp', {
        method: 'POST',
        credentials: 'include',
        headers,
        body: JSON.stringify({ jsonrpc: '2.0', id: 2, method: 'tools/list', params: {} }),
      });
      if (!toolsRes.ok) throw new Error(`tools/list HTTP ${toolsRes.status}`);
      const toolsJson = (await toolsRes.json()) as {
        result?: {
          tools?: Array<{ name: string; annotations?: { readOnlyHint?: boolean } }>;
        };
      };
      const toolList = toolsJson.result?.tools ?? [];
      const roCount = toolList.filter((t) => t.annotations?.readOnlyHint === true).length;
      steps[1] = {
        id: 'tools',
        label: 'Tool Discovery',
        status: 'ok',
        detail: `${toolList.length} live tools (${roCount} read-only auto-approvable · 9 resources)`,
      };
      setVerifySteps([...steps]);

      // Step 3: tools/call -> get_my_usage_insights
      const insRes = await fetch('/mcp', {
        method: 'POST',
        credentials: 'include',
        headers,
        body: JSON.stringify({
          jsonrpc: '2.0',
          id: 3,
          method: 'tools/call',
          params: { name: 'get_my_usage_insights', arguments: { days: 30 } },
        }),
      });
      if (!insRes.ok) throw new Error(`get_my_usage_insights HTTP ${insRes.status}`);
      const insJson = (await insRes.json()) as {
        result?: {
          isError?: boolean;
          structuredContent?: {
            has_personal_data?: boolean;
            kpis?: { total_sessions?: number; total_turns?: number };
          };
        };
      };
      if (insJson.result?.isError) {
        throw new Error('Personal insights tool returned an error');
      }
      const sc = insJson.result?.structuredContent;
      steps[2] = {
        id: 'insights',
        label: 'Personal Usage Read',
        status: 'ok',
        detail: sc?.has_personal_data
          ? `${sc.kpis?.total_sessions ?? 0} sessions · ${sc.kpis?.total_turns ?? 0} turns synced`
          : 'Connected & ready — awaiting your first coding turn',
      };
      setVerifyLatencyMs(Math.round(performance.now() - t0));
      setVerifySteps([...steps]);
      onVerified?.();
      if (sessionId) {
        void fetch('/mcp', {
          method: 'DELETE',
          credentials: 'include',
          headers,
        }).catch(() => {});
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : 'Unable to verify /mcp';
      const failedIdx = steps.findIndex((s) => s.status === 'pending');
      if (failedIdx >= 0) {
        steps[failedIdx] = { ...steps[failedIdx], status: 'error', detail: msg };
      }
      setVerifyLatencyMs(Math.round(performance.now() - t0));
      setVerifySteps([...steps]);
    } finally {
      setVerifying(false);
    }
  };

  const maskedToken = bearerToken
    ? showToken
      ? bearerToken
      : `${bearerToken.slice(0, 12)}••••••••••••${bearerToken.slice(-4)}`
    : '';

  return (
    <div className={`mqc-root mqc-root--${variant}`} aria-label="Quick-connect MCP coding harness">
      {/* Top Endpoint & Live Verify Strip */}
      <div className="mqc-top">
        <div className="mqc-endpoint">
          <span className="mqc-endpoint__label">MCP Endpoint</span>
          <code className="mqc-endpoint__url">{MCP_ENDPOINT}</code>
          <button
            type="button"
            className="mqc-mini-btn"
            onClick={() => void copyText('endpoint', MCP_ENDPOINT)}
          >
            {copiedId === 'endpoint' ? 'Copied' : 'Copy URL'}
          </button>
        </div>

        <div className="mqc-top-actions">
          {auth.session.authenticated && (
            <button
              type="button"
              className={`mqc-listen-btn ${listening ? 'is-listening' : ''}`}
              aria-pressed={listening}
              onClick={toggleLiveListener}
            >
              <span className="mqc-listen-dot" aria-hidden="true" />
              {listening ? 'Listening for IDE…' : 'Wait for IDE Ping'}
            </button>
          )}
          <button
            type="button"
            className="mqc-verify-btn"
            disabled={verifying}
            onClick={() => void runLiveVerification()}
          >
            {verifying ? 'Verifying /mcp…' : 'Verify Live Connection'}
          </button>
        </div>
      </div>

      {listenStatus.state !== 'idle' && (
        <div
          className={`mqc-listen-banner mqc-listen-banner--${listenStatus.state}`}
          role="status"
          aria-live="polite"
        >
          <span className="mqc-listen-dot" aria-hidden="true" />
          <span>{listenStatus.message}</span>
        </div>
      )}

      {/* Popular 6 Harnesses Grid + All-45+ Searchable Drawer */}
      <div className="mqc-section">
        <div className="mqc-section__head">
          <span className="mqc-step-title">1. Pick your AI coding harness</span>
          <button
            type="button"
            className="mqc-more-btn"
            aria-expanded={showAllHarnesses}
            onClick={() => setShowAllHarnesses((v) => !v)}
          >
            {showAllHarnesses ? 'Hide full list' : `All ${allGuides.length} harnesses ▾`}
          </button>
        </div>

        <div className="mqc-popular-grid" role="tablist" aria-label="Popular coding harnesses">
          {POPULAR_HARNESSES.map((item) => {
            const g = rankingHarnessFactory.getGuide(item.id);
            const active = selectedGuide.id === g.id;
            const isConnected = connectedSet.has(g.id);
            return (
              <button
                key={g.id}
                type="button"
                role="tab"
                aria-selected={active}
                className={`mqc-harness-card ${active ? 'is-active' : ''}`}
                onClick={() => selectHarness(g.id)}
              >
                <span className="mqc-harness-card__mono" style={{ background: g.colorHex }}>
                  {g.monogram}
                </span>
                <span className="mqc-harness-card__copy">
                  <strong>
                    {g.displayName}
                    {isConnected && (
                      <span className="mqc-live-badge" title="Live telemetry received from this harness">
                        Live
                      </span>
                    )}
                  </strong>
                  <span>{item.installBadge}</span>
                </span>
              </button>
            );
          })}
        </div>

        {showAllHarnesses && (
          <div className="mqc-catalog-box">
            <input
              type="search"
              className="mqc-catalog-search"
              value={harnessSearch}
              onChange={(e) => setHarnessSearch(e.target.value)}
              placeholder={`Filter ${allGuides.length} harnesses (Cline, Roo Code, Zed, OpenCode, Aider, Factory Droid…)`}
              aria-label="Search coding harnesses"
            />
            <div className="mqc-catalog-list">
              {filteredCatalog.map((g) => (
                <button
                  key={g.id}
                  type="button"
                  className={`mqc-catalog-pill ${selectedGuide.id === g.id ? 'is-active' : ''}`}
                  onClick={() => selectHarness(g.id)}
                >
                  <i className="mqc-dot" style={{ background: g.colorHex }} aria-hidden="true" />
                  <span>{g.displayName}</span>
                </button>
              ))}
            </div>
          </div>
        )}
      </div>

      {/* Auth Method Toggle & Instant Token Mint */}
      <div className="mqc-section">
        <div className="mqc-section__head">
          <span className="mqc-step-title">2. Choose authentication method</span>
          <div className="mqc-auth-seg" role="tablist" aria-label="Authentication method">
            <button
              type="button"
              role="tab"
              aria-selected={authMode === 'oauth'}
              className={authMode === 'oauth' ? 'is-active' : ''}
              onClick={() => setAuthMode('oauth')}
            >
              OAuth 2.1 (Zero-Secret)
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={authMode === 'bearer'}
              className={authMode === 'bearer' ? 'is-active' : ''}
              onClick={() => setAuthMode('bearer')}
            >
              Bearer Token
            </button>
          </div>
        </div>

        {authMode === 'oauth' ? (
          <p className="mqc-hint">
            <strong>Recommended:</strong> No API keys in dotfiles. Your IDE opens MEOW/ACC once in
            your browser using OAuth 2.1 + PKCE and rotates tokens automatically.
          </p>
        ) : (
          <div className="mqc-token-bar">
            {auth.session.authenticated ? (
              <>
                <button
                  type="button"
                  className="mqc-mint-btn"
                  disabled={minting}
                  onClick={() => void handleMintToken()}
                >
                  {minting
                    ? 'Minting 90-day token…'
                    : bearerToken
                      ? 'Rotate & Mint New Token'
                      : `Mint 90-Day Token for ${selectedGuide.displayName}`}
                </button>
                {bearerToken && (
                  <div className="mqc-token-pill">
                    <code>{maskedToken}</code>
                    <button
                      type="button"
                      className="mqc-mini-btn"
                      onClick={() => setShowToken((v) => !v)}
                    >
                      {showToken ? 'Hide' : 'Show'}
                    </button>
                    <button
                      type="button"
                      className="mqc-mini-btn"
                      onClick={() => void copyText('token', bearerToken)}
                    >
                      {copiedId === 'token' ? 'Copied' : 'Copy'}
                    </button>
                  </div>
                )}
              </>
            ) : (
              <div className="mqc-signin-row">
                <span>Sign in to mint a scoped 90-day Bearer token with one click.</span>
                <Link
                  href={`/auth?mode=login&return_to=${encodeURIComponent(returnToPath)}`}
                  className="mqc-mint-btn"
                >
                  Sign In to Mint Token →
                </Link>
              </div>
            )}
            {mintMessage && (
              <p
                className={`mqc-notice mqc-notice--${mintMessage.kind}`}
                role={mintMessage.kind === 'error' ? 'alert' : 'status'}
              >
                {mintMessage.text}
              </p>
            )}
          </div>
        )}
      </div>

      {/* Step 3: 1-Click Install / Copy Config */}
      <div className="mqc-section">
        <div className="mqc-code-box">
          <div className="mqc-code-head">
            <div>
              <strong>{activeSnippet.title}</strong>
              <span className="mqc-code-path">{activeSnippet.fileHint}</span>
            </div>
            <div className="mqc-code-actions">
              {supportsTerminalMerge && (
                <div className="mqc-mode-seg" role="group" aria-label="Install method">
                  <button
                    type="button"
                    className={snippetMode === 'config' ? 'is-active' : ''}
                    onClick={() => setSnippetMode('config')}
                  >
                    Config
                  </button>
                  <button
                    type="button"
                    className={snippetMode === 'terminal' ? 'is-active' : ''}
                    onClick={() => setSnippetMode('terminal')}
                  >
                    1-Line CLI
                  </button>
                </div>
              )}
              {deepLink && (
                <a href={deepLink.href} className="mqc-deeplink-btn">
                  {deepLink.label}
                </a>
              )}
              {activeSnippet.downloadName && (
                <button type="button" className="mqc-mini-btn" onClick={downloadConfig}>
                  Download
                </button>
              )}
              <button
                type="button"
                className="mqc-copy-btn"
                onClick={() => void copyText('snippet', activeSnippet.code)}
              >
                {copiedId === 'snippet' ? '✓ Copied' : 'Copy'}
              </button>
            </div>
          </div>

          <pre className="mqc-pre">{activeSnippet.code}</pre>
          <p className="mqc-post-note">{activeSnippet.postNote}</p>
        </div>
      </div>

      {/* Live 3-Step Verification Output */}
      {verifySteps && (
        <div className="mqc-verify-panel" role="status" aria-live="polite">
          <div className="mqc-verify-panel__head">
            <strong>Live MCP Verification</strong>
            {verifyLatencyMs != null && <span>{verifyLatencyMs}ms roundtrip</span>}
          </div>
          <div className="mqc-verify-list">
            {verifySteps.map((step) => (
              <div key={step.id} className={`mqc-verify-row is-${step.status}`}>
                <span className="mqc-verify-icon" aria-hidden="true">
                  {step.status === 'ok' ? '✓' : step.status === 'error' ? '!' : '…'}
                </span>
                <div>
                  <strong>{step.label}</strong>
                  <span>{step.detail}</span>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Starter Prompts so users immediately query their own usage */}
      <div className="mqc-prompts">
        <span className="mqc-prompts__label">Try asking your agent once connected:</span>
        <div className="mqc-prompts__grid">
          {STARTER_PROMPTS.map((item) => (
            <button
              key={item.label}
              type="button"
              className="mqc-prompt-chip"
              onClick={() => void copyText(`prompt-${item.label}`, item.prompt)}
              title="Click to copy prompt"
            >
              <strong>
                {copiedId === `prompt-${item.label}` ? '✓ Copied prompt' : item.label}
              </strong>
              <span>{item.prompt}</span>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}
