// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { McpAuthorizeClient } from '../../../src/components/auth/McpAuthorizeClient';
import '../auth.css';

export const metadata: Metadata = {
  title: 'Authorize MCP Coding Harness — MEOW/ACC',
  description:
    'Authenticate your AI coding harness via OAuth 2.1 + PKCE S256 with your active MEOW/ACC Solo, Studio, or Enterprise tier.',
};

export default function AuthMcpPage() {
  return (
    <StudioPageFrame preset="auth">
      <McpAuthorizeClient />
    </StudioPageFrame>
  );
}
