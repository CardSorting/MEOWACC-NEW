// [LAYER: UI]
'use client';

import { useState, type FormEvent } from 'react';
import Link from 'next/link';
import { Icon } from '@/components/Icon';
import type { DataTier, SavedOrgPortfolio } from '@/rankings/types';
import type { DeskFeedback } from '@/rankings/useTelemetryRankings';

interface DeskAccessProps {
  tier: DataTier;
  serverEnforced: boolean;
  deskKey: string;
  deskFeedback: DeskFeedback | null;
  watchlist: string[];
  portfolios: SavedOrgPortfolio[];
  onTierPreviewChange: (tier: DataTier) => void;
  onApplyDeskKey: (key: string) => Promise<void>;
  onRemovePortfolio: (id: string) => void;
}

const TIER_ROWS: Array<{
  capability: string;
  publicTape: string;
  proDesk: string;
  institutional: string;
}> = [
  {
    capability: 'Hero Waterfall, Illusion Flip & Mental Models',
    publicTape: 'Included',
    proDesk: 'Included',
    institutional: 'Included',
  },
  {
    capability: 'Time Horizon & Drift Watch',
    publicTape: 'Settled (30d / All) + 1 brief',
    proDesk: 'Intraday (24h / 7d) + all alerts',
    institutional: 'Live SSE + SLA webhook alerts',
  },
  {
    capability: 'Attribution & Tail-Risk Depth',
    publicTape: 'Score, Ship %, p50, Take-Home',
    proDesk: '+ 5-Pillar Pts, p95/p99, Cost/Line',
    institutional: 'Full unredacted terminal depth',
  },
  {
    capability: 'Org Cost & Blended Routing Workbench',
    publicTape: 'Frontier quadrants & trends',
    proDesk: 'Waste Tax + Org ROI Simulator',
    institutional: 'Multi-team private fleet mix',
  },
  {
    capability: 'Data Delivery Policy',
    publicTape: 'Web view (no bulk dumps)',
    proDesk: 'Terminal-only · saved watchlists',
    institutional: 'Managed terminal seats (no CSV)',
  },
];

function fmtCompactUsd(val: number): string {
  if (Math.abs(val) >= 1_000_000) return `$${(val / 1_000_000).toFixed(2)}M`;
  return `$${Math.round(val).toLocaleString()}`;
}

export function DeskAccess({
  tier,
  serverEnforced,
  deskKey,
  deskFeedback,
  watchlist,
  portfolios,
  onTierPreviewChange,
  onApplyDeskKey,
  onRemovePortfolio,
}: DeskAccessProps) {
  const [draftKey, setDraftKey] = useState(deskKey);
  const [submitting, setSubmitting] = useState(false);
  const isProDesk = tier === 'pro_desk';

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setSubmitting(true);
    try {
      await onApplyDeskKey(draftKey);
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <section id="desk-access" className="desk-section" aria-labelledby="desk-title">
      <div className="section-inner">
        <div className="desk-layout">
          <div className="desk-editorial">
            <h2 id="desk-title" className="studio-h2">
              Open index for the craft. Brokered terminal for the org.
            </h2>
            <p className="studio-sub">
              Institutional data desks keep the public barometer free to educate the market—and
              keep real-time attribution, cost simulation, and saved watchlists live inside the
              terminal. Raw CSV/JSON bulk exports are intentionally disabled so decisions stay
              anchored to fresh verified data.
            </p>

            <div className="desk-table-wrap">
              <table className="desk-table">
                <thead>
                  <tr>
                    <th scope="col">Capability</th>
                    <th scope="col">Public Tape</th>
                    <th scope="col">Pro Desk</th>
                    <th scope="col">Org &amp; Institutional</th>
                  </tr>
                </thead>
                <tbody>
                  {TIER_ROWS.map((row) => (
                    <tr key={row.capability}>
                      <th scope="row">{row.capability}</th>
                      <td>{row.publicTape}</td>
                      <td className="desk-table__pro">{row.proDesk}</td>
                      <td>{row.institutional}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>

            <div className="takehome-box desk-flywheel">
              <strong>Give-to-Get &amp; Team Accounts:</strong> Developers running{' '}
              <strong>MA-001 · HEAV3NS-CODE</strong> earn <strong>Pro Desk</strong> by
              contributing anonymized structural turns—or{' '}
              <Link href="/ops">provision a Solo, Studio, or Enterprise Org account on /ops</Link>{' '}
              for team seats and signed quarterly OPEX accounting statements.
            </div>
          </div>

          <div className="ink-plate desk-plate">
            <div className="desk-plate__head">
              <div>
                <h3 className="desk-plate__title">MEOW/ACC Desk Terminal</h3>
                <p className="desk-plate__sub">
                  Terminal-only access—Pro attribution never leaks in Public Tape payloads or bulk
                  file dumps.
                </p>
              </div>
              <span className={`desk-status ${isProDesk ? 'desk-status--pro' : 'desk-status--pub'}`}>
                <Icon name={isProDesk ? 'shield' : 'lock'} size={13} />
                <span>{isProDesk ? 'Pro Desk Active' : 'Public Tape (Free)'}</span>
              </span>
            </div>

            {!serverEnforced && (
              <div className="desk-block">
                <span className="desk-block__label">Interactive tier preview</span>
                <div className="seg-inline desk-seg" role="group" aria-label="Preview data tier">
                  <button
                    type="button"
                    className={!isProDesk ? 'is-active' : ''}
                    onClick={() => onTierPreviewChange('public_tape')}
                  >
                    Public Tape (Free)
                  </button>
                  <button
                    type="button"
                    className={isProDesk ? 'is-active' : ''}
                    onClick={() => onTierPreviewChange('pro_desk')}
                  >
                    Pro Desk (Preview)
                  </button>
                </div>
                <p className="desk-block__hint">
                  Flip between Public Tape and Pro Desk to see how intraday windows, the Org Cost
                  Simulator, 5-pillar attribution, and terminal watchlists unlock.
                </p>
              </div>
            )}

            <form className="desk-block desk-form" onSubmit={handleSubmit}>
              <label htmlFor="desk-key-input" className="desk-block__label">
                Authenticate with a Desk Key (<code>X-MEOWACC-Desk-Key</code>)
              </label>
              <div className="desk-input-row">
                <input
                  id="desk-key-input"
                  type="password"
                  value={draftKey}
                  onChange={(e) => setDraftKey(e.target.value)}
                  placeholder="Enter contributor or org desk key"
                  autoComplete="off"
                  className="desk-input"
                />
                <button
                  type="submit"
                  className="btn btn--ultra desk-verify-btn"
                  disabled={submitting}
                >
                  {submitting ? 'Verifying…' : 'Verify key'}
                </button>
              </div>
            </form>

            <div className="desk-block">
              <span className="desk-block__label">
                In-Terminal Watchlist &amp; Saved Org Portfolios
              </span>
              {isProDesk ? (
                <div className="terminal-vault">
                  <div className="vault-watchlist">
                    <span className="vault-sub">Pinned models ({watchlist.length}):</span>
                    <div className="vault-chips">
                      {watchlist.length === 0 ? (
                        <span className="vault-empty">
                          Pin any model in the Efficient Frontier above to monitor drift.
                        </span>
                      ) : (
                        watchlist.map((m) => (
                          <code key={m} className="vault-chip">
                            {m}
                          </code>
                        ))
                      )}
                    </div>
                  </div>

                  <div className="vault-portfolios">
                    <span className="vault-sub">
                      Saved routing mixes ({portfolios.length}):
                    </span>
                    {portfolios.length === 0 ? (
                      <p className="vault-empty">
                        Open the <strong>Org Simulator</strong> tab above and click{' '}
                        <em>Save to Terminal</em> to store a live org budget scenario.
                      </p>
                    ) : (
                      <ul className="vault-list">
                        {portfolios.map((p) => (
                          <li key={p.id} className="vault-item">
                            <div>
                              <strong>{p.name}</strong>
                              <span>
                                Saves {fmtCompactUsd(p.annualSavingsUsd)}/yr · +
                                {Math.round(p.hoursReclaimedMonth)} eng hrs/mo · {p.savedAt}
                              </span>
                            </div>
                            <button
                              type="button"
                              className="vault-del"
                              onClick={() => onRemovePortfolio(p.id)}
                              aria-label={`Remove saved scenario ${p.name}`}
                            >
                              ×
                            </button>
                          </li>
                        ))}
                      </ul>
                    )}
                  </div>
                </div>
              ) : (
                <div className="terminal-vault terminal-vault--locked">
                  <p>
                    <Icon name="lock" size={14} /> Saved org routing mixes, pinned model watchlists,
                    and real-time drift monitoring live exclusively inside{' '}
                    <strong>Pro Desk Terminal</strong>.
                  </p>
                </div>
              )}
              <p className="desk-block__hint">
                Policy: <code>terminal_only</code> — bulk CSV/JSON dataset downloads are disabled
                across all tiers to protect index integrity and keep analytics live.
              </p>
            </div>

            {deskFeedback && (
              <p className={`desk-feedback desk-feedback--${deskFeedback.tone}`} role="status">
                {deskFeedback.message}
              </p>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}
