// [LAYER: UI]
import type { MetadataRoute } from 'next';

export const dynamic = 'force-static';

export default function sitemap(): MetadataRoute.Sitemap {
  const routes: Array<{ path: string; priority: number; freq: 'weekly' | 'monthly' }> = [
    { path: '', priority: 1, freq: 'weekly' },
    { path: '/code', priority: 0.9, freq: 'weekly' },
    { path: '/rankings', priority: 0.88, freq: 'weekly' },
    { path: '/rankings/models', priority: 0.86, freq: 'weekly' },
    { path: '/rankings/economics', priority: 0.86, freq: 'weekly' },
    { path: '/rankings/telemetry', priority: 0.84, freq: 'weekly' },
    { path: '/rankings/drift', priority: 0.82, freq: 'weekly' },
    { path: '/rankings/compare', priority: 0.8, freq: 'weekly' },
    { path: '/rankings/desk', priority: 0.78, freq: 'weekly' },
    { path: '/pricing', priority: 0.9, freq: 'weekly' },
    { path: '/ops', priority: 0.85, freq: 'weekly' },
    { path: '/ops/budgets', priority: 0.82, freq: 'weekly' },
    { path: '/ops/guardrails', priority: 0.8, freq: 'weekly' },
    { path: '/ops/roi', priority: 0.8, freq: 'weekly' },
    { path: '/ops/seats', priority: 0.8, freq: 'weekly' },
    { path: '/ops/statements', priority: 0.8, freq: 'weekly' },
    { path: '/ops/audit', priority: 0.75, freq: 'weekly' },
    { path: '/account', priority: 0.75, freq: 'weekly' },
    { path: '/account/billing', priority: 0.75, freq: 'weekly' },
    { path: '/account/tokens', priority: 0.7, freq: 'monthly' },
    { path: '/account/sessions', priority: 0.7, freq: 'monthly' },
    { path: '/settings', priority: 0.7, freq: 'monthly' },
    { path: '/auth', priority: 0.7, freq: 'monthly' },
    { path: '/auth/device', priority: 0.6, freq: 'monthly' },
  ];

  return routes.map((r) => ({
    url: `https://meowacc.com${r.path}`,
    lastModified: new Date('2026-12-11'),
    changeFrequency: r.freq,
    priority: r.priority,
  }));
}
