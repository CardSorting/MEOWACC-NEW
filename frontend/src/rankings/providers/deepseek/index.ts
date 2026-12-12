// [LAYER: UI]
import type { RankingProviderGuide, RankingProviderModule } from '../types';

export class DeepSeekRankingModule implements RankingProviderModule {
  readonly id = 'deepseek';
  readonly displayName = 'DeepSeek';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'DS',
      accent: {
        colorHex: '#5ac8fa',
        bg: 'rgba(90, 200, 250, 0.18)',
        border: 'rgba(90, 200, 250, 0.42)',
        text: '#a6e4ff',
      },
      tier: 'flagship',
      wireProtocol: 'open_ai_chat',
      isLocal: false,
      bestFor: 'Value-leading frontier reasoning & low cost per verified ship',
      billingHint: 'Low-cost per-token',
      docsUrl: 'https://api-docs.deepseek.com',
      aliases: ['deepseek-ai'],
      models: [
        {
          id: 'deepseek-v4-pro',
          label: 'DeepSeek V4 Pro',
          role: 'Flagship Reasoning',
          summary:
            'High-value analytical reasoning for algorithms, compilers, and backend refactors.',
          aliases: ['deepseek-reasoner'],
          contextWindowTokens: 128_000,
        },
        {
          id: 'deepseek-flash',
          label: 'DeepSeek Flash',
          role: 'Fast & Value',
          summary:
            'Economical coding turns with crisp diff execution at a fraction of frontier API cost.',
          aliases: ['deepseek-chat'],
          contextWindowTokens: 128_000,
        },
      ],
    };
  }
}
