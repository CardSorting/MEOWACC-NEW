// [LAYER: UI]
import type { RankingProviderGuide, RankingProviderModule } from '../types';

export class OpenRouterRankingModule implements RankingProviderModule {
  readonly id = 'openrouter';
  readonly displayName = 'OpenRouter';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'OR',
      accent: {
        colorHex: '#8b5cf6',
        bg: 'rgba(139, 92, 246, 0.18)',
        border: 'rgba(139, 92, 246, 0.42)',
        text: '#c4b5fd',
      },
      tier: 'fast_router',
      wireProtocol: 'open_ai_chat',
      isLocal: false,
      bestFor: 'Single-key multi-lab routing & fallback aggregation',
      billingHint: 'Unified credits',
      docsUrl: 'https://openrouter.ai/models',
      aliases: ['open-router'],
      models: [
        {
          id: 'openrouter/auto',
          label: 'OpenRouter Auto',
          role: 'Meta Router',
          summary: 'Dynamic multi-provider routing with automatic upstream failover.',
          contextWindowTokens: 200_000,
        },
      ],
    };
  }
}

export class GroqRankingModule implements RankingProviderModule {
  readonly id = 'groq';
  readonly displayName = 'Groq LPU';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'GQ',
      accent: {
        colorHex: '#f97316',
        bg: 'rgba(249, 115, 22, 0.18)',
        border: 'rgba(249, 115, 22, 0.42)',
        text: '#fdba74',
      },
      tier: 'fast_router',
      wireProtocol: 'open_ai_chat',
      isLocal: false,
      bestFor: 'Ultra-low TTFT & high tokens/sec open-weights inference',
      billingHint: 'Pay-per-token',
      docsUrl: 'https://console.groq.com/docs/models',
      aliases: [],
      models: [
        {
          id: 'llama-3.3-70b-versatile',
          label: 'Llama 3.3 70B (Groq)',
          role: 'Ultra-Fast',
          summary: 'Sub-second time-to-first-token open-weights inference on LPU hardware.',
          contextWindowTokens: 128_000,
        },
      ],
    };
  }
}

export class CerebrasRankingModule implements RankingProviderModule {
  readonly id = 'cerebras';
  readonly displayName = 'Cerebras';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'CB',
      accent: {
        colorHex: '#ec4899',
        bg: 'rgba(236, 72, 153, 0.18)',
        border: 'rgba(236, 72, 153, 0.42)',
        text: '#f9a8d4',
      },
      tier: 'fast_router',
      wireProtocol: 'open_ai_chat',
      isLocal: false,
      bestFor: 'Wafer-scale instantaneous code streaming',
      billingHint: 'Pay-per-token',
      docsUrl: 'https://inference-docs.cerebras.ai',
      aliases: [],
      models: [
        {
          id: 'qwen-3-coder-480b',
          label: 'Qwen 3 Coder (Cerebras)',
          role: 'Wafer-Scale',
          summary: 'Multi-thousand tokens/sec code generation for rapid test-fix loops.',
          contextWindowTokens: 128_000,
        },
      ],
    };
  }
}

export class TogetherRankingModule implements RankingProviderModule {
  readonly id = 'together';
  readonly displayName = 'Together AI';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'TG',
      accent: {
        colorHex: '#14b8a6',
        bg: 'rgba(20, 184, 166, 0.18)',
        border: 'rgba(20, 184, 166, 0.42)',
        text: '#5eead4',
      },
      tier: 'fast_router',
      wireProtocol: 'open_ai_chat',
      isLocal: false,
      bestFor: 'Managed open-weights coding & reasoning models',
      billingHint: 'Pay-per-token',
      docsUrl: 'https://docs.together.ai/docs/serverless-models',
      aliases: ['together-ai', 'togetherai'],
      models: [
        {
          id: 'Qwen/Qwen3-Coder-480B-A35B-Instruct',
          label: 'Qwen 3 Coder 480B',
          role: 'Open-Weights Frontier',
          summary: 'High-capacity open-weights coding specialist hosted on Together serverless GPUs.',
          contextWindowTokens: 256_000,
        },
      ],
    };
  }
}

export class FireworksRankingModule implements RankingProviderModule {
  readonly id = 'fireworks';
  readonly displayName = 'Fireworks AI';

  guide(): RankingProviderGuide {
    return {
      id: this.id,
      displayName: this.displayName,
      monogram: 'FW',
      accent: {
        colorHex: '#eab308',
        bg: 'rgba(234, 179, 8, 0.18)',
        border: 'rgba(234, 179, 8, 0.42)',
        text: '#fde047',
      },
      tier: 'fast_router',
      wireProtocol: 'open_ai_chat',
      isLocal: false,
      bestFor: 'Low-latency quantized open-weights & speculative decoding',
      billingHint: 'Pay-per-token',
      docsUrl: 'https://docs.fireworks.ai/getting-started/introduction',
      aliases: ['fireworks-ai', 'fireworksai'],
      models: [
        {
          id: 'accounts/fireworks/models/deepseek-v3p1',
          label: 'DeepSeek V3.1 (Fireworks)',
          role: 'Fast Open-Weights',
          summary: 'Accelerated open-weights coding inference with low tail latency.',
          contextWindowTokens: 128_000,
        },
      ],
    };
  }
}
