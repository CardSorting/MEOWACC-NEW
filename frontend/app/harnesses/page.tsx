// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { HarnessesClient } from '@/components/rankings/HarnessesClient';
import '../rankings/rankings.css';
import '../rankings/tokenomics-market.css';
import '../rankings/harness-trends.css';
import '@/components/mcp/mcp-connect.css';

export const metadata: Metadata = {
  title: 'AI Coding Harness Token Rankings & MCP Sync — MEOW/ACC',
  description:
    'Live token volume, Verified Token Cap (vTOK), and KV-cache rankings across MEOWACC, Claude Code, Cursor, Codex CLI, Windsurf, Antigravity, Cline, Roo Code, OpenCode, and custom MCP harnesses.',
  alternates: { canonical: '/harnesses' },
};

export default function HarnessesPage() {
  return (
    <>
      <StudioHeader tone="blush" current="harnesses" />
      <HarnessesClient />
      <StudioFooter />
    </>
  );
}
