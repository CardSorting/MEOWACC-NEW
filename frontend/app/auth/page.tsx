// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { AuthPageClient } from '@/components/auth/AuthPageClient';
import './auth.css';

export const metadata: Metadata = {
  title: 'Sign In & Provision Workspace — MEOW/ACC',
  description:
    'Sign in or create a MEOW/ACC account with HttpOnly session cookies, multi-workspace access, and Pro Desk telemetry entitlement.',
};

export default function AuthPage() {
  return (
    <div className="auth-shell">
      <StudioHeader tone="blush" current="auth" />
      <main id="main" className="auth-main">
        <AuthPageClient />
      </main>
      <StudioFooter />
    </div>
  );
}
