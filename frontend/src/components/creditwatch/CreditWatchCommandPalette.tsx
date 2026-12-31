// [LAYER: UI]
'use client';

import { useEffect, useMemo, useRef, useState } from 'react';
import type { CreditPublication, CreditWatchOverviewResponse } from '../../creditwatch/types';
import type { CreditWatchTab } from './CreditWatchTerminalClient';
import { CreditRatingBadge, CreditWatchPill, OutlookBadge } from './CreditWatchBadges';

interface PaletteItem {
  id: string;
  group: 'Section' | 'Provider Opinion' | 'Analyst Desk' | 'Publication';
  title: string;
  subtitle: string;
  badge?: string;
  providerRating?: CreditWatchOverviewResponse['registry'][number]['current_rating'];
  providerOutlook?: CreditWatchOverviewResponse['registry'][number]['outlook'];
  providerWatch?: CreditWatchOverviewResponse['registry'][number]['creditwatch'];
  onSelect: () => void;
}

const SECTION_ITEMS: Array<{ tab: CreditWatchTab; key: string; title: string; subtitle: string }> = [
  {
    tab: 'registry',
    key: '1',
    title: 'Ratings Registry',
    subtitle: 'Official AAA–D & NR standings across all Factory inference providers',
  },
  {
    tab: 'creditwatch',
    key: '2',
    title: 'CreditWatch Surveillance',
    subtitle: 'Active & resolved CreditWatch Positive / Negative / Developing cases',
  },
  {
    tab: 'actions',
    key: '3',
    title: 'Rating Actions Ledger',
    subtitle: 'Immutable audit trail of upgrades, downgrades, affirmations & withdrawals',
  },
  {
    tab: 'opinions',
    key: '4',
    title: 'Credit Opinions & Research Wire',
    subtitle: 'Provider Credit Opinions, 8-paragraph Action Reports & Comparative Analysis',
  },
  {
    tab: 'methodology',
    key: '5',
    title: 'Rating Methodology (CW-METH-2026.1)',
    subtitle: 'Non-linear 6-pillar framework, behavioral volatility & evidence integrity',
  },
  {
    tab: 'desk',
    key: '6',
    title: 'Analyst Desk & Committee',
    subtitle: 'Convene Rating Committee, place CreditWatch, log external evidence',
  },
  {
    tab: 'surveillance',
    key: '7',
    title: 'Market Surveillance',
    subtitle: 'Live triggers: 429 throttling, failover cascades, 5xx outages & governance',
  },
];

export function CreditWatchCommandPalette({
  open,
  isAdmin = false,
  overview,
  onClose,
  onSelectTab,
  onSelectProviderOpinion,
  onSelectProviderDesk,
  onSelectPublication,
}: {
  open: boolean;
  isAdmin?: boolean;
  overview: CreditWatchOverviewResponse;
  onClose: () => void;
  onSelectTab: (tab: CreditWatchTab) => void;
  onSelectProviderOpinion: (providerId: string) => void;
  onSelectProviderDesk: (providerId: string) => void;
  onSelectPublication: (pub: CreditPublication) => void;
}) {
  const [query, setQuery] = useState('');
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (open) {
      setQuery('');
      setActiveIndex(0);
      setTimeout(() => inputRef.current?.focus(), 0);
    }
  }, [open]);

  const items = useMemo<PaletteItem[]>(() => {
    const q = query.trim().toLowerCase();
    const out: PaletteItem[] = [];

    for (const sec of SECTION_ITEMS) {
      if (!isAdmin && sec.tab === 'desk') continue;
      if (!q || sec.title.toLowerCase().includes(q) || sec.subtitle.toLowerCase().includes(q)) {
        out.push({
          id: `sec:${sec.tab}`,
          group: 'Section',
          title: sec.title,
          subtitle: sec.subtitle,
          badge: `Key ${sec.key}`,
          onSelect: () => {
            onSelectTab(sec.tab);
            onClose();
          },
        });
      }
    }

    const matchingProviders = overview.registry.filter((r) => {
      if (!q) return r.current_rating !== 'NR' || r.observed_turns > 0;
      return (
        r.display_name.toLowerCase().includes(q) ||
        r.provider_id.toLowerCase().includes(q) ||
        r.current_rating.toLowerCase() === q ||
        r.tier_label.toLowerCase().includes(q)
      );
    });

    for (const r of matchingProviders.slice(0, 14)) {
      out.push({
        id: `op:${r.provider_id}`,
        group: 'Provider Opinion',
        title: r.display_name,
        subtitle: `${r.tier_label} · ${r.observed_turns.toLocaleString()} turns · ${r.rating_classification}`,
        providerRating: r.current_rating,
        providerOutlook: r.outlook,
        providerWatch: r.creditwatch,
        onSelect: () => {
          onSelectProviderOpinion(r.provider_id);
          onClose();
        },
      });
    }

    if (isAdmin && q) {
      for (const r of matchingProviders.slice(0, 4)) {
        out.push({
          id: `desk:${r.provider_id}`,
          group: 'Analyst Desk',
          title: `Convene Committee / Watch: ${r.display_name}`,
          subtitle: `Standing ${r.current_rating} · Open Analyst Desk pre-selected for ${r.provider_id}`,
          badge: 'DESK',
          onSelect: () => {
            onSelectProviderDesk(r.provider_id);
            onClose();
          },
        });
      }
    }

    if (isAdmin) {
      const matchingPubs = overview.publications.filter((p) => {
        if (!q) return true;
        return (
          p.title.toLowerCase().includes(q) ||
          p.publication_id.toLowerCase().includes(q) ||
          (p.provider_display_name ?? '').toLowerCase().includes(q)
        );
      });
      for (const pub of matchingPubs.slice(0, 6)) {
        out.push({
          id: `pub:${pub.publication_id}`,
          group: 'Publication',
          title: pub.title,
          subtitle: `${pub.publication_id} · ${pub.paragraphs.length} paragraphs`,
          badge: pub.rating_at_publication ?? 'WIRE',
          onSelect: () => {
            onSelectPublication(pub);
            onClose();
          },
        });
      }
    }

    return out;
  }, [
    query,
    isAdmin,
    overview.registry,
    overview.publications,
    onClose,
    onSelectTab,
    onSelectProviderOpinion,
    onSelectProviderDesk,
    onSelectPublication,
  ]);

  useEffect(() => {
    setActiveIndex(0);
  }, [query]);

  if (!open) return null;

  const safeIdx = Math.min(activeIndex, Math.max(0, items.length - 1));

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      setActiveIndex((cur) => (items.length === 0 ? 0 : (cur + 1) % items.length));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setActiveIndex((cur) => (items.length === 0 ? 0 : (cur - 1 + items.length) % items.length));
    } else if (e.key === 'Enter' && items[safeIdx]) {
      e.preventDefault();
      items[safeIdx].onSelect();
    }
  };

  return (
    <div
      className="cw-palette-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="CreditWatch Quick Jump Command Palette"
      onClick={onClose}
    >
      <div className="cw-palette" onClick={(e) => e.stopPropagation()} onKeyDown={handleKeyDown}>
        <div className="cw-palette__head">
          <input
            ref={inputRef}
            type="search"
            className="cw-palette__input"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Jump to provider (Anthropic, OpenAI, BBB), section, publication, or committee desk..."
            aria-label="Search CreditWatch terminal"
          />
          <button type="button" className="cw-btn cw-btn--sm" onClick={onClose}>
            Esc
          </button>
        </div>

        <div className="cw-palette__list" role="listbox">
          {items.length === 0 ? (
            <div className="cw-palette__empty">No providers, sections, or publications matched &ldquo;{query}&rdquo;.</div>
          ) : (
            items.map((item, idx) => (
              <button
                key={item.id}
                type="button"
                role="option"
                aria-selected={idx === safeIdx}
                className={`cw-palette__item ${idx === safeIdx ? 'is-active' : ''}`}
                onMouseEnter={() => setActiveIndex(idx)}
                onClick={item.onSelect}
              >
                <div className="cw-palette__item-main">
                  <span className="cw-palette__group">{item.group}</span>
                  <strong>{item.title}</strong>
                  <span className="cw-palette__sub">{item.subtitle}</span>
                </div>
                <div className="cw-palette__item-meta">
                  {item.providerRating && (
                    <CreditRatingBadge rating={item.providerRating} size="sm" />
                  )}
                  {item.providerOutlook && item.providerOutlook !== 'not_meaningful' && (
                    <OutlookBadge outlook={item.providerOutlook} />
                  )}
                  {item.providerWatch && item.providerWatch !== 'none' && (
                    <CreditWatchPill direction={item.providerWatch} />
                  )}
                  {!item.providerRating && item.badge && (
                    <span className="cw-kbd">{item.badge}</span>
                  )}
                </div>
              </button>
            ))
          )}
        </div>

        <div className="cw-palette__foot">
          <span>
            <span className="cw-kbd">↑</span> <span className="cw-kbd">↓</span> navigate
          </span>
          <span>
            <span className="cw-kbd">↵</span> open
          </span>
          <span>
            <span className="cw-kbd">Esc</span> close
          </span>
          <span style={{ marginLeft: 'auto' }}>MEOW/ACC CreditWatch Terminal</span>
        </div>
      </div>
    </div>
  );
}
