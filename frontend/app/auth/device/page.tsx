// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { DeviceApproveClient } from '@/components/auth/DeviceApproveClient';
import '../auth.css';

export const metadata: Metadata = {
  title: 'Authorize MCP Harness or Device — MEOW/ACC',
  description:
    'Link your local HEAV3NS-CODE installation to your MEOW/ACC workspace and plan, and review Terms, Privacy, and Structural Telemetry agreements.',
};

export default function AuthDevicePage() {
  return (
    <div className="auth-shell">
      <StudioHeader tone="blush" current="auth" />
      <main id="main" className="auth-main">
        <DeviceApproveClient />
      </main>
      <StudioFooter />
    </div>
  );
}
