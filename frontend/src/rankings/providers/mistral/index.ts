// [LAYER: UI]
import type { RankingProviderGuide, RankingProviderModule } from '../types';

export class MistralRankingModule implements RankingProviderModule {
  readonly id = 'mistral';
  readonly displayName = 'Mistral AI';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'MI',
      accent: {
        colorHex: '#ff7f50',
        bg: 'rgba(255, 127, 80, 0.16)',
        border: 'rgba(255, 127, 80, 0.42)',
        text: '#ffb499',
      },
      tier: 'flagship',
      wireProtocol: 'open_ai_chat',
      isLocal: false,
      bestFor: 'Dedicated Devstral/Codestral code-native completion & European hosting',
      billingHint: 'Pay-per-token',
      docsUrl: 'https://docs.mistral.ai/getting-started/models/models_overview/',
      aliases: ['mistral-ai', 'mistralai'],
      models: [
        {
          id: 'devstral-2',
          label: 'Devstral 2',
          role: 'Agentic Coding',
          summary:
            'Purpose-built software engineering model tuned for repository editing and verification.',
          aliases: ['devstral-latest'],
          contextWindowTokens: 256_000,
        },
        {
          id: 'codestral-latest',
          label: 'Codestral',
          role: 'Fast Code',
          summary: 'Snappy code completion and fill-in-the-middle edits across 80+ languages.',
          contextWindowTokens: 256_000,
        },
      ],
    };
  }
}
