// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../src/components/studio/StudioPageFrame';
import { ConnectHubClient } from '../../src/components/mcp/ConnectHubClient';
import '../account/account.css';
import '../ops/ops-shell.css';
import '../../src/components/mcp/mcp-connect.css';
import './connect.css';

export const metadata: Metadata = {
  title: 'Connect MCP Coding Tools — MEOW/ACC',
  description:
    'Connect Claude Code, Cursor, Codex CLI, VS Code, Windsurf, Antigravity, or any MCP client in 30 seconds to track coding usage, sessions, KV-cache savings, and error fixes with zero PII.',
  alternates: { canonical: '/connect' },
};

export default function ConnectPage() {
  return (
    <StudioPageFrame preset="connect">
      <ConnectHubClient />
    </StudioPageFrame>
  );
}
