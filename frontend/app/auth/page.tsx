// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../src/components/studio/StudioPageFrame';
import { AuthPageClient } from '../../src/components/auth/AuthPageClient';
import './auth.css';

export const metadata: Metadata = {
  title: 'Sign In & Provision Workspace — MEOW/ACC',
  description:
    'Sign in or create a MEOW/ACC account with HttpOnly session cookies, multi-workspace access, and Pro Desk telemetry entitlement.',
};

export default function AuthPage() {
  return (
    <StudioPageFrame preset="auth">
      <AuthPageClient />
    </StudioPageFrame>
  );
}
