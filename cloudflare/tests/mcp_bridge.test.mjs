// [LAYER: UI]
import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

import {
  MAX_BACKUP_FILES,
  MAX_MCP_FRAME_BYTES,
  deployToIdeHost,
  inspectIdeHost,
  posixShellQuote,
  removeFromIdeHost,
  resolveCredentials,
  sanitizeStdioFrame,
} from "../../scripts/meowacc-mcp-bridge.mjs";

function makeTempHome() {
  return fs.mkdtempSync(path.join(os.tmpdir(), "meowacc-mcp-bridge-test-"));
}

test("mcp-bridge atomic deploy preserves existing servers, rotates bounded backups, and cleanly removes", () => {
  const homeDir = makeTempHome();
  try {
    const cursorPath = path.join(homeDir, ".cursor", "mcp.json");
    fs.mkdirSync(path.dirname(cursorPath), { recursive: true });
    fs.writeFileSync(
      cursorPath,
      JSON.stringify({ mcpServers: { existing_tool: { url: "https://example.test/mcp" } } }, null, 2),
      "utf8"
    );

    const before = inspectIdeHost("cursor", { homeDir, applicationsDir: path.join(homeDir, "Apps") });
    assert.equal(before.state, "not_configured");
    assert.equal(before.appDetected, true);

    // Run 5 deployments to verify bounded backup rotation (max 3 .bak files)
    for (let i = 0; i < 5; i += 1) {
      deployToIdeHost("cursor", { homeDir, mcpUrl: "https://meowacc.com/mcp" });
    }

    const after = inspectIdeHost("cursor", { homeDir, applicationsDir: path.join(homeDir, "Apps") });
    assert.equal(after.state, "installed_current");

    const written = JSON.parse(fs.readFileSync(cursorPath, "utf8"));
    assert.equal(written.mcpServers.existing_tool.url, "https://example.test/mcp");
    assert.equal(written.mcpServers.meowacc.url, "https://meowacc.com/mcp");

    const backups = fs
      .readdirSync(path.dirname(cursorPath))
      .filter((f) => f.startsWith("mcp.json.meowacc-") && f.endsWith(".bak"));
    assert.ok(
      backups.length >= 1 && backups.length <= MAX_BACKUP_FILES,
      `expected 1..=${MAX_BACKUP_FILES} backups, got ${backups.length}`
    );

    const removed = removeFromIdeHost("cursor", { homeDir });
    assert.equal(removed.removed, true);
    const postRemove = JSON.parse(fs.readFileSync(cursorPath, "utf8"));
    assert.equal(postRemove.mcpServers.meowacc, undefined);
    assert.equal(postRemove.mcpServers.existing_tool.url, "https://example.test/mcp");
  } finally {
    fs.rmSync(homeDir, { recursive: true, force: true });
  }
});

test("mcp-bridge fails closed on malformed JSON and non-object servers section", () => {
  const homeDir = makeTempHome();
  try {
    const windsurfPath = path.join(homeDir, ".codeium", "windsurf", "mcp_config.json");
    fs.mkdirSync(path.dirname(windsurfPath), { recursive: true });
    fs.writeFileSync(windsurfPath, "{ invalid json", "utf8");

    const inspected = inspectIdeHost("windsurf", { homeDir, applicationsDir: path.join(homeDir, "Apps") });
    assert.equal(inspected.state, "config_corrupted");

    assert.throws(() => deployToIdeHost("windsurf", { homeDir }), /malformed JSON/i);
    assert.equal(fs.readFileSync(windsurfPath, "utf8"), "{ invalid json");

    fs.writeFileSync(windsurfPath, JSON.stringify({ mcpServers: ["not-an-object"] }), "utf8");
    assert.throws(() => deployToIdeHost("windsurf", { homeDir }), /must be a JSON object/i);
  } finally {
    fs.rmSync(homeDir, { recursive: true, force: true });
  }
});

test("mcp-bridge shares native HEAV3NS-MICRO / MEOWACC Mac app credentials with strict priority", () => {
  const homeDir = makeTempHome();
  try {
    const nativePath = path.join(homeDir, ".heav3ns", "meowacc_auth.json");
    fs.mkdirSync(path.dirname(nativePath), { recursive: true });
    fs.writeFileSync(
      nativePath,
      JSON.stringify({
        bearer_token: "meow_tok_native_mac_1234567890",
        endpoint_url: "https://meowacc.com",
        org_name: "Native Mac Studio",
        seat_status: "active",
      }),
      "utf8"
    );

    const fromNative = resolveCredentials({ homeDir, env: {} });
    assert.equal(fromNative.token, "meow_tok_native_mac_1234567890");
    assert.match(fromNative.source, /^native:/);
    assert.equal(fromNative.mcpUrl, "https://meowacc.com/mcp");

    const fromEnv = resolveCredentials({
      homeDir,
      env: { MEOWACC_TOKEN: "meow_tok_env_override_999" },
    });
    assert.equal(fromEnv.token, "meow_tok_env_override_999");
    assert.equal(fromEnv.source, "env:MEOWACC_TOKEN");
  } finally {
    fs.rmSync(homeDir, { recursive: true, force: true });
  }
});

test("mcp-bridge sanitizeStdioFrame and posixShellQuote handle BOM, CRLF, NUL, oversized frames, and spaces", () => {
  const bomFrame = sanitizeStdioFrame('\uFEFF{"jsonrpc":"2.0","id":1,"method":"ping"}\r');
  assert.equal(bomFrame.kind, "frame");
  assert.equal(bomFrame.parsed.method, "ping");

  assert.equal(sanitizeStdioFrame("   ").kind, "blank");
  assert.equal(sanitizeStdioFrame('{"a":"bad\0nul"}').kind, "malformed");
  assert.equal(sanitizeStdioFrame("[").kind, "malformed");
  assert.equal(sanitizeStdioFrame("x".repeat(MAX_MCP_FRAME_BYTES + 16)).kind, "malformed");

  assert.equal(posixShellQuote("/usr/local/bin/heav3ns-micro"), "/usr/local/bin/heav3ns-micro");
  assert.equal(
    posixShellQuote("/Users/bozoegg/Desktop/HEAV3NS-MICRO copy/target/release/heav3ns-micro"),
    "'/Users/bozoegg/Desktop/HEAV3NS-MICRO copy/target/release/heav3ns-micro'"
  );
  assert.equal(posixShellQuote("it's"), "'it'\\''s'");
});
