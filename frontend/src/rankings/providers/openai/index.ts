// [LAYER: UI]
import type { RankingProviderGuide, RankingProviderModule } from '../types';

export class OpenAiRankingModule implements RankingProviderModule {
  readonly id = 'openai';
  readonly displayName = 'OpenAI';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'OA',
      accent: {
        colorHex: '#3a5ee0',
        bg: 'rgba(58, 94, 224, 0.2)',
        border: 'rgba(105, 138, 255, 0.45)',
        text: '#c8d5ff',
      },
      tier: 'flagship',
      wireProtocol: 'open_ai_responses',
      isLocal: false,
      bestFor: 'Flagship multi-file coding, Responses API caching & fast iteration',
      billingHint: 'Pay-per-token',
      docsUrl: 'https://platform.openai.com/docs/models',
      aliases: ['openai-api', 'openai_api'],
      models: [
        {
          id: 'gpt-6-luna',
          label: 'GPT-6 Luna',
          role: 'Balanced Frontier',
          summary:
            'Low-latency structured tool calling and steady prefix cache reuse across coding loops.',
          aliases: ['gpt6-luna'],
          contextWindowTokens: 400_000,
        },
        {
          id: 'gpt-6-luna-pro',
          label: 'GPT-6 Luna Pro',
          role: 'Deep Reasoning',
          summary: 'High-effort architectural synthesis and verification-heavy refactors.',
          contextWindowTokens: 400_000,
        },
        {
          id: 'gpt-6.3-astra',
          label: 'GPT-6.3 Astra',
          role: 'Agentic Coding',
          summary:
            'High-precision parallel tool fan-out tuned for long multi-step repository engineering.',
          aliases: ['gpt-6.2-astra'],
          contextWindowTokens: 400_000,
        },
        {
          id: 'gpt-5.6-terra',
          label: 'GPT-5.6 Terra',
          role: 'High-Volume Workhorse',
          summary:
            'Fast, reliable everyday coding workhorse with tight edit discipline and low wall-clock TTFT.',
          contextWindowTokens: 256_000,
        },
        {
          id: 'gpt-4o',
          label: 'GPT-4o',
          role: 'Fast Generalist',
          summary:
            'Responsive multimodal generalist used for quick triage, docs, and lightweight code edits.',
          aliases: ['gpt-4o-latest'],
          contextWindowTokens: 128_000,
        },
      ],
    };
  }
}

export class OpenAiCodexRankingModule implements RankingProviderModule {
  readonly id = 'openai-codex';
  readonly displayName = 'OpenAI Codex';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'CX',
      accent: {
        colorHex: '#ffb340',
        bg: 'rgba(255, 179, 64, 0.18)',
        border: 'rgba(255, 179, 64, 0.45)',
        text: '#ffd28a',
      },
      tier: 'subscription_hub',
      wireProtocol: 'open_ai_codex',
      isLocal: false,
      bestFor: 'ChatGPT/Codex OAuth subscription-backed agent execution',
      billingHint: 'Subscription',
      docsUrl: 'https://platform.openai.com/docs/codex',
      aliases: ['codex', 'openai_codex', 'chatgpt-codex'],
      models: [
        {
          id: 'gpt-6-luna',
          label: 'GPT-6 Luna (Codex)',
          role: 'Subscription Frontier',
          summary: 'Subscription-routed Luna execution via the Codex OAuth transport.',
          contextWindowTokens: 400_000,
        },
        {
          id: 'gpt-6-luna-pro',
          label: 'GPT-6 Luna Pro (Codex)',
          role: 'Subscription Deep',
          summary: 'Extended-horizon coding turns routed over Codex subscription quotas.',
          contextWindowTokens: 400_000,
        },
        {
          id: 'gpt-5.6-terra',
          label: 'GPT-5.6 Terra (Codex)',
          role: 'Subscription Workhorse',
          summary: 'Subscription-backed Terra turns for iterative terminal and test execution.',
          contextWindowTokens: 256_000,
        },
      ],
    };
  }
}
