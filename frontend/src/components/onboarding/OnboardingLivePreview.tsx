// [LAYER: UI]
'use client';

import type { AccountTier } from '@/auth/types';
import { FALLBACK_BILLING_PLANS, formatUsdFromCents } from '@/billing/client';
import type { BillingInterval } from '@/billing/types';

export function OnboardingLivePreview({
  workspaceName,
  tier,
  interval,
  finopsEnabled = tier !== 'solo',
  costCenterCode,
  monthlyBudgetUsd,
  archetypeLabel,
  teammateHandle,
  step,
}: {
  workspaceName: string;
  tier: AccountTier;
  interval: BillingInterval;
  finopsEnabled?: boolean;
  costCenterCode: string;
  monthlyBudgetUsd: number;
  archetypeLabel: string;
  teammateHandle?: string;
  step: 2 | 3;
}) {
  const plan =
    FALLBACK_BILLING_PLANS.find((p) => p.tier === tier) ?? FALLBACK_BILLING_PLANS[0];
  const perms = plan.native_permissions;
  const monthlyCents =
    interval === 'annual' ? plan.annual_monthly_price_cents : plan.monthly_price_cents;
  const isSoloNoFinops = tier === 'solo' && !finopsEnabled;

  return (
    <aside className="onb-preview" aria-label="Live MEOWACC workspace preview">
      <div>
        <span className="bill-eyebrow">
          {step === 2 ? 'LIVE ENTITLEMENT PREVIEW' : 'MEOWACC OPERATIONAL HOME'}
        </span>
        <h2 style={{ fontSize: 20, marginTop: 4, color: 'var(--ivory)' }}>
          {workspaceName.trim() || 'Your MEOW/ACC Workspace'}
        </h2>
        <p style={{ fontSize: 12.5, opacity: 0.72, marginTop: 4 }}>
          {isSoloNoFinops
            ? 'Synced automatically to your native Mac app and personal Usage & Insights hub.'
            : 'Synced automatically to your native Mac app and FinOps accounting ledger.'}
        </p>
      </div>

      <div className="onb-preview__mac">
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <div className="onb-preview__dots" aria-hidden="true">
            <span />
            <span />
            <span />
          </div>
          <span
            style={{
              fontFamily: 'var(--font-mono)',
              fontSize: 10,
              textTransform: 'uppercase',
              opacity: 0.75,
            }}
          >
            MEOWACC · {plan.name}
          </span>
        </div>

        <div className="onb-preview__kv">
          <div className="onb-preview__stat">
            <div className="onb-preview__stat-k">PLAN LICENSE</div>
            <div className="onb-preview__stat-v">
              {formatUsdFromCents(monthlyCents)}/mo
            </div>
          </div>
          <div className="onb-preview__stat">
            <div className="onb-preview__stat-k">SEAT CEILING</div>
            <div className="onb-preview__stat-v">
              {perms.seat_limit} seat{perms.seat_limit === 1 ? '' : 's'}
            </div>
          </div>
          <div className="onb-preview__stat">
            <div className="onb-preview__stat-k">MAC WINDOWS</div>
            <div className="onb-preview__stat-v">{perms.max_concurrent_workspaces} parallel</div>
          </div>
          <div className="onb-preview__stat">
            <div className="onb-preview__stat-k">
              {isSoloNoFinops ? 'FINOPS & CAPS' : 'GL COST CENTER'}
            </div>
            <div className="onb-preview__stat-v" style={{ fontFamily: 'var(--font-mono)', fontSize: 13 }}>
              {isSoloNoFinops ? 'Optional (Off)' : costCenterCode || (tier === 'solo' ? 'GL-6420-SOLO' : 'GL-6420-ENG')}
            </div>
          </div>
        </div>

        <div
          style={{
            borderTop: '1px solid rgba(255,255,255,0.12)',
            paddingTop: 10,
            fontSize: 12,
            display: 'flex',
            flexDirection: 'column',
            gap: 6,
          }}
        >
          <div style={{ display: 'flex', justifyContent: 'space-between' }}>
            <span style={{ opacity: 0.7 }}>Archetype</span>
            <strong>{archetypeLabel}</strong>
          </div>
          <div style={{ display: 'flex', justifyContent: 'space-between' }}>
            <span style={{ opacity: 0.7 }}>Advisory Spend Alert</span>
            <strong style={{ fontFamily: 'var(--font-mono)' }}>
              {isSoloNoFinops || monthlyBudgetUsd <= 0
                ? 'No alert · 0% markup'
                : `$${monthlyBudgetUsd.toLocaleString()}/mo · advisory`}
            </strong>
          </div>
          <div style={{ display: 'flex', justifyContent: 'space-between' }}>
            <span style={{ opacity: 0.7 }}>Execution Postures</span>
            <strong style={{ fontFamily: 'var(--font-mono)', fontSize: 11 }}>
              {perms.allowed_postures.join(' / ')}
            </strong>
          </div>
          <div style={{ display: 'flex', justifyContent: 'space-between' }}>
            <span style={{ opacity: 0.7 }}>Agent Swarm &amp; Radar</span>
            <strong>
              {perms.agent_swarm_enabled
                ? perms.critical_review_enabled
                  ? 'Swarm + Critical Review'
                  : 'Enabled'
                : 'Single-Agent'}
            </strong>
          </div>
          {teammateHandle?.trim() && perms.seat_limit > 1 && (
            <div style={{ display: 'flex', justifyContent: 'space-between', color: '#7bf0b8' }}>
              <span>Initial Teammate Seat</span>
              <strong style={{ fontFamily: 'var(--font-mono)' }}>@{teammateHandle.trim()}</strong>
            </div>
          )}
        </div>
      </div>

      <p style={{ fontSize: 11.5, opacity: 0.65, lineHeight: 1.5 }}>
        {isSoloNoFinops ? (
          <>
            Zero FinOps setup required on Solo. Turn on optional personal spend alerts anytime in{' '}
            <strong style={{ color: 'var(--ivory)' }}>/ops/budgets</strong> or upgrade in{' '}
            <strong style={{ color: 'var(--ivory)' }}>/account/billing</strong>.
          </>
        ) : (
          <>
            Zero per-seat lock-in: switch tiers or download signed quarterly OPEX packets anytime
            from <strong style={{ color: 'var(--ivory)' }}>/account/billing</strong> and{' '}
            <strong style={{ color: 'var(--ivory)' }}>/ops/statements</strong>.
          </>
        )}
      </p>
    </aside>
  );
}
