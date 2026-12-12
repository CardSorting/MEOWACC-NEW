// [LAYER: UI]
import type { RankingProviderGuide, RankingProviderModule } from '../types';

export class OllamaRankingModule implements RankingProviderModule {
  readonly id = 'ollama';
  readonly displayName = 'Local Ollama';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'OL',
      accent: {
        colorHex: '#34d399',
        bg: 'rgba(52, 211, 153, 0.16)',
        border: 'rgba(52, 211, 153, 0.42)',
        text: '#6ee7b7',
      },
      tier: 'local_custom',
      wireProtocol: 'local_open_ai',
      isLocal: true,
      bestFor: '100% private $0/token local Apple Silicon & workstation coding',
      billingHint: 'Free local ($0.00)',
      docsUrl: 'https://ollama.com/library',
      aliases: ['local', 'ollama-local'],
      models: [
        {
          id: 'gemma4',
          label: 'Gemma 4 Local',
          role: 'Local Balanced',
          summary: 'Private on-device coding assistant with zero per-token API fees.',
          contextWindowTokens: 128_000,
        },
        {
          id: 'qwen3.8:27b-q4_K_M',
          label: 'Qwen 3.8 27B (Q4)',
          role: 'Local Deep',
          summary: 'Quantized 27B open weights for multi-file local refactoring on Apple Silicon.',
          aliases: ['qwen3'],
          contextWindowTokens: 128_000,
        },
      ],
    };
  }
}

export class LiteLlmRankingModule implements RankingProviderModule {
  readonly id = 'litellm';
  readonly displayName = 'LiteLLM Proxy';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'LL',
      accent: {
        colorHex: '#94a3b8',
        bg: 'rgba(148, 163, 184, 0.16)',
        border: 'rgba(148, 163, 184, 0.4)',
        text: '#cbd5e1',
      },
      tier: 'local_custom',
      wireProtocol: 'custom_open_ai',
      isLocal: false,
      bestFor: 'Self-hosted enterprise gateway & internal model routing',
      billingHint: 'Self-hosted proxy',
      docsUrl: 'https://docs.litellm.ai',
      aliases: ['lite-llm', 'proxy'],
      models: [],
    };
  }
}

export class CustomRankingModule implements RankingProviderModule {
  readonly id = 'custom';
  readonly displayName = 'Custom Endpoint';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'CU',
      accent: {
        colorHex: '#cbd5e1',
        bg: 'rgba(203, 213, 225, 0.14)',
        border: 'rgba(203, 213, 225, 0.35)',
        text: '#e2e8f0',
      },
      tier: 'local_custom',
      wireProtocol: 'custom_open_ai',
      isLocal: false,
      bestFor: 'Any verified custom OpenAI-compatible or private endpoint',
      billingHint: 'Custom',
      docsUrl: 'https://meowacc.com/rankings',
      aliases: [],
      models: [],
    };
  }
}
