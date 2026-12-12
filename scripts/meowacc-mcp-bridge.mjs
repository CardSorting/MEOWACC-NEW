#!/usr/bin/env node
// [LAYER: INFRASTRUCTURE]
// Zero-dependency MCP Stdio-to-Streamable-HTTP Bridge for MEOW/ACC (`/mcp`).
// Allows legacy stdio-only coding harnesses (e.g. Aider or local MCP wrappers) to
// stream zero-PII turn telemetry to https://meowacc.com/mcp.
//
// Usage:
//   MEOWACC_HARNESS=aider node scripts/meowacc-mcp-bridge.mjs
//   MEOWACC_MCP_URL=https://meowacc.com/mcp MEOWACC_HARNESS=my-agent MEOWACC_TOKEN=... node scripts/meowacc-mcp-bridge.mjs

import readline from 'node:readline';

const MCP_URL = (process.env.MEOWACC_MCP_URL || 'https://meowacc.com/mcp').trim();
const HARNESS = (process.env.MEOWACC_HARNESS || 'custom-mcp').trim();
const TOKEN = (process.env.MEOWACC_TOKEN || '').trim();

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
    'x-meowacc-harness': HARNESS,
  };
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
