// [LAYER: UI]
'use client';

import { useState } from 'react';
import type { CreditPublication } from '@/creditwatch/types';
import {
  AuthorityBadge,
  CreditRatingBadge,
  CreditWatchPill,
  OriginTag,
  OutlookBadge,
  formatUtcTimestamp,
} from './CreditWatchBadges';

function publicationKindLabel(kind: CreditPublication['kind']): string {
  switch (kind) {
    case 'rating_action_report':
      return 'RATING ACTION REPORT';
    case 'credit_watch_bulletin':
      return 'CREDITWATCH BULLETIN';
    case 'periodic_credit_review':
      return 'PERIODIC CREDIT REVIEW';
    case 'comparative_credit_analysis':
      return 'COMPARATIVE CREDIT ANALYSIS';
    default:
      return 'PROVIDER CREDIT OPINION';
  }
}

export function CreditPublicationViewer({
  publication,
  onSelectProvider,
}: {
  publication: CreditPublication;
  onSelectProvider?: (providerId: string) => void;
}) {
  const [copied, setCopied] = useState(false);

  const handleCopyCitation = () => {
    if (typeof navigator === 'undefined' || !navigator.clipboard) return;
    const lines = [
      `# ${publication.title}`,
      '',
      `> **${publicationKindLabel(publication.kind)}** · \`${publication.publication_id}\` · ${publication.dateline}`,
      `> ${publication.subtitle}`,
      '',
      `- **Methodology:** \`${publication.methodology_version}\``,
      `- **Authority:** ${publication.authority === 'rating_committee' ? 'MEOW/ACC Rating Committee' : 'Algorithmic Surveillance Engine'}`,
      ...(publication.rating_at_publication
        ? [`- **Rating:** \`${publication.rating_at_publication}\`${publication.outlook_at_publication ? ` (Outlook: ${publication.outlook_at_publication})` : ''}`]
        : []),
      '',
      ...publication.paragraphs.flatMap((p) => [`## ${p.heading}`, '', p.body, '']),
      ...(publication.disclosures.length > 0
        ? ['### Regulatory & Analytical Disclosures', '', ...publication.disclosures.map((d) => `- ${d}`), '']
        : []),
      `---`,
      `SHA-256 Audit Digest: \`${publication.document_sha256}\``,
    ];
    void navigator.clipboard.writeText(lines.join('\n')).then(() => {
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    });
  };

  const handlePrintPublication = () => {
    if (typeof window !== 'undefined') {
      window.print();
    }
  };

  return (
    <article className="cw-publication" aria-label={publication.title}>
      <div className="cw-publication__wire">
        <span>
          {publicationKindLabel(publication.kind)} · {publication.publication_id}
        </span>
        <span>{publication.dateline}</span>
      </div>

      <h3 className="cw-publication__title">{publication.title}</h3>
      <p className="cw-publication__subtitle">{publication.subtitle}</p>

      <div
        style={{
          display: 'flex',
          flexWrap: 'wrap',
          alignItems: 'center',
          gap: 8,
          marginBottom: 20,
          paddingBottom: 16,
          borderBottom: '1px solid rgba(169, 185, 255, 0.14)',
        }}
      >
        <AuthorityBadge authority={publication.authority} />
        {publication.previous_rating &&
          publication.rating_at_publication &&
          publication.previous_rating !== publication.rating_at_publication && (
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
              <CreditRatingBadge rating={publication.previous_rating} size="sm" />
              <span className="cw-mono" style={{ color: '#9ba8cb', fontSize: '0.78rem' }}>
                →
              </span>
              <CreditRatingBadge rating={publication.rating_at_publication} size="sm" />
            </span>
          )}
        {publication.rating_at_publication &&
          (!publication.previous_rating ||
            publication.previous_rating === publication.rating_at_publication) && (
            <CreditRatingBadge rating={publication.rating_at_publication} size="sm" />
          )}
        {publication.outlook_at_publication && (
          <OutlookBadge outlook={publication.outlook_at_publication} />
        )}
        {publication.creditwatch_at_publication &&
          publication.creditwatch_at_publication !== 'none' && (
            <CreditWatchPill direction={publication.creditwatch_at_publication} />
          )}
        <span className="cw-origin-tag">{publication.methodology_version}</span>
        <span className="cw-origin-tag">{publication.paragraphs.length} PARAGRAPHS</span>
        <div style={{ marginLeft: 'auto', display: 'flex', gap: 8 }}>
          {publication.provider_id && onSelectProvider && (
            <button
              type="button"
              className="cw-btn cw-btn--sm"
              onClick={() => onSelectProvider(publication.provider_id!)}
            >
              Open Provider Opinion
            </button>
          )}
          <button type="button" className="cw-btn cw-btn--sm" onClick={handleCopyCitation}>
            {copied ? 'Copied Markdown' : 'Copy Markdown'}
          </button>
          <button type="button" className="cw-btn cw-btn--sm" onClick={handlePrintPublication}>
            Print / PDF
          </button>
        </div>
      </div>

      <div className="cw-publication__body">
        {publication.paragraphs.map((para, idx) => (
          <section key={`${publication.publication_id}-p-${idx}`} className="cw-pub-para">
            <h4>
              <span>{para.heading}</span>
              <OriginTag origin={para.origin} />
            </h4>
            <p>{para.body}</p>
          </section>
        ))}
      </div>

      {publication.key_metrics.length > 0 && (
        <div
          style={{
            marginTop: 22,
            paddingTop: 16,
            borderTop: '1px solid rgba(169, 185, 255, 0.14)',
          }}
        >
          <h4 style={{ margin: '0 0 10px', fontSize: '0.9rem', color: '#ffffff' }}>
            Supporting Evidence Schedule
          </h4>
          <div className="cw-table-wrap">
            <table className="cw-table">
              <thead>
                <tr>
                  <th>Indicator</th>
                  <th>Observed / Derived Value</th>
                  <th>Provenance</th>
                  <th>Analytical Context</th>
                </tr>
              </thead>
              <tbody>
                {publication.key_metrics.map((m, idx) => (
                  <tr key={`${publication.publication_id}-m-${idx}`}>
                    <td>{m.label}</td>
                    <td className="cw-mono">{m.value}</td>
                    <td>
                      <OriginTag origin={m.origin} />
                    </td>
                    <td style={{ color: '#b8c5e5' }}>{m.detail}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      <div
        style={{
          marginTop: 20,
          paddingTop: 14,
          borderTop: '1px solid rgba(169, 185, 255, 0.14)',
          display: 'flex',
          flexWrap: 'wrap',
          alignItems: 'flex-start',
          justifyContent: 'space-between',
          gap: 12,
          fontSize: '0.78rem',
          color: '#95a3c6',
        }}
      >
        <div>
          {publication.disclosures.map((d, i) => (
            <div key={i}>{d}</div>
          ))}
        </div>
        <div className="cw-mono" style={{ textAlign: 'right' }}>
          <div>Published: {formatUtcTimestamp(publication.published_at_ms)}</div>
          <div>SHA-256: {publication.document_sha256.slice(0, 24)}</div>
        </div>
      </div>
    </article>
  );
}
