// [LAYER: UI]
import type { Metadata } from 'next';
import { StudioPageFrame } from '../../../src/components/studio/StudioPageFrame';
import { HarnessTrendViewClient } from '../../../src/components/rankings/HarnessTrendViewClient';
import {
  HARNESS_TREND_SLUGS,
  isHarnessTrendSlug,
  type HarnessTrendSlug,
} from '../../../src/rankings/paretoEngine';
import { getTrendsDict } from '../../../src/rankings/trendsI18n';

export { HarnessTrendViewClient, StudioPageFrame, isHarnessTrendSlug };

export function buildTrendStaticParams(): Array<{ trend: HarnessTrendSlug }> {
  return HARNESS_TREND_SLUGS.map((trend) => ({ trend }));
}

export function buildTrendPageMetadata(trend: string): Metadata {
  if (!isHarnessTrendSlug(trend)) {
    return { title: 'Harness Trend Not Found — MEOW/ACC' };
  }
  const copy = getTrendsDict('en').trends[trend];
  return {
    title: `${copy.title} — Harness Trends | MEOW/ACC`,
    description: copy.pedagogyLead,
    alternates: { canonical: `/harnesses/trends/${trend}` },
  };
}
