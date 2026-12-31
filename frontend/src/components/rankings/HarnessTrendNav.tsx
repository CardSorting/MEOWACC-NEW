// [LAYER: UI]
'use client';

import Link from 'next/link';
import {
  HARNESS_TREND_SLUGS,
  HARNESS_TREND_SPECS,
  type HarnessTrendSlug,
} from '../../rankings/paretoEngine';
import { getTrendsDict, type TrendsLocale } from '../../rankings/trendsI18n';

export function HarnessTrendNav({
  active,
  locale,
}: {
  active: 'hub' | HarnessTrendSlug;
  locale: TrendsLocale;
}) {
  const dict = getTrendsDict(locale);
  const langSuffix = locale !== 'en' ? `?lang=${locale}` : '';

  return (
    <div className="ht-trend-nav">
      <nav aria-label="Harness trend views" className="ht-trend-nav__tabs">
        <Link
          href={`/harnesses/trends${langSuffix}`}
          className={`ht-trend-nav__tab ${active === 'hub' ? 'is-active' : ''}`}
          aria-current={active === 'hub' ? 'page' : undefined}
        >
          <span>{dict.allTrendsNav}</span>
        </Link>

        {HARNESS_TREND_SLUGS.map((slug) => {
          const spec = HARNESS_TREND_SPECS[slug];
          const copy = dict.trends[slug];
          return (
            <Link
              key={slug}
              href={`/harnesses/trends/${slug}${langSuffix}`}
              className={`ht-trend-nav__tab ${active === slug ? 'is-active' : ''}`}
              aria-current={active === slug ? 'page' : undefined}
            >
              <span
                className="ht-trend-nav__dot"
                style={{ background: spec.accentHex }}
                aria-hidden="true"
              />
              <span>{copy.shortTitle}</span>
            </Link>
          );
        })}
      </nav>

      <Link href="/harnesses" className="ht-trend-nav__back">
        ← {dict.backToHarnesses}
      </Link>
    </div>
  );
}

export function HarnessTrendsDirectory({
  locale,
  excludeSlug,
}: {
  locale: TrendsLocale;
  excludeSlug?: HarnessTrendSlug;
}) {
  const dict = getTrendsDict(locale);
  const langSuffix = locale !== 'en' ? `?lang=${locale}` : '';
  const slugs = excludeSlug
    ? HARNESS_TREND_SLUGS.filter((s) => s !== excludeSlug)
    : HARNESS_TREND_SLUGS;

  return (
    <div className="ht-directory-grid" aria-label="Dedicated harness trend pages">
      {slugs.map((slug) => {
        const spec = HARNESS_TREND_SPECS[slug];
        const copy = dict.trends[slug];
        const yLabel = dict.metrics[spec.defaultY].shortLabel;
        const xLabel = dict.metrics[spec.defaultX].shortLabel;

        return (
          <Link
            key={slug}
            href={`/harnesses/trends/${slug}${langSuffix}`}
            className="ht-dir-card"
          >
            <div>
              <div className="ht-dir-card__head">
                <span
                  className="ht-trend-nav__dot"
                  style={{ background: spec.accentHex }}
                  aria-hidden="true"
                />
                <span className="ht-dir-card__badge">
                  {yLabel} / {xLabel}
                </span>
              </div>
              <h3 style={{ marginTop: 8 }}>{copy.shortTitle}</h3>
              <p style={{ marginTop: 6 }}>{copy.tagline}</p>
            </div>
            <span className="ht-dir-card__cta">{dict.exploreTrendCta} →</span>
          </Link>
        );
      })}
    </div>
  );
}
