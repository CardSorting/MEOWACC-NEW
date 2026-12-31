// [LAYER: UI]
//! MEOW/ACC Streamable HTTP MCP Server (`/mcp`, `/.well-known/mcp.json`).
//!
//! Enables external AI coding harnesses (Claude Code, Cursor, Codex CLI, Windsurf,
//! Antigravity, Cline, Roo Code, OpenCode, Aider, Zed AI, Continue, Factory Droid,
//! Warp AI, Kiro, Amazon Q, custom harnesses) to sync zero-PII verified turn telemetry
//! and query live ecosystem tokenomics over MCP 2025-03-26 Streamable HTTP JSON-RPC 2.0.
//!
//! Features:
//! - Stateful `Mcp-Session-Id` handshake memory (`clientInfo.{name,title,websiteUrl,version}`,
//!   `capabilities.experimental`, `X-Extension-Id`, `Sec-CH-UA`, `X-MEOWACC-Env-Marker`, `X-MEOWACC-Api-Host`)
//! - 8-tier Factory-driven harness auto-classification (`classify_harness`)
//! - 6-tier endpoint & wire-format provider/model auto-identification (`classify_provider_and_model`)
//! - Atomic single-turn (`report_turn_telemetry`) and multi-turn batch (`report_turn_batch`) sync

mod discovery;
mod protocol;
mod resources;
mod tools_dispatch;
mod tools_schema;
mod tools_telemetry;

pub use self::discovery::mcp_router;
