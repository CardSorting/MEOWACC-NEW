// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { DeviceApproveClient } from '../../../src/components/auth/DeviceApproveClient';
import '../auth.css';

export const metadata: Metadata = {
  title: 'Authorize MCP Harness or Device — MEOW/ACC',
  description:
    'Link your local MEOWACC installation to your MEOW/ACC workspace and plan, and review Terms, Privacy, and Structural Telemetry agreements.',
};

export default function AuthDevicePage() {
  return (
    <StudioPageFrame preset="auth">
      <DeviceApproveClient />
    </StudioPageFrame>
  );
}
