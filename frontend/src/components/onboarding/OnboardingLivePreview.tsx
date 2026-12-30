// [LAYER: UI]
'use client';

export function OnboardingLivePreview({
  workspaceName,
  finopsEnabled = false,
  costCenterCode,
  monthlyBudgetUsd,
  archetypeLabel,
  teammateHandle,
}: {
  workspaceName: string;
  finopsEnabled?: boolean;
  costCenterCode: string;
  monthlyBudgetUsd: number;
  archetypeLabel: string;
  teammateHandle?: string;
}) {
  return (
    <aside className="onb-preview" aria-label="Live MEOWACC workspace preview">
      <div>
        <span className="bill-eyebrow">MEOWACC OPERATIONAL HOME</span>
        <h2 style={{ fontSize: 20, marginTop: 4, color: 'var(--ivory)' }}>
          {workspaceName.trim() || 'Your MEOW/ACC Workspace'}
        </h2>
        <p style={{ fontSize: 12.5, opacity: 0.72, marginTop: 4 }}>
          {!finopsEnabled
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
            MEOWACC · OPEN ACCESS
          </span>
        </div>

        <div className="onb-preview__kv">
          <div className="onb-preview__stat">
            <div className="onb-preview__stat-k">ACCESS</div>
            <div className="onb-preview__stat-v">Full · $0</div>
          </div>
          <div className="onb-preview__stat">
            <div className="onb-preview__stat-k">SEATS</div>
            <div className="onb-preview__stat-v">Up to 250</div>
          </div>
          <div className="onb-preview__stat">
            <div className="onb-preview__stat-k">MAC WINDOWS</div>
            <div className="onb-preview__stat-v">32 parallel</div>
          </div>
          <div className="onb-preview__stat">
            <div className="onb-preview__stat-k">
              {!finopsEnabled ? 'FINOPS & CAPS' : 'GL COST CENTER'}
            </div>
            <div className="onb-preview__stat-v" style={{ fontFamily: 'var(--font-mono)', fontSize: 13 }}>
              {!finopsEnabled ? 'Optional (Off)' : costCenterCode || 'GL-6420-ENG'}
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
            <span style={{ opacity: 0.7 }}>Profile</span>
            <strong>{archetypeLabel}</strong>
          </div>
          <div style={{ display: 'flex', justifyContent: 'space-between' }}>
            <span style={{ opacity: 0.7 }}>Advisory Spend Alert</span>
            <strong style={{ fontFamily: 'var(--font-mono)' }}>
              {!finopsEnabled || monthlyBudgetUsd <= 0
                ? 'No alert · 0% markup'
                : `$${monthlyBudgetUsd.toLocaleString()}/mo · advisory`}
            </strong>
          </div>
          <div style={{ display: 'flex', justifyContent: 'space-between' }}>
            <span style={{ opacity: 0.7 }}>Execution Postures</span>
            <strong style={{ fontFamily: 'var(--font-mono)', fontSize: 11 }}>
              plan / ask / accept_edits / auto_review / full_access
            </strong>
          </div>
          <div style={{ display: 'flex', justifyContent: 'space-between' }}>
            <span style={{ opacity: 0.7 }}>Swarm · Bots · Projects · Overlay</span>
            <strong>All Unlocked</strong>
          </div>
          {teammateHandle?.trim() && (
            <div style={{ display: 'flex', justifyContent: 'space-between', color: '#7bf0b8' }}>
              <span>Initial Teammate Seat</span>
              <strong style={{ fontFamily: 'var(--font-mono)' }}>@{teammateHandle.trim()}</strong>
            </div>
          )}
        </div>
      </div>

      <p style={{ fontSize: 11.5, opacity: 0.65, lineHeight: 1.5 }}>
        Every authenticated account unlocks the full native Mac cockpit, VS Code extension, CLI,
        Agent Swarm, Projects, Bots, and Window Overlay. Optional FinOps spend alerts and quarterly
        OPEX packets are available anytime in{' '}
        <strong style={{ color: 'var(--ivory)' }}>/ops</strong>.
      </p>
    </aside>
  );
}
