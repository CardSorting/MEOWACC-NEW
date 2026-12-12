// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';
import { SettingsPageClient } from '@/components/settings/SettingsPageClient';
import './settings.css';
import '../ops/ops-shell.css';

export const metadata: Metadata = {
  title: 'Account & Dashboard Settings — MEOW/ACC',
  description:
    'Configure MEOW/ACC profile identity, default Velocity Rankings lenses, FinOps break-even rates, governance guardrails, and password security.',
};

export default function SettingsPage() {
  return (
    <div className="set-shell">
      <StudioHeader tone="blush" current="settings" />
      <main id="main" style={{ flex: 1 }}>
        <SettingsPageClient />
      </main>
      <StudioFooter />
    </div>
  );
}
