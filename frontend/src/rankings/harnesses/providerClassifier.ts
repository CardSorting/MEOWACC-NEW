// [LAYER: UI]
/**
 * 1:1 TypeScript mirror of `src/domain/telemetry/harnesses/provider_classifier.rs`.
 * Disambiguates cross-hosted models via sanitized api_host, Bedrock/Vertex/OpenRouter/Ollama
 * wire formats, vendor prefixes, model families, and harness-native defaults.
 */

export type ProviderClassificationSource =
  | 'explicit_provider'
  | 'api_host_endpoint'
  | 'model_wire_format'
  | 'model_vendor_prefix'
  | 'model_family_heuristic'
  | 'harness_default_provider';

export interface ProviderClassificationPreview {
  providerId: string;
  source: ProviderClassificationSource;
  confidence: number;
  matchedSignal: string;
  sanitizedApiHost: string;
}

const GENERIC_PROVIDERS = new Set(['', 'auto', 'default', 'unknown', 'none', 'provider', 'custom']);

export function sanitizeApiHostClient(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed || trimmed.length > 256) return '';
  const withoutScheme = trimmed.includes('://') ? trimmed.split('://').slice(1).join('://') : trimmed;
  const authority = (withoutScheme.split(/[/?#]/)[0] ?? '').trim();
  if (!authority) return '';
  const hostPort = (authority.includes('@') ? authority.split('@').pop() ?? '' : authority)
    .trim()
    .toLowerCase();
  if (!hostPort) return '';

  let host = hostPort;
  let port = '';
  if (hostPort.startsWith('[')) {
    const closeIdx = hostPort.indexOf(']');
    if (closeIdx < 0) return '';
    host = hostPort.slice(1, closeIdx);
    const rest = hostPort.slice(closeIdx + 1);
    if (rest.startsWith(':')) port = rest.slice(1);
  } else if (hostPort.includes(':')) {
    const idx = hostPort.lastIndexOf(':');
    const maybePort = hostPort.slice(idx + 1);
    if (/^\d+$/.test(maybePort)) {
      host = hostPort.slice(0, idx);
      port = maybePort;
    }
  }
  if (!host || !/^[a-z0-9.-:]+$/.test(host)) return '';
  const isLoopback = host === 'localhost' || host === '127.0.0.1' || host === '::1' || host === '0.0.0.0';
  return isLoopback && port ? `${host}:${port}` : host;
}

function classifyFromApiHost(host: string): string | null {
  if (!host) return null;
  if (
    host.startsWith('localhost:') ||
    host.startsWith('127.0.0.1:') ||
    host.startsWith('::1:') ||
    host.startsWith('0.0.0.0:')
  ) {
    const port = host.split(':').pop();
    if (port === '11434') return 'ollama';
    if (port === '1234') return 'lmstudio';
    if (port === '8000') return 'vllm';
    if (port === '8080' || port === '8081') return 'llamacpp';
    if (port === '4000') return 'litellm';
    if (port === '30000') return 'sglang';
    return null;
  }
  if (host === 'openrouter.ai' || host.endsWith('.openrouter.ai')) return 'openrouter';
  if (host.endsWith('.amazonaws.com') && host.includes('bedrock')) return 'amazon-bedrock';
  if (host.endsWith('.aiplatform.googleapis.com') || host === 'aiplatform.googleapis.com') {
    return 'google-vertex';
  }
  if (host === 'generativelanguage.googleapis.com') return 'gemini';
  if (
    host.endsWith('.openai.azure.com') ||
    host.endsWith('.services.ai.azure.com') ||
    host.endsWith('.models.ai.azure.com')
  ) {
    return 'azure';
  }
  if (host === 'api.anthropic.com' || host.endsWith('.anthropic.com')) return 'anthropic';
  if (host === 'chatgpt.com' || host === 'api.chatgpt.com') return 'openai-codex';
  if (host === 'api.openai.com' || host.endsWith('.openai.com')) return 'openai';
  if (host === 'api.deepseek.com' || host.endsWith('.deepseek.com')) return 'deepseek';
  if (host === 'api.x.ai' || host.endsWith('.x.ai')) return 'xai';
  if (host === 'api.mistral.ai' || host === 'codestral.mistral.ai' || host.endsWith('.mistral.ai')) {
    return 'mistral';
  }
  if (host === 'api.groq.com' || host.endsWith('.groq.com')) return 'groq';
  if (host === 'api.fireworks.ai' || host.endsWith('.fireworks.ai')) return 'fireworks';
  if (host === 'api.together.xyz' || host.endsWith('.together.xyz')) return 'together';
  if (host === 'api.cerebras.ai' || host.endsWith('.cerebras.ai')) return 'cerebras';
  if (host === 'api.sambanova.ai' || host.endsWith('.sambanova.ai')) return 'sambanova';
  if (host === 'api.perplexity.ai' || host.endsWith('.perplexity.ai')) return 'perplexity';
  if (host === 'api.cohere.com' || host === 'api.cohere.ai') return 'cohere';
  if (host === 'api.moonshot.cn' || host === 'api.moonshot.ai') return 'moonshot';
  if (host === 'open.bigmodel.cn' || host === 'api.z.ai') return 'zhipu';
  if (host === 'dashscope.aliyuncs.com' || host === 'dashscope-intl.aliyuncs.com') return 'qwen';
  if (host === 'api.minimax.chat' || host === 'api.minimaxi.chat' || host.endsWith('.minimax.io')) {
    return 'minimax';
  }
  if (host === 'api.deepinfra.com') return 'deepinfra';
  if (host === 'api.hyperbolic.xyz') return 'hyperbolic';
  if (host === 'api.novita.ai') return 'novita';
  if (host === 'api.siliconflow.cn' || host === 'api.siliconflow.com') return 'siliconflow';
  if (host === 'api.nebius.ai' || host === 'api.studio.nebius.ai') return 'nebius';
  if (host === 'inference.baseten.co') return 'baseten';
  if (host === 'api.replicate.com') return 'replicate';
  if (host === 'router.huggingface.co' || host === 'api-inference.huggingface.co') return 'huggingface';
  if (host === 'gateway.ai.cloudflare.com' || host.endsWith('.ai.cloudflare.com')) return 'cloudflare';
  if (host === 'ai-gateway.vercel.sh' || host.endsWith('.vercel.sh')) return 'vercel';
  if (host === 'api.inceptionlabs.ai') return 'inception';
  if (host === 'models.inference.ai.azure.com' || host === 'models.github.ai') return 'github-models';
  return null;
}

export function classifyProviderAndModelClient(input: {
  harnessId: string;
  explicitProvider?: string;
  apiHost?: string;
  rawModel: string;
  harnessDefaultProvider?: string;
}): ProviderClassificationPreview {
  const sanitizedApiHost = sanitizeApiHostClient(input.apiHost ?? '');
  const explicit = (input.explicitProvider ?? '').trim().toLowerCase();
  if (explicit && !GENERIC_PROVIDERS.has(explicit)) {
    return {
      providerId: explicit === 'google' ? 'gemini' : explicit,
      source: 'explicit_provider',
      confidence: 1.0,
      matchedSignal: `explicit:${explicit}`,
      sanitizedApiHost,
    };
  }

  const fromHost = classifyFromApiHost(sanitizedApiHost);
  if (fromHost) {
    return {
      providerId: fromHost,
      source: 'api_host_endpoint',
      confidence: 0.97,
      matchedSignal: `host:${sanitizedApiHost}`,
      sanitizedApiHost,
    };
  }

  const m = input.rawModel.trim().toLowerCase();
  if (
    m.startsWith('us.anthropic.') ||
    m.startsWith('eu.anthropic.') ||
    m.startsWith('apac.anthropic.') ||
    m.startsWith('global.anthropic.') ||
    m.startsWith('us.amazon.') ||
    m.startsWith('us.meta.') ||
    m.startsWith('anthropic.claude-') ||
    m.startsWith('amazon.nova-') ||
    m.endsWith('-v1:0') ||
    m.endsWith('-v2:0')
  ) {
    return {
      providerId: 'amazon-bedrock',
      source: 'model_wire_format',
      confidence: 0.93,
      matchedSignal: 'wire:bedrock_model_id',
      sanitizedApiHost,
    };
  }

  if (m.startsWith('publishers/') || /@\d{6,}$/.test(m)) {
    return {
      providerId: 'google-vertex',
      source: 'model_wire_format',
      confidence: 0.93,
      matchedSignal: 'wire:vertex_model_version',
      sanitizedApiHost,
    };
  }

  if (m.startsWith('accounts/fireworks/models/')) {
    return {
      providerId: 'fireworks',
      source: 'model_wire_format',
      confidence: 0.93,
      matchedSignal: 'wire:fireworks_account_model',
      sanitizedApiHost,
    };
  }

  if ([':free', ':nitro', ':floor', ':thinking', ':extended', ':exacto'].some((s) => m.endsWith(s))) {
    return {
      providerId: 'openrouter',
      source: 'model_wire_format',
      confidence: 0.93,
      matchedSignal: 'wire:openrouter_route_tag',
      sanitizedApiHost,
    };
  }

  if (!m.includes('/') && m.includes(':')) {
    const tag = m.split(':').pop() ?? '';
    if (tag === 'latest' || tag.endsWith('b') || tag.includes('q4') || tag.includes('q8') || tag.includes('fp16')) {
      return {
        providerId: 'ollama',
        source: 'model_wire_format',
        confidence: 0.93,
        matchedSignal: 'wire:ollama_local_tag',
        sanitizedApiHost,
      };
    }
  }

  if (m.includes('/')) {
    const vendor = m.split('/')[0];
    const vendorMap: Record<string, string> = {
      anthropic: 'anthropic',
      openai: 'openai',
      google: 'gemini',
      gemini: 'gemini',
      deepseek: 'deepseek',
      xai: 'xai',
      'x-ai': 'xai',
      mistralai: 'mistral',
      mistral: 'mistral',
      qwen: 'qwen',
      cohere: 'cohere',
      moonshotai: 'moonshot',
      moonshot: 'moonshot',
      'z-ai': 'zhipu',
      zhipu: 'zhipu',
      minimax: 'minimax',
      'meta-llama': 'openrouter',
      bedrock: 'amazon-bedrock',
      vertex: 'google-vertex',
      azure: 'azure',
      groq: 'groq',
      fireworks: 'fireworks',
      together: 'together',
      cerebras: 'cerebras',
      ollama: 'ollama',
    };
    if (vendorMap[vendor]) {
      return {
        providerId: vendorMap[vendor],
        source: 'model_vendor_prefix',
        confidence: 0.89,
        matchedSignal: `prefix:${vendor}/`,
        sanitizedApiHost,
      };
    }
  }

  if (m.includes('claude')) {
    const isAws = input.harnessId === 'amazon-q' || input.harnessId === 'kiro';
    return {
      providerId: isAws ? 'amazon-bedrock' : 'anthropic',
      source: 'model_family_heuristic',
      confidence: 0.84,
      matchedSignal: isAws ? 'family:claude+aws_harness' : 'family:claude',
      sanitizedApiHost,
    };
  }
  if (m.includes('codex') || (input.harnessId === 'codex-cli' && m.includes('gpt'))) {
    return {
      providerId: 'openai-codex',
      source: 'model_family_heuristic',
      confidence: 0.84,
      matchedSignal: 'family:codex',
      sanitizedApiHost,
    };
  }
  if (m.includes('gpt') || /^o[0-9]/.test(m)) {
    return {
      providerId: 'openai',
      source: 'model_family_heuristic',
      confidence: 0.84,
      matchedSignal: 'family:openai_gpt_o',
      sanitizedApiHost,
    };
  }
  if (m.includes('gemini')) {
    return { providerId: 'gemini', source: 'model_family_heuristic', confidence: 0.84, matchedSignal: 'family:gemini', sanitizedApiHost };
  }
  if (m.includes('deepseek')) {
    return { providerId: 'deepseek', source: 'model_family_heuristic', confidence: 0.84, matchedSignal: 'family:deepseek', sanitizedApiHost };
  }
  if (m.includes('grok')) {
    return { providerId: 'xai', source: 'model_family_heuristic', confidence: 0.84, matchedSignal: 'family:grok', sanitizedApiHost };
  }
  if (m.includes('mistral') || m.includes('codestral') || m.includes('devstral')) {
    return { providerId: 'mistral', source: 'model_family_heuristic', confidence: 0.84, matchedSignal: 'family:mistral', sanitizedApiHost };
  }
  if (m.includes('qwen')) {
    return { providerId: 'qwen', source: 'model_family_heuristic', confidence: 0.84, matchedSignal: 'family:qwen', sanitizedApiHost };
  }
  if (m.includes('kimi')) {
    return { providerId: 'moonshot', source: 'model_family_heuristic', confidence: 0.84, matchedSignal: 'family:kimi', sanitizedApiHost };
  }
  if (m.includes('glm')) {
    return { providerId: 'zhipu', source: 'model_family_heuristic', confidence: 0.84, matchedSignal: 'family:glm', sanitizedApiHost };
  }
  if (m.includes('minimax')) {
    return { providerId: 'minimax', source: 'model_family_heuristic', confidence: 0.84, matchedSignal: 'family:minimax', sanitizedApiHost };
  }
  if (m.includes('nova')) {
    return { providerId: 'amazon-bedrock', source: 'model_family_heuristic', confidence: 0.84, matchedSignal: 'family:amazon_nova', sanitizedApiHost };
  }
  if (m.includes('llama')) {
    return { providerId: 'ollama', source: 'model_family_heuristic', confidence: 0.84, matchedSignal: 'family:llama_local', sanitizedApiHost };
  }

  return {
    providerId: input.harnessDefaultProvider ?? 'openrouter',
    source: 'harness_default_provider',
    confidence: 0.6,
    matchedSignal: `harness_default:${input.harnessId}`,
    sanitizedApiHost,
  };
}
