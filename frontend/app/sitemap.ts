// [LAYER: UI]
import type { MetadataRoute } from 'next';
import { rankingProviderFactory } from '../src/rankings/factory';
import { rankingHarnessFactory } from '../src/rankings/harnesses';
import { listCanonicalCatalogModels } from '../src/rankings/marketCatalog';
import { HARNESS_TREND_SLUGS } from '../src/rankings/paretoEngine';
import { CHESS_CHARACTER_SLUGS } from '../src/chess/schemas/characters';

export const dynamic = 'force-static';

export default function sitemap(): MetadataRoute.Sitemap {
  const baseRoutes: Array<{ path: string; priority: number; freq: 'daily' | 'weekly' | 'monthly' }> = [
    { path: '', priority: 1.0, freq: 'daily' },
    { path: '/providers', priority: 0.95, freq: 'daily' },
    { path: '/creditwatch', priority: 0.96, freq: 'daily' },
    { path: '/chess', priority: 0.92, freq: 'daily' },
    { path: '/chess/leaderboard', priority: 0.91, freq: 'daily' },
    { path: '/chess/characters', priority: 0.89, freq: 'weekly' },
    ...CHESS_CHARACTER_SLUGS.map((slug) => ({
      path: `/chess/characters/${slug}`,
      priority: 0.85,
      freq: 'weekly' as const,
    })),
    { path: '/chess/matches', priority: 0.88, freq: 'daily' },
    { path: '/chess/codex', priority: 0.86, freq: 'monthly' },
    { path: '/harnesses', priority: 0.95, freq: 'daily' },
    { path: '/arena', priority: 0.95, freq: 'daily' },
    { path: '/arena/shuttles', priority: 0.94, freq: 'daily' },
    { path: '/arena/leaderboard', priority: 0.93, freq: 'daily' },
    { path: '/arena/cli', priority: 0.91, freq: 'weekly' },
    { path: '/arena/methodology', priority: 0.90, freq: 'monthly' },
    { path: '/connect', priority: 0.94, freq: 'weekly' },
    { path: '/harnesses/trends', priority: 0.94, freq: 'daily' },
    ...HARNESS_TREND_SLUGS.map((slug) => ({
      path: `/harnesses/trends/${slug}`,
      priority: 0.92,
      freq: 'daily' as const,
    })),
    { path: '/categories', priority: 0.93, freq: 'daily' },
    { path: '/protocols', priority: 0.92, freq: 'daily' },
    { path: '/meow10', priority: 0.93, freq: 'daily' },
    { path: '/movers', priority: 0.93, freq: 'daily' },
    { path: '/new', priority: 0.92, freq: 'daily' },
    { path: '/screener', priority: 0.92, freq: 'daily' },
    { path: '/signals', priority: 0.92, freq: 'daily' },
    { path: '/heatmap', priority: 0.92, freq: 'daily' },
    { path: '/charts', priority: 0.92, freq: 'daily' },
    { path: '/converter', priority: 0.92, freq: 'weekly' },
    { path: '/watchlist', priority: 0.9, freq: 'weekly' },
    { path: '/compare', priority: 0.92, freq: 'weekly' },
    { path: '/snapshots', priority: 0.9, freq: 'daily' },
    { path: '/widgets', priority: 0.9, freq: 'weekly' },
    { path: '/methodology', priority: 0.9, freq: 'monthly' },
    { path: '/rankings', priority: 0.85, freq: 'daily' },
    { path: '/ops', priority: 0.8, freq: 'weekly' },
    { path: '/account', priority: 0.72, freq: 'weekly' },
    { path: '/auth', priority: 0.65, freq: 'monthly' },
  ];

  const providerRoutes = rankingProviderFactory.catalogGuides().map((g) => ({
    path: `/providers/${g.id}`,
    priority: 0.78,
    freq: 'weekly' as const,
  }));

  const modelRoutes = listCanonicalCatalogModels().map((m) => ({
    path: `/models/${m.slug}`,
    priority: 0.8,
    freq: 'weekly' as const,
  }));

  const harnessRoutes = rankingHarnessFactory.catalogGuides().map((h) => ({
    path: `/harnesses/${h.id}`,
    priority: 0.82,
    freq: 'weekly' as const,
  }));

  return [...baseRoutes, ...providerRoutes, ...harnessRoutes, ...modelRoutes].map((r) => ({
    url: `https://meowacc.com${r.path}`,
    lastModified: new Date('2026-12-12'),
    changeFrequency: r.freq,
    priority: r.priority,
  }));
}
