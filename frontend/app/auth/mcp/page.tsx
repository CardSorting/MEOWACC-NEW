// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { McpAuthorizeClient } from '@/components/auth/McpAuthorizeClient';
import '../auth.css';

export const metadata: Metadata = {
  title: 'Authorize MCP Coding Harness — MEOW/ACC',
  description:
    'Authenticate your AI coding harness via OAuth 2.1 + PKCE S256 with your active MEOW/ACC Solo, Studio, or Enterprise tier.',
};

export default function AuthMcpPage() {
  return (
    <div className="auth-shell">
      <StudioHeader tone="blush" current="auth" />
      <main id="main" className="auth-main">
        <McpAuthorizeClient />
      </main>
      <StudioFooter />
    </div>
  );
}
