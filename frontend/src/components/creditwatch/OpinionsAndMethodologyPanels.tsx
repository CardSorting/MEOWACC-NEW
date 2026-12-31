// [LAYER: UI]
'use client';

import type {
  CreditPublication,
  CreditWatchOverviewResponse,
  MethodologySpec,
  ProviderCreditProfileResponse,
  ResolveExternalEvidencePayload,
} from '../../creditwatch/types';
import {
  CreditRatingBadge,
  CreditWatchPill,
  OutlookBadge,
  formatUtcTimestamp,
} from './CreditWatchBadges';
import { CreditPublicationViewer } from './CreditPublicationViewer';
import { ProviderOpinionView } from './ProviderOpinionView';

export type OpinionsSubMode = 'provider' | 'publications' | 'comparative';

interface CreditOpinionsPanelProps {
  overview: CreditWatchOverviewResponse;
  isAdmin: boolean;
  mutating: boolean;
  opinionsMode: OpinionsSubMode;
  effectiveProviderId: string;
  activeProfile: ProviderCreditProfileResponse | null;
  displayedPublication: CreditPublication | null;
  compareA: string;
  compareB: string;
  compBanner: string | null;
  onOpinionsModeChange: (mode: OpinionsSubMode) => void;
  onSelectProvider: (providerId: string) => void;
  onSelectPublicationId: (pubId: string) => void;
  onCompareAChange: (providerId: string) => void;
  onCompareBChange: (providerId: string) => void;
  onPublishComparative: () => void;
  onOpenProviderOpinion: (providerId: string) => void;
  onOpenDeskForProvider: (providerId: string) => void;
  onOpenPublication: (pub: CreditPublication) => void;
  onResolveEvidence: (
    evidenceId: string,
    providerId: string,
    payload: ResolveExternalEvidencePayload,
  ) => Promise<{ ok: boolean; message?: string }>;
}

export function CreditOpinionsPanel({
  overview,
  isAdmin,
  mutating,
  opinionsMode,
  effectiveProviderId,
  activeProfile,
  displayedPublication,
  compareA,
  compareB,
  compBanner,
  onOpinionsModeChange,
  onSelectProvider,
  onSelectPublicationId,
  onCompareAChange,
  onCompareBChange,
  onPublishComparative,
  onOpenProviderOpinion,
  onOpenDeskForProvider,
  onOpenPublication,
  onResolveEvidence,
}: CreditOpinionsPanelProps) {
  const peerList = overview.comparative.peers;
  const effCompareA =
    compareA && peerList.some((p) => p.provider_id === compareA)
      ? compareA
      : peerList[0]?.provider_id ?? '';
  const effCompareB =
    compareB && peerList.some((p) => p.provider_id === compareB)
      ? compareB
      : peerList[1]?.provider_id ?? peerList[0]?.provider_id ?? '';
  const peerA = peerList.find((p) => p.provider_id === effCompareA) ?? null;
  const peerB = peerList.find((p) => p.provider_id === effCompareB) ?? null;

  return (
    <div>
      <div className="cw-toolbar" style={{ marginBottom: 14 }}>
        <div className="cw-filter-group">
          <button
            type="button"
            className={`cw-filter-btn ${opinionsMode === 'provider' ? 'is-active' : ''}`}
            onClick={() => onOpinionsModeChange('provider')}
          >
            Provider Breakdown
          </button>
          <button
            type="button"
            className={`cw-filter-btn ${opinionsMode === 'comparative' ? 'is-active' : ''}`}
            onClick={() => onOpinionsModeChange('comparative')}
          >
            Compare Providers
          </button>
          {isAdmin && (
            <button
              type="button"
              className={`cw-filter-btn ${opinionsMode === 'publications' ? 'is-active' : ''}`}
              onClick={() => onOpinionsModeChange('publications')}
            >
              Admin: 8-Paragraph Reports ({overview.publications.length})
            </button>
          )}
        </div>

        {opinionsMode === 'provider' && (
          <select
            className="cw-select"
            aria-label="Select provider credit opinion"
            value={effectiveProviderId}
            onChange={(e) => onSelectProvider(e.target.value)}
          >
            {overview.registry.map((r) => (
              <option key={r.provider_id} value={r.provider_id}>
                {r.display_name} [{r.current_rating}] ({r.observed_turns} runs)
              </option>
            ))}
          </select>
        )}
      </div>

      {opinionsMode === 'provider' && activeProfile && (
        <ProviderOpinionView
          profile={activeProfile}
          isAdmin={isAdmin}
          mutating={mutating}
          onOpenDesk={onOpenDeskForProvider}
          onOpenPublication={onOpenPublication}
          onResolveEvidence={onResolveEvidence}
        />
      )}

      {isAdmin && opinionsMode === 'publications' && (
        <div className="cw-split">
          <aside className="cw-plate" style={{ marginBottom: 0 }}>
            <h3 className="cw-plate__title">Institutional Wire Archive</h3>
            <p className="cw-plate__sub">
              Rating Action Reports, CreditWatch Bulletins, Periodic Reviews, and Comparative
              Studies.
            </p>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 8, marginTop: 12 }}>
              {overview.publications.map((pub) => {
                const isSel = displayedPublication?.publication_id === pub.publication_id;
                return (
                  <button
                    key={pub.publication_id}
                    type="button"
                    onClick={() => onSelectPublicationId(pub.publication_id)}
                    style={{
                      textAlign: 'left',
                      padding: 12,
                      borderRadius: 12,
                      border: isSel
                        ? '1px solid #6b8cff'
                        : '1px solid rgba(169, 185, 255, 0.14)',
                      background: isSel ? 'rgba(40, 73, 188, 0.25)' : '#0d1221',
                      color: '#eef3ff',
                      cursor: 'pointer',
                    }}
                  >
                    <div
                      style={{
                        display: 'flex',
                        justifyContent: 'space-between',
                        gap: 6,
                        marginBottom: 4,
                      }}
                    >
                      <span className="cw-origin-tag">
                        {pub.kind.replace(/_/g, ' ').toUpperCase()}
                      </span>
                      {pub.rating_at_publication && (
                        <CreditRatingBadge rating={pub.rating_at_publication} size="sm" />
                      )}
                    </div>
                    <div style={{ fontSize: '0.84rem', fontWeight: 700, lineHeight: 1.35 }}>
                      {pub.title}
                    </div>
                    <div
                      className="cw-mono"
                      style={{ fontSize: '0.7rem', color: '#9ba8cb', marginTop: 4 }}
                    >
                      {formatUtcTimestamp(pub.published_at_ms)} · {pub.paragraphs.length} para
                    </div>
                  </button>
                );
              })}
              {overview.publications.length === 0 && (
                <div style={{ color: '#9ba8cb', fontSize: '0.84rem' }}>
                  No publications archived yet. Issue a Rating Action or Periodic Review in the
                  Analyst Desk.
                </div>
              )}
            </div>
          </aside>

          <div>
            {displayedPublication ? (
              <CreditPublicationViewer
                publication={displayedPublication}
                onSelectProvider={onOpenProviderOpinion}
              />
            ) : (
              <div className="cw-plate">Select a publication from the wire archive.</div>
            )}
          </div>
        </div>
      )}

      {opinionsMode === 'comparative' && (
        <div>
          <section className="cw-plate">
            <div className="cw-plate__head">
              <div>
                <h2 className="cw-plate__title">{overview.comparative.title}</h2>
                <p className="cw-plate__sub">{overview.comparative.executive_summary}</p>
              </div>
              <button
                type="button"
                className="cw-btn cw-btn--primary"
                disabled={mutating}
                onClick={onPublishComparative}
              >
                Publish Comparative Study to Wire
              </button>
            </div>

            {compBanner && <div className="cw-alert cw-alert--success">{compBanner}</div>}

            <ul className="cw-list" style={{ marginTop: 8, marginBottom: 18 }}>
              {overview.comparative.key_findings.map((f, i) => (
                <li key={i}>{f}</li>
              ))}
            </ul>

            {/* Head-to-Head Peer Credit Comparison */}
            {peerList.length >= 2 && peerA && peerB && (
              <div
                style={{
                  marginBottom: 18,
                  paddingBottom: 18,
                  borderBottom: '1px solid rgba(169, 185, 255, 0.14)',
                }}
              >
                <div className="cw-toolbar">
                  <strong style={{ color: '#ffffff', fontSize: '0.95rem' }}>
                    Head-to-Head Credit Comparison
                  </strong>
                  <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, alignItems: 'center' }}>
                    <select
                      className="cw-select"
                      aria-label="Select first peer provider"
                      value={effCompareA}
                      onChange={(e) => onCompareAChange(e.target.value)}
                    >
                      {peerList.map((p) => (
                        <option key={p.provider_id} value={p.provider_id}>
                          {p.display_name} [{p.current_rating}]
                        </option>
                      ))}
                    </select>
                    <span className="cw-mono" style={{ color: '#9ba8cb' }}>
                      vs
                    </span>
                    <select
                      className="cw-select"
                      aria-label="Select second peer provider"
                      value={effCompareB}
                      onChange={(e) => onCompareBChange(e.target.value)}
                    >
                      {peerList.map((p) => (
                        <option key={p.provider_id} value={p.provider_id}>
                          {p.display_name} [{p.current_rating}]
                        </option>
                      ))}
                    </select>
                  </div>
                </div>

                <div className="cw-h2h-grid">
                  {[peerA, peerB].map((peer, idx) => (
                    <div key={`${peer.provider_id}-${idx}`} className="cw-h2h-card">
                      <div
                        style={{
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'space-between',
                          gap: 10,
                          marginBottom: 10,
                        }}
                      >
                        <div>
                          <strong style={{ fontSize: '1.02rem', color: '#ffffff' }}>
                            {peer.display_name}
                          </strong>
                          <div style={{ fontSize: '0.75rem', color: '#9ba8cb' }}>
                            {peer.tier_label} · {peer.observed_turns.toLocaleString()} turns
                          </div>
                        </div>
                        <CreditRatingBadge rating={peer.current_rating} />
                      </div>
                      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6, marginBottom: 10 }}>
                        <OutlookBadge outlook={peer.outlook} />
                        <CreditWatchPill direction={peer.creditwatch} />
                      </div>
                      <div
                        className="cw-mono"
                        style={{ fontSize: '0.8rem', color: '#dce4fa', lineHeight: 1.7 }}
                      >
                        <div>Verified Ship Rate: {(peer.verified_ship_rate * 100).toFixed(1)}%</div>
                        <div>
                          Latency: p50 {peer.p50_ms}ms / p95 {peer.p95_ms}ms (
                          {peer.tail_ratio != null ? `${peer.tail_ratio.toFixed(2)}x` : 'N/A'})
                        </div>
                        <div>Behavioral Penalty: -{peer.behavioral_notch_penalty} notch(es)</div>
                        <div>Strongest Pillar: {peer.strongest_pillar.replace(/_/g, ' ')}</div>
                        <div>Weakest Pillar: {peer.weakest_pillar.replace(/_/g, ' ')}</div>
                      </div>
                      <p style={{ margin: '10px 0 0', fontSize: '0.8rem', color: '#b4c2e3' }}>
                        {peer.differentiating_driver}
                      </p>
                    </div>
                  ))}
                </div>
              </div>
            )}

            <div className="cw-table-wrap">
              <table className="cw-table">
                <thead>
                  <tr>
                    <th>Provider</th>
                    <th>Rating</th>
                    <th>Outlook</th>
                    <th>Turns</th>
                    <th>Ship %</th>
                    <th>p50 / p95</th>
                    <th>Tail Ratio</th>
                    <th>Behavioral Drag</th>
                    <th>Primary Credit Differentiator</th>
                  </tr>
                </thead>
                <tbody>
                  {overview.comparative.peers.map((peer) => (
                    <tr key={peer.provider_id}>
                      <td>
                        <button
                          type="button"
                          onClick={() => onOpenProviderOpinion(peer.provider_id)}
                          style={{
                            background: 'none',
                            border: 0,
                            padding: 0,
                            color: '#ffffff',
                            fontWeight: 700,
                            cursor: 'pointer',
                          }}
                        >
                          {peer.display_name}
                        </button>
                        <div style={{ fontSize: '0.72rem', color: '#9ba8cb' }}>
                          {peer.tier_label}
                        </div>
                      </td>
                      <td>
                        <CreditRatingBadge rating={peer.current_rating} />
                      </td>
                      <td>
                        <OutlookBadge outlook={peer.outlook} />
                      </td>
                      <td className="cw-mono">{peer.observed_turns.toLocaleString()}</td>
                      <td className="cw-mono">{(peer.verified_ship_rate * 100).toFixed(1)}%</td>
                      <td className="cw-mono">
                        {peer.p50_ms}ms / {peer.p95_ms}ms
                      </td>
                      <td className="cw-mono">
                        {peer.tail_ratio != null ? `${peer.tail_ratio.toFixed(2)}x` : 'N/A'}
                      </td>
                      <td className="cw-mono">
                        {peer.behavioral_notch_penalty > 0
                          ? `-${peer.behavioral_notch_penalty} notch`
                          : '0'}
                      </td>
                      <td style={{ color: '#d0daf4', maxWidth: 280 }}>
                        {peer.differentiating_driver}
                      </td>
                    </tr>
                  ))}
                  {overview.comparative.peers.length === 0 && (
                    <tr>
                      <td colSpan={9} style={{ textAlign: 'center', padding: 24, color: '#9ba8cb' }}>
                        No rated peers meet the 5-turn sufficiency gate yet.
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
          </section>
        </div>
      )}
    </div>
  );
}

interface RatingMethodologyPanelProps {
  methodology: MethodologySpec;
}

export function RatingMethodologyPanel({ methodology }: RatingMethodologyPanelProps) {
  return (
    <div>
      <section className="cw-plate">
        <h2 className="cw-plate__title">Official Rating Methodology — {methodology.version}</h2>
        <p className="cw-plate__sub" style={{ maxWidth: '78ch' }}>
          {methodology.thesis}
        </p>
        <p
          style={{
            marginTop: 12,
            fontSize: '0.9rem',
            lineHeight: 1.65,
            color: '#dce4fa',
            maxWidth: '78ch',
          }}
        >
          {methodology.governance_statement}
        </p>
      </section>

      <section className="cw-plate">
        <h3 className="cw-plate__title">Institutional Rating Scale Definitions (AAA – D, NR)</h3>
        <div className="cw-table-wrap" style={{ marginTop: 12 }}>
          <table className="cw-table">
            <thead>
              <tr>
                <th>Rating</th>
                <th>Classification</th>
                <th>Category</th>
                <th>Institutional Creditworthiness Definition</th>
              </tr>
            </thead>
            <tbody>
              {methodology.rating_scale.map((item) => (
                <tr key={item.code}>
                  <td>
                    <CreditRatingBadge rating={item.code} />
                  </td>
                  <td>
                    <strong>{item.classification}</strong>
                  </td>
                  <td>{item.grade_category}</td>
                  <td style={{ color: '#d5dff7', lineHeight: 1.5 }}>{item.definition}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      <section className="cw-plate">
        <h3 className="cw-plate__title">Six Analytical Pillars &amp; Non-Linear Interaction Rules</h3>
        <div className="cw-pillar-grid" style={{ marginTop: 14 }}>
          {methodology.pillars.map((p) => (
            <div key={p.pillar} className="cw-pillar-box">
              <h4>
                {p.numeral}. {p.title}
              </h4>
              <p
                style={{
                  margin: '8px 0',
                  fontSize: '0.84rem',
                  color: '#dce4fa',
                  lineHeight: 1.55,
                }}
              >
                {p.mandate}
              </p>
              <ul className="cw-list">
                {p.indicators.map((ind, i) => (
                  <li key={i}>{ind}</li>
                ))}
              </ul>
              <div
                style={{
                  marginTop: 10,
                  paddingTop: 8,
                  borderTop: '1px solid rgba(169, 185, 255, 0.14)',
                  fontSize: '0.78rem',
                  color: '#a9b9ff',
                }}
              >
                <strong>Interaction Rule:</strong> {p.interaction_rule}
              </div>
            </div>
          ))}
        </div>
      </section>

      <div className="cw-two-col">
        <section className="cw-plate">
          <h3 className="cw-plate__title">Non-Linear Synthesis &amp; Behavioral Volatility</h3>
          <ul className="cw-list">
            {methodology.non_linear_rules.map((r, i) => (
              <li key={`nl-${i}`}>{r}</li>
            ))}
            {methodology.behavioral_penalty_rules.map((r, i) => (
              <li key={`bp-${i}`}>{r}</li>
            ))}
          </ul>
        </section>

        <section className="cw-plate">
          <h3 className="cw-plate__title">Evidence Integrity &amp; Separation of Concepts</h3>
          <ul className="cw-list">
            {methodology.evidence_integrity_rules.map((r, i) => (
              <li key={`ei-${i}`}>{r}</li>
            ))}
          </ul>
          <div
            style={{
              marginTop: 14,
              paddingTop: 12,
              borderTop: '1px solid rgba(169, 185, 255, 0.14)',
              fontSize: '0.84rem',
              color: '#d4ddf6',
              lineHeight: 1.55,
            }}
          >
            <div>
              <strong>Creditworthiness:</strong>{' '}
              {methodology.separation_of_concepts.creditworthiness}
            </div>
            <div style={{ marginTop: 6 }}>
              <strong>Operational Performance:</strong>{' '}
              {methodology.separation_of_concepts.operational_performance}
            </div>
            <div style={{ marginTop: 6 }}>
              <strong>Market Sentiment:</strong>{' '}
              {methodology.separation_of_concepts.market_sentiment}
            </div>
            <div style={{ marginTop: 6 }}>
              <strong>Economic Productivity:</strong>{' '}
              {methodology.separation_of_concepts.economic_productivity}
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
