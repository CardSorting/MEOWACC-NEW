// [LAYER: UI]
import type { Metadata } from 'next';
import Link from 'next/link';
import { StudioHeader } from '@/components/studio/StudioHeader';
import { StudioFooter } from '@/components/studio/StudioFooter';

export const metadata: Metadata = {
  title: 'Privacy Policy (v2026.12) — MEOW/ACC',
  description:
    'How MEOW/ACC and HEAV3NS-CODE protect your account, Google OAuth identity, and zero-PII structural telemetry.',
};

export default function PrivacyPage() {
  return (
    <div style={{ minHeight: '100vh', display: 'flex', flexDirection: 'column', background: 'var(--blush-50)', color: 'var(--plum-900)' }}>
      <StudioHeader tone="blush" />
      <main
        id="main"
        style={{
          flex: 1,
          width: '100%',
          maxWidth: 780,
          margin: '0 auto',
          padding: 'clamp(36px, 5vw, 64px) var(--page-pad) clamp(64px, 8vw, 96px)',
          display: 'flex',
          flexDirection: 'column',
          gap: 24,
        }}
      >
        <header style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <h1
            style={{
              fontFamily: 'var(--font-studio)',
              fontSize: 'clamp(32px, 4vw, 46px)',
              lineHeight: 1.08,
              letterSpacing: '-0.02em',
            }}
          >
            Privacy Policy
          </h1>
          <p style={{ fontSize: 15, color: 'var(--plum-700)', fontWeight: 700 }}>
            Effective version <code style={{ fontFamily: 'var(--font-mono)' }}>v2026.12</code> · MEOW/ACC &amp; HEAV3NS-CODE
          </p>
        </header>

        <section
          style={{
            background: '#ffffff',
            borderRadius: 20,
            padding: 'clamp(24px, 3vw, 36px)',
            boxShadow: '0 20px 48px -28px rgba(51, 9, 31, 0.18), 0 2px 6px -2px rgba(51, 9, 31, 0.06)',
            display: 'flex',
            flexDirection: 'column',
            gap: 22,
            lineHeight: 1.65,
          }}
        >
          <div>
            <h2 style={{ fontFamily: 'var(--font-studio)', fontSize: 20, marginBottom: 6 }}>
              1. Zero Source Code Leaves Your Mac
            </h2>
            <p style={{ color: 'var(--plum-700)' }}>
              HEAV3NS-CODE enforces a local structural privacy firewall before any bytes leave your
              device. Your source code, prompts, assistant replies, file paths, shell commands, tool
              arguments, and model API keys are never transmitted to or stored by MEOW/ACC.
            </p>
          </div>

          <div>
            <h2 style={{ fontFamily: 'var(--font-studio)', fontSize: 20, marginBottom: 6 }}>
              2. Account &amp; Google OAuth Data
            </h2>
            <p style={{ color: 'var(--plum-700)' }}>
              When you sign in with Google or email, MEOW/ACC requests only the minimal OpenID
              Connect scopes (<code style={{ fontFamily: 'var(--font-mono)' }}>openid email profile</code>)
              needed to verify your email address, display name, and workspace seat membership.
              Browser sessions are stored exclusively in HttpOnly cookies and can be revoked
              individually at any time from your{' '}
              <Link href="/account/sessions" style={{ color: 'var(--pink-700)', fontWeight: 800 }}>
                Active Sessions
              </Link>{' '}
              page.
            </p>
          </div>

          <div>
            <h2 style={{ fontFamily: 'var(--font-studio)', fontSize: 20, marginBottom: 6 }}>
              3. Zero-PII Structural Telemetry
            </h2>
            <p style={{ color: 'var(--plum-700)' }}>
              With your explicit consent, HEAV3NS-CODE streams strictly structural execution metrics
              (model identifier, turn latency waterfall, prompt-cache hit ratio, verified ship
              outcome, aggregate line counts, and metered USD) attributed only to your salted
              workspace seat hash to power Velocity Rankings, team budget guardrails, and quarterly
              OPEX accounting statements.
            </p>
          </div>

          <div>
            <h2 style={{ fontFamily: 'var(--font-studio)', fontSize: 20, marginBottom: 6 }}>
              4. Billing &amp; Subprocessors
            </h2>
            <p style={{ color: 'var(--plum-700)' }}>
              Paid Studio and Enterprise subscriptions are processed by Stripe. MEOW/ACC never stores
              raw payment card numbers on its servers. For data inquiries or account deletion
              requests, contact{' '}
              <a
                href="mailto:willcruzdesigner@gmail.com"
                style={{ color: 'var(--pink-700)', fontWeight: 800 }}
              >
                willcruzdesigner@gmail.com
              </a>
              .
            </p>
          </div>
        </section>
      </main>
      <StudioFooter />
    </div>
  );
}
