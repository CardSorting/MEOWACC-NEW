// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import Link from 'next/link';
import {
  CHESS_FAQ_CATEGORIES,
  CHESS_FAQ_ITEMS,
  type ChessFaqCategoryId,
} from '../../chess/schemas/faq';
import { AstralStarIcon } from './ChessEmblems';

export function ChessFaqSection() {
  const [category, setCategory] = useState<ChessFaqCategoryId>('all');
  const [query, setQuery] = useState('');
  const [openIds, setOpenIds] = useState<ReadonlySet<string>>(
    () => new Set([CHESS_FAQ_ITEMS[0].id])
  );

  const visibleItems = useMemo(() => {
    const q = query.trim().toLowerCase();
    return CHESS_FAQ_ITEMS.filter((item) => {
      if (category !== 'all' && item.category !== category) return false;
      if (!q) return true;
      return (
        item.question.toLowerCase().includes(q) ||
        item.answer.toLowerCase().includes(q)
      );
    });
  }, [category, query]);

  const allVisibleOpen =
    visibleItems.length > 0 && visibleItems.every((i) => openIds.has(i.id));

  const toggleItem = (id: string) => {
    setOpenIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleAllVisible = () => {
    if (allVisibleOpen) {
      setOpenIds(new Set());
    } else {
      setOpenIds(new Set(visibleItems.map((i) => i.id)));
    }
  };

  return (
    <section id="faq" className="cw-section">
      <div className="cw-shell">
        <div className="cw-heading-row">
          <div>
            <h2 className="cw-h2">Frequently Asked Questions</h2>
            <p className="cw-lead" style={{ marginTop: 6 }}>
              Straight answers on the FIDE × IDE premise, fair play, Glicko-2 rating math,
              disconnects, and the Order of Six — zero marketing fluff.
            </p>
          </div>
          <button type="button" onClick={toggleAllVisible} className="cw-btn-mini">
            {allVisibleOpen ? 'Collapse All' : 'Expand All'}
          </button>
        </div>

        <div className="cw-controls-bar">
          <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }} role="tablist" aria-label="Filter FAQ by topic">
            {CHESS_FAQ_CATEGORIES.map((cat) => (
              <button
                key={cat.id}
                type="button"
                role="tab"
                aria-selected={category === cat.id}
                onClick={() => setCategory(cat.id)}
                className={`cw-btn-mini${category === cat.id ? ' cw-btn-mini--live' : ''}`}
              >
                {cat.label}
              </button>
            ))}
          </div>

          <div style={{ display: 'flex', gap: 6, alignItems: 'center' }}>
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search FIDE, Glicko-2, PGN, lag…"
              aria-label="Search Nocturne Parlor FAQ"
              className="cw-input"
            />
            {query.trim().length > 0 && (
              <button type="button" onClick={() => setQuery('')} className="cw-btn-mini">
                Clear
              </button>
            )}
          </div>
        </div>

        {visibleItems.length === 0 ? (
          <div className="cw-astral-panel" style={{ padding: 24, textAlign: 'center', color: '#8e86ab' }}>
            <p style={{ margin: 0, fontSize: 13.5 }}>
              No FAQ entries match &ldquo;{query}&rdquo; in this category.
            </p>
            <button
              type="button"
              onClick={() => {
                setCategory('all');
                setQuery('');
              }}
              className="cw-btn-mini"
              style={{ marginTop: 12 }}
            >
              Show All {CHESS_FAQ_ITEMS.length} Questions
            </button>
          </div>
        ) : (
          <div className="cw-faq-list">
            {visibleItems.map((item) => {
              const isOpen = openIds.has(item.id);
              const panelId = `faq-panel-${item.id}`;
              const btnId = `faq-btn-${item.id}`;
              return (
                <div
                  key={item.id}
                  className={`cw-faq-item${isOpen ? ' cw-faq-item--open' : ''}`}
                >
                  <button
                    id={btnId}
                    type="button"
                    aria-expanded={isOpen}
                    aria-controls={panelId}
                    onClick={() => toggleItem(item.id)}
                    className="cw-faq-trigger"
                  >
                    <span className="cw-faq-trigger__q">
                      <AstralStarIcon size={10} color={isOpen ? '#e8c987' : '#8e86ab'} />
                      <span>{item.question}</span>
                    </span>
                    <span className="cw-faq-trigger__icon cw-mono" aria-hidden="true">
                      {isOpen ? '−' : '+'}
                    </span>
                  </button>

                  {isOpen && (
                    <div id={panelId} role="region" aria-labelledby={btnId} className="cw-faq-panel">
                      <p className="cw-faq-answer">{item.answer}</p>
                      {item.relatedLink && (
                        <div style={{ marginTop: 12 }}>
                          <Link href={item.relatedLink.href} className="cw-btn-mini">
                            {item.relatedLink.label}
                          </Link>
                        </div>
                      )}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </section>
  );
}
