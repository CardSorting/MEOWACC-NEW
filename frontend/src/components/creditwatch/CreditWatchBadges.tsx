// [LAYER: UI]
'use client';

import type {
  CreditRatingCode,
  CreditWatchDirection,
  DecisionAuthority,
  EvidenceOrigin,
  PillarBand,
  RatingOutlook,
} from '@/creditwatch/types';

export function ratingToneClass(code: CreditRatingCode): string {
  switch (code) {
    case 'AAA':
      return 'cw-rating--prime';
    case 'AA':
    case 'A':
      return 'cw-rating--strong';
    case 'BBB':
      return 'cw-rating--adequate';
    case 'BB':
    case 'B':
      return 'cw-rating--spec';
    case 'CCC':
    case 'CC':
    case 'C':
      return 'cw-rating--distressed';
    case 'D':
      return 'cw-rating--default';
    default:
      return 'cw-rating--nr';
  }
}

export function CreditRatingBadge({
  rating,
  size = 'md',
}: {
  rating: CreditRatingCode;
  size?: 'sm' | 'md' | 'lg';
}) {
  const sizeClass =
    size === 'lg' ? 'cw-rating-badge--lg' : size === 'sm' ? 'cw-rating-badge--sm' : '';
  return (
    <span
      className={`cw-rating-badge ${ratingToneClass(rating)} ${sizeClass}`}
      title={`MEOW/ACC CreditWatch Rating: ${rating}`}
    >
      {rating}
    </span>
  );
}

export function OutlookBadge({ outlook }: { outlook: RatingOutlook }) {
  const cls =
    outlook === 'positive'
      ? 'cw-pill cw-pill--positive'
      : outlook === 'negative'
        ? 'cw-pill cw-pill--negative'
        : 'cw-pill';
  const label =
    outlook === 'positive'
      ? 'Outlook: Positive'
      : outlook === 'negative'
        ? 'Outlook: Negative'
        : outlook === 'stable'
          ? 'Outlook: Stable'
          : 'Outlook: N/M';
  return <span className={cls}>{label}</span>;
}

export function CreditWatchPill({ direction }: { direction: CreditWatchDirection }) {
  if (direction === 'none') {
    return <span className="cw-pill">Watch: None</span>;
  }
  const cls =
    direction === 'positive'
      ? 'cw-pill cw-pill--positive'
      : direction === 'negative'
        ? 'cw-pill cw-pill--negative'
        : 'cw-pill cw-pill--developing';
  const label =
    direction === 'positive'
      ? 'CreditWatch Positive'
      : direction === 'negative'
        ? 'CreditWatch Negative'
        : 'CreditWatch Developing';
  return <span className={cls}>{label}</span>;
}

export function AuthorityBadge({ authority }: { authority: DecisionAuthority }) {
  if (authority === 'rating_committee') {
    return <span className="cw-pill cw-pill--committee">Rating Committee</span>;
  }
  return <span className="cw-pill cw-pill--algo">Algorithmic Engine</span>;
}

export function OriginTag({ origin }: { origin: EvidenceOrigin }) {
  const label: Record<EvidenceOrigin, string> = {
    observed_telemetry: 'OBSERVED TELEMETRY',
    derived_indicator: 'DERIVED INDICATOR',
    external_evidence: 'EXTERNAL EVIDENCE',
    analyst_judgment: 'ANALYST JUDGMENT',
    algorithmic_conclusion: 'ALGORITHMIC CONCLUSION',
  };
  return <span className="cw-origin-tag">{label[origin] ?? origin}</span>;
}

export function PillarBandBadge({ band }: { band: PillarBand }) {
  const label: Record<PillarBand, string> = {
    prime: 'Prime',
    strong: 'Strong',
    adequate: 'Adequate',
    constrained: 'Constrained',
    weak: 'Weak',
    impaired: 'Impaired',
    unassessed: 'Unassessed',
  };
  return <span className={`cw-pill cw-band--${band}`}>{label[band] ?? band}</span>;
}

export function formatUtcTimestamp(tsMs: number | null | undefined): string {
  if (!tsMs || tsMs <= 0) return '—';
  try {
    return new Date(tsMs).toISOString().replace('T', ' ').slice(0, 16) + ' UTC';
  } catch {
    return '—';
  }
}
