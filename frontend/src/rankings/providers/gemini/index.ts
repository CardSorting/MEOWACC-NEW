// [LAYER: UI]
import type { RankingProviderGuide, RankingProviderModule } from '../types';

export class GeminiRankingModule implements RankingProviderModule {
  readonly id = 'gemini';
  readonly displayName = 'Google Gemini';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'GG',
      accent: {
        colorHex: '#a9b9ff',
        bg: 'rgba(169, 185, 255, 0.18)',
        border: 'rgba(169, 185, 255, 0.44)',
        text: '#d3dcff',
      },
      tier: 'flagship',
      wireProtocol: 'gemini_native',
      isLocal: false,
      bestFor: 'Long-context repository comprehension & multimodal code reviews',
      billingHint: 'Pay-per-token',
      docsUrl: 'https://ai.google.dev/gemini-api/docs/models',
      aliases: ['google', 'google-gemini', 'google-ai', 'vertex'],
      models: [
        {
          id: 'gemini-4-neon',
          label: 'Gemini 4 Neon',
          role: 'Balanced',
          summary: 'Large-context coding assistant balancing repository breadth with snappy latency.',
          contextWindowTokens: 1_000_000,
        },
        {
          id: 'gemini-4-carbon',
          label: 'Gemini 4 Carbon',
          role: 'Flagship',
          summary: 'Heavyweight deep-reasoning tier for multi-file migrations and complex specs.',
          contextWindowTokens: 1_000_000,
        },
        {
          id: 'gemini-4-hydrogen',
          label: 'Gemini 4 Hydrogen',
          role: 'Fastest',
          summary: 'Low-cost, low-TTFT engine for high-frequency edits and test loops.',
          contextWindowTokens: 1_000_000,
        },
      ],
    };
  }
}
