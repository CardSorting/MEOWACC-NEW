// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../src/components/studio/StudioPageFrame';
import { SettingsPageClient } from '../../src/components/settings/SettingsPageClient';
import './settings.css';
import '../ops/ops-shell.css';

export const metadata: Metadata = {
  title: 'Account & Dashboard Settings — MEOW/ACC',
  description:
    'Configure MEOW/ACC profile identity, default Velocity Rankings lenses, FinOps break-even rates, governance guardrails, and password security.',
};

export default function SettingsPage() {
  return (
    <StudioPageFrame current="settings" shellClassName="set-shell" flexMain>
      <SettingsPageClient />
    </StudioPageFrame>
  );
}
