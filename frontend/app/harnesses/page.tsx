// [LAYER: UI]
import type { Metadata } from 'next';
import { HarnessesClient } from '@/components/rankings/HarnessesClient';

export const metadata: Metadata = {
  title: 'AI Coding Harness Token Rankings & MCP Sync — MEOW/ACC',
  description:
    'Live token volume, Verified Token Cap (vTOK), and KV-cache rankings across HEAV3NS-CODE, Claude Code, Cursor, Codex CLI, Windsurf, Antigravity, Cline, Roo Code, OpenCode, and custom MCP harnesses.',
};

export default function HarnessesPage() {
  return <HarnessesClient />;
}
