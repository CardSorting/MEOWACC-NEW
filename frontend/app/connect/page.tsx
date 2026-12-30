// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { ConnectHubClient } from '@/components/mcp/ConnectHubClient';
import '../account/account.css';
import '../ops/ops-shell.css';
import '@/components/mcp/mcp-connect.css';
import './connect.css';

export const metadata: Metadata = {
  title: 'Connect MCP Coding Tools — MEOW/ACC',
  description:
    'Connect Claude Code, Cursor, Codex CLI, VS Code, Windsurf, Antigravity, or any MCP client in 30 seconds to track coding usage, sessions, KV-cache savings, and error fixes with zero PII.',
  alternates: { canonical: '/connect' },
};

export default function ConnectPage() {
  return (
    <div className="acct-shell">
      <StudioHeader tone="blush" current="connect" />
      <main id="main" style={{ flex: 1 }}>
        <ConnectHubClient />
      </main>
      <StudioFooter />
    </div>
  );
}
