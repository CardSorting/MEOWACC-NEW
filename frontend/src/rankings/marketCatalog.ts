// [LAYER: UI]
/**
 * Build-time canonical model slug catalog for Next.js static export (`generateStaticParams`).
 * Unions every model from the 65-provider Factory with active HEAV3NS-MICRO observed slugs.
 */

import { rankingProviderFactory } from './factory';
import { canonicalModelSlugClient } from './marketTypes';

export interface StaticCatalogModelInfo {
  slug: string;
  label: string;
  role: string;
  summary: string;
  contextWindowTokens: number;
  providers: Array<{ id: string; displayName: string; monogram: string; colorHex: string }>;
}

const OBSERVED_FLEET_MODELS: Array<{
  id: string;
  label: string;
  role: string;
  providerId: string;
}> = [
  { id: 'gpt-6-luna', label: 'GPT-6 Luna', role: 'Frontier Coding', providerId: 'openai-codex' },
  { id: 'gpt-6-luna-pro', label: 'GPT-6 Luna Pro', role: 'Deep Reasoning', providerId: 'openai-codex' },
  { id: 'gpt-5.6-terra', label: 'GPT-5.6 Terra', role: 'Balanced Coding', providerId: 'openai' },
  { id: 'gpt-6.3-astra', label: 'GPT-6.3 Astra', role: 'Fast Frontier', providerId: 'openai' },
];

export function listCanonicalCatalogModels(): StaticCatalogModelInfo[] {
  const bySlug = new Map<string, StaticCatalogModelInfo>();

  for (const guide of rankingProviderFactory.catalogGuides()) {
    for (const m of guide.models) {
      const slug = canonicalModelSlugClient(m.id);
      const existing = bySlug.get(slug);
      const provEntry = {
        id: guide.id,
        displayName: guide.displayName,
        monogram: guide.monogram,
        colorHex: guide.accent.colorHex,
      };
      if (existing) {
        if (!existing.providers.some((p) => p.id === guide.id)) {
          existing.providers.push(provEntry);
        }
        existing.contextWindowTokens = Math.max(
          existing.contextWindowTokens,
          m.contextWindowTokens,
        );
      } else {
        bySlug.set(slug, {
          slug,
          label: m.label.replace(/\s*\(Codex\)$/i, ''),
          role: m.role,
          summary: m.summary,
          contextWindowTokens: m.contextWindowTokens,
          providers: [provEntry],
        });
      }
    }
  }

  for (const obs of OBSERVED_FLEET_MODELS) {
    const slug = canonicalModelSlugClient(obs.id);
    if (!bySlug.has(slug)) {
      const guide = rankingProviderFactory.getGuide(obs.providerId);
      bySlug.set(slug, {
        slug,
        label: obs.label,
        role: obs.role,
        summary: `Observed live from HEAV3NS-MICRO coding turns routed through ${guide.displayName}.`,
        contextWindowTokens: 256_000,
        providers: [
          {
            id: guide.id,
            displayName: guide.displayName,
            monogram: guide.monogram,
            colorHex: guide.accent.colorHex,
          },
        ],
      });
    }
  }

  return Array.from(bySlug.values());
}

export function findCatalogModelBySlug(slug: string): StaticCatalogModelInfo | null {
  const norm = canonicalModelSlugClient(slug);
  return listCanonicalCatalogModels().find((m) => m.slug === norm) ?? null;
}
