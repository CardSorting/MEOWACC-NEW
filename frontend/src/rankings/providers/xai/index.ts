// [LAYER: UI]
import type { RankingProviderGuide, RankingProviderModule } from '../types';

export class XaiRankingModule implements RankingProviderModule {
  readonly id = 'xai';
  readonly displayName = 'xAI Grok';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'XA',
      accent: {
        colorHex: '#ff2d8d',
        bg: 'rgba(255, 45, 141, 0.16)',
        border: 'rgba(255, 45, 141, 0.42)',
        text: '#ff96c6',
      },
      tier: 'flagship',
      wireProtocol: 'open_ai_chat',
      isLocal: false,
      bestFor: 'High-speed coding & live technical triage',
      billingHint: 'Pay-per-token',
      docsUrl: 'https://docs.x.ai/docs/models',
      aliases: ['grok', 'x-ai'],
      models: [
        {
          id: 'grok-code-fast',
          label: 'Grok Code Fast',
          role: 'Fast Coding',
          summary: 'Low-latency agent coding model tuned for rapid iterative edits.',
          contextWindowTokens: 256_000,
        },
        {
          id: 'grok-4',
          label: 'Grok 4',
          role: 'Flagship',
          summary: 'Frontier reasoning model for demanding technical debugging and synthesis.',
          contextWindowTokens: 256_000,
        },
      ],
    };
  }
}
