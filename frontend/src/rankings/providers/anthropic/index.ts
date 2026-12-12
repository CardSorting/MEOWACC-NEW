// [LAYER: UI]
import type { RankingProviderGuide, RankingProviderModule } from '../types';

export class AnthropicRankingModule implements RankingProviderModule {
  readonly id = 'anthropic';
  readonly displayName = 'Anthropic Claude';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'CL',
      accent: {
        colorHex: '#30d158',
        bg: 'rgba(48, 209, 88, 0.16)',
        border: 'rgba(48, 209, 88, 0.42)',
        text: '#7ef09b',
      },
      tier: 'flagship',
      wireProtocol: 'anthropic_messages',
      isLocal: false,
      bestFor: 'High verified-ship rate, clean surgical edits & prompt cache efficiency',
      billingHint: 'Pay-per-token',
      docsUrl: 'https://docs.anthropic.com/en/docs/about-claude/models',
      aliases: ['claude', 'anthropic-api'],
      models: [
        {
          id: 'claude-sonnet-5.5',
          label: 'Claude 5.5 Sonnet',
          role: 'Balanced Shipper',
          summary:
            'High first-try verification rate with disciplined diff hygiene and low wasted tokens.',
          aliases: ['claude-sonnet-5-5'],
          contextWindowTokens: 200_000,
        },
        {
          id: 'claude-opus-5.5',
          label: 'Claude 5.5 Opus',
          role: 'Flagship Architect',
          summary:
            'Deep systems reasoning for multi-crate refactors and invariant-heavy debugging.',
          aliases: ['claude-opus-5-5'],
          contextWindowTokens: 200_000,
        },
        {
          id: 'claude-haiku-5.5',
          label: 'Claude 5.5 Haiku',
          role: 'Fastest',
          summary:
            'Sub-second lightweight coding assistant for quick edits, triage, and commit prep.',
          aliases: ['claude-haiku-5-5'],
          contextWindowTokens: 200_000,
        },
      ],
    };
  }
}
