// [LAYER: UI]
import type {
  RankingModelGuide,
  RankingProviderGuide,
  RankingProviderModule,
  RankingProviderTier,
  RankingWireProtocol,
} from '../types';

function makeAccent(colorHex: string) {
  return {
    colorHex,
    bg: `${colorHex}26`,
    border: `${colorHex}73`,
    text: '#eef2ff',
  };
}

interface EcosystemSeed {
  id: string;
  displayName: string;
  monogram: string;
  colorHex: string;
  tier: RankingProviderTier;
  wireProtocol: RankingWireProtocol;
  isLocal?: boolean;
  bestFor: string;
  billingHint: string;
  docsUrl: string;
  aliases: string[];
  models?: RankingModelGuide[];
}

export class EcosystemRankingModule implements RankingProviderModule {
  readonly id: string;
  readonly displayName: string;
  private readonly seed: EcosystemSeed;

  constructor(seed: EcosystemSeed) {
    this.id = seed.id;
    this.displayName = seed.displayName;
    this.seed = seed;
  }

  guide(): RankingProviderGuide {
    return {
      id: this.seed.id,
      displayName: this.seed.displayName,
      monogram: this.seed.monogram,
      accent: makeAccent(this.seed.colorHex),
      tier: this.seed.tier,
      wireProtocol: this.seed.wireProtocol,
      isLocal: Boolean(this.seed.isLocal),
      bestFor: this.seed.bestFor,
      billingHint: this.seed.billingHint,
      docsUrl: this.seed.docsUrl,
      aliases: this.seed.aliases,
      models: this.seed.models ?? [],
    };
  }
}

const ECOSYSTEM_SEEDS: EcosystemSeed[] = [
  // Subscription & Wire Variants of Flagship Labs
  {
    id: 'claude-subscription-directsdk-experimental',
    displayName: 'Claude Subscription',
    monogram: 'CS',
    colorHex: '#4ade80',
    tier: 'subscription_hub',
    wireProtocol: 'anthropic_messages',
    bestFor: 'Claude Max/Pro OAuth subscription-backed coding sessions',
    billingHint: 'Subscription',
    docsUrl: 'https://claude.ai/settings',
    aliases: ['claude-subscription', 'claude-max', 'claude-code'],
    models: [
      { id: 'claude-sonnet-5.5', label: 'Claude 5.5 Sonnet (Sub)', role: 'Subscription Shipper', summary: 'Subscription-backed Sonnet 5.5 coding loop.', contextWindowTokens: 1_000_000 },
    ],
  },
  {
    id: 'deepseek-anthropic',
    displayName: 'DeepSeek (Anthropic Wire)',
    monogram: 'DA',
    colorHex: '#38bdf8',
    tier: 'flagship',
    wireProtocol: 'anthropic_messages',
    bestFor: 'DeepSeek V4/Chat over Anthropic Messages wire compatibility',
    billingHint: 'Low-cost per-token',
    docsUrl: 'https://platform.deepseek.com/api_keys',
    aliases: ['deepseek-claude'],
  },
  // Alibaba Qwen & Model Studio Family (6)
  {
    id: 'qwen',
    displayName: 'Alibaba Qwen (DashScope)',
    monogram: 'QW',
    colorHex: '#6366f1',
    tier: 'flagship',
    wireProtocol: 'open_ai_chat',
    bestFor: 'Frontier Qwen 3.8 coding, multilingual repos & high context value',
    billingHint: 'Pay-per-token',
    docsUrl: 'https://bailian.console.aliyun.com',
    aliases: ['dashscope', 'alibaba', 'aliyun', 'tongyi'],
    models: [
      { id: 'qwen3.8-max-prime', label: 'Qwen 3.8 Max Prime', role: 'Flagship Coding', summary: 'Top-tier Qwen 3.8 coding and multi-file specialist.', aliases: ['qwen3.8-max'], contextWindowTokens: 262_144 },
      { id: 'qwen3.8-flash', label: 'Qwen 3.8 Flash', role: 'Fast & Light', summary: 'Low-latency high-throughput Qwen coding assistant.', contextWindowTokens: 262_144 },
    ],
  },
  { id: 'qwen-anthropic', displayName: 'Qwen (Anthropic Wire)', monogram: 'QA', colorHex: '#818cf8', tier: 'flagship', wireProtocol: 'anthropic_messages', bestFor: 'Qwen 3.8 models routed via Anthropic Messages wire format', billingHint: 'Pay-per-token', docsUrl: 'https://bailian.console.aliyun.com', aliases: ['dashscope-anthropic'] },
  { id: 'modelstudio-token-plan', displayName: 'Alibaba Cloud Model Studio', monogram: 'MS', colorHex: '#4f46e5', tier: 'subscription_hub', wireProtocol: 'open_ai_chat', bestFor: 'Model Studio subscription token plan for Qwen 3.8 Max', billingHint: 'Subscription', docsUrl: 'https://modelstudio.console.alibabacloud.com/', aliases: ['modelstudio', 'alibaba-token-plan', 'dashscope-token-plan'] },
  { id: 'modelstudio-token-plan-anthropic', displayName: 'Model Studio (Token Plan, Anthropic)', monogram: 'MA', colorHex: '#4338ca', tier: 'subscription_hub', wireProtocol: 'anthropic_messages', bestFor: 'Model Studio token plan over Anthropic Messages wire', billingHint: 'Subscription', docsUrl: 'https://modelstudio.console.alibabacloud.com/', aliases: ['alibaba-token-plan-anthropic'] },
  { id: 'modelstudio-coding-plan', displayName: 'Model Studio (Coding Plan)', monogram: 'MC', colorHex: '#7c3aed', tier: 'subscription_hub', wireProtocol: 'open_ai_chat', bestFor: 'Dedicated Alibaba Model Studio coding subscription tier', billingHint: 'Subscription', docsUrl: 'https://modelstudio.console.alibabacloud.com/', aliases: ['alibaba-coding-plan', 'dashscope-coding-plan'] },
  { id: 'modelstudio-coding-plan-anthropic', displayName: 'Model Studio (Coding Plan, Anthropic)', monogram: 'MK', colorHex: '#6d28d9', tier: 'subscription_hub', wireProtocol: 'anthropic_messages', bestFor: 'Model Studio coding subscription over Anthropic Messages wire', billingHint: 'Subscription', docsUrl: 'https://modelstudio.console.alibabacloud.com/', aliases: ['alibaba-coding-plan-anthropic'] },
  // Frontier Labs (15)
  {
    id: 'moonshot',
    displayName: 'Moonshot Kimi',
    monogram: 'KM',
    colorHex: '#0ea5e9',
    tier: 'flagship',
    wireProtocol: 'open_ai_chat',
    bestFor: 'Long-context Kimi K3.1 Pro & K2.7 Code agentic sessions',
    billingHint: 'Pay-per-token',
    docsUrl: 'https://platform.moonshot.ai',
    aliases: ['kimi', 'moonshotai'],
    models: [
      { id: 'kimi-k3.1-pro', label: 'Kimi K3.1 Pro', role: 'Flagship', summary: 'Long-context Moonshot Kimi frontier model.', contextWindowTokens: 256_000 },
      { id: 'kimi-k2.7-code', label: 'Kimi K2.7 Code', role: 'Code Specialist', summary: 'Dedicated Kimi coding specialist.', contextWindowTokens: 256_000 },
    ],
  },
  { id: 'kimi-code', displayName: 'Kimi Code (Anthropic Wire)', monogram: 'KC', colorHex: '#0284c7', tier: 'flagship', wireProtocol: 'anthropic_messages', bestFor: 'Kimi coding models over Anthropic Messages transport', billingHint: 'Pay-per-token', docsUrl: 'https://www.kimi.com/coding/docs/en/', aliases: ['kimi-coding', 'kimi-for-coding'] },
  {
    id: 'zai',
    displayName: 'Z.ai GLM',
    monogram: 'ZA',
    colorHex: '#2563eb',
    tier: 'flagship',
    wireProtocol: 'open_ai_chat',
    bestFor: 'GLM-5 reasoning & high-speed tool calling',
    billingHint: 'Pay-per-token',
    docsUrl: 'https://z.ai/manage-apikey/apikey-list',
    aliases: ['z-ai', 'zhipu', 'glm', 'bigmodel'],
    models: [{ id: 'glm-5.1', label: 'GLM-5.1', role: 'Flagship', summary: 'Z.ai GLM-5.1 reasoning model.', contextWindowTokens: 128_000 }],
  },
  { id: 'zai-anthropic', displayName: 'Z.ai GLM (Anthropic Wire)', monogram: 'ZB', colorHex: '#1d4ed8', tier: 'flagship', wireProtocol: 'anthropic_messages', bestFor: 'GLM-5 models over Anthropic Messages wire', billingHint: 'Pay-per-token', docsUrl: 'https://z.ai/manage-apikey/apikey-list', aliases: ['zhipu-anthropic', 'glm-anthropic'] },
  {
    id: 'minimax',
    displayName: 'MiniMax',
    monogram: 'MM',
    colorHex: '#f43f5e',
    tier: 'flagship',
    wireProtocol: 'open_ai_chat',
    bestFor: 'MiniMax M2.5 long-context agent execution',
    billingHint: 'Pay-per-token',
    docsUrl: 'https://platform.minimax.io',
    aliases: ['minimax-io'],
    models: [{ id: 'minimax-m2.5', label: 'MiniMax M2.5', role: 'Flagship', summary: 'Long-context MiniMax M2.5 coding engine.', contextWindowTokens: 204_800 }],
  },
  { id: 'minimax-anthropic', displayName: 'MiniMax (Anthropic Wire)', monogram: 'MA', colorHex: '#e11d48', tier: 'flagship', wireProtocol: 'anthropic_messages', bestFor: 'MiniMax M2.5 via Anthropic Messages wire', billingHint: 'Pay-per-token', docsUrl: 'https://platform.minimax.io', aliases: ['minimax-claude'] },
  { id: 'cohere', displayName: 'Cohere', monogram: 'CO', colorHex: '#10b981', tier: 'flagship', wireProtocol: 'open_ai_chat', bestFor: 'Enterprise RAG, grounded search & Command A coding', billingHint: 'Pay-per-token', docsUrl: 'https://dashboard.cohere.com/api-keys', aliases: ['cohere-ai'], models: [{ id: 'command-a-03-2025', label: 'Command A', role: 'Enterprise', summary: 'Cohere Command A enterprise coding model.', contextWindowTokens: 256_000 }] },
  { id: 'perplexity', displayName: 'Perplexity Sonar', monogram: 'PX', colorHex: '#06b6d4', tier: 'flagship', wireProtocol: 'open_ai_chat', bestFor: 'Live web-grounded technical research & Sonar Reasoning', billingHint: 'Pay-per-token', docsUrl: 'https://www.perplexity.ai/settings/api', aliases: ['pplx', 'sonar'], models: [{ id: 'sonar-reasoning-pro', label: 'Sonar Reasoning Pro', role: 'Web-Grounded', summary: 'Web-grounded technical synthesis.', contextWindowTokens: 128_000 }] },
  { id: 'meta', displayName: 'Meta Model API', monogram: 'MT', colorHex: '#3b82f6', tier: 'flagship', wireProtocol: 'open_ai_chat', bestFor: 'Direct Meta Llama & Muse Spark open-weights endpoints', billingHint: 'Pay-per-token', docsUrl: 'https://llama.developer.meta.com', aliases: ['llama-api', 'meta-llama'], models: [{ id: 'muse-spark-open', label: 'Muse Spark Open', role: 'Open Frontier', summary: 'Direct Meta open-weights endpoint.', contextWindowTokens: 128_000 }] },
  { id: 'nous', displayName: 'Nous Research', monogram: 'NR', colorHex: '#a855f7', tier: 'flagship', wireProtocol: 'open_ai_chat', bestFor: 'Hermes 4 open reasoning & structured function calling', billingHint: 'Pay-per-token', docsUrl: 'https://portal.nousresearch.com', aliases: ['nousresearch', 'hermes'], models: [{ id: 'hermes-4-405b', label: 'Hermes 4 405B', role: 'Flagship Open', summary: 'Hermes 4 open reasoning model.', contextWindowTokens: 131_072 }] },
  { id: 'xiaomi-mimo', displayName: 'Xiaomi MiMo', monogram: 'XM', colorHex: '#fb923c', tier: 'flagship', wireProtocol: 'open_ai_chat', bestFor: 'Fast MiMo V2 reasoning & compact code synthesis', billingHint: 'Pay-per-token', docsUrl: 'https://platform.xiaomimimo.com', aliases: ['mimo', 'xiaomi'], models: [{ id: 'mimo-v2-flash', label: 'MiMo V2 Flash', role: 'Fast', summary: 'Compact fast Xiaomi MiMo reasoning.', contextWindowTokens: 128_000 }] },
  { id: 'arcee', displayName: 'Arcee AI', monogram: 'AR', colorHex: '#64748b', tier: 'flagship', wireProtocol: 'open_ai_chat', bestFor: 'Specialized small & domain-adapted enterprise models', billingHint: 'Pay-per-token', docsUrl: 'https://conductor.arcee.ai', aliases: ['arcee-ai'] },
  { id: 'stepfun', displayName: 'StepFun', monogram: 'SF', colorHex: '#22d3ee', tier: 'flagship', wireProtocol: 'open_ai_chat', bestFor: 'Multimodal & long-context Step models', billingHint: 'Pay-per-token', docsUrl: 'https://platform.stepfun.com', aliases: ['step'] },
  { id: 'sakana', displayName: 'Sakana AI (Fugu)', monogram: 'SK', colorHex: '#f87171', tier: 'flagship', wireProtocol: 'open_ai_chat', bestFor: 'Evolutionary model merges & multilingual engineering', billingHint: 'Pay-per-token', docsUrl: 'https://sakana.ai', aliases: ['sakana-ai', 'fugu'] },
  { id: 'longcat', displayName: 'Meituan LongCat', monogram: 'LC', colorHex: '#facc15', tier: 'flagship', wireProtocol: 'open_ai_chat', bestFor: 'High-throughput LongCat coding & reasoning', billingHint: 'Pay-per-token', docsUrl: 'https://longcat.chat', aliases: ['meituan', 'meituan-longcat'] },
  // Coding Gateways (4)
  { id: 'codewhale', displayName: 'Codewhale', monogram: 'CW', colorHex: '#0ea5e9', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Codewhale multi-dialect sovereign coding router', billingHint: 'Pay-per-token', docsUrl: 'https://codewhale.net', aliases: ['codewhale-api', 'cw-api', 'codewhale-cloud'] },
  { id: 'opencode', displayName: 'OpenCode Zen', monogram: 'OZ', colorHex: '#2dd4bf', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'OpenCode Zen curated frontier coding endpoints', billingHint: 'Pay-per-token', docsUrl: 'https://opencode.ai/zen', aliases: ['opencode-zen', 'zen'] },
  { id: 'opencode-go', displayName: 'OpenCode Go', monogram: 'OG', colorHex: '#14b8a6', tier: 'subscription_hub', wireProtocol: 'open_ai_chat', bestFor: 'OpenCode Go flat-rate coding subscription transport', billingHint: 'Subscription', docsUrl: 'https://opencode.ai/auth', aliases: ['opencodego'] },
  { id: 'cline-pass', displayName: 'Cline Pass', monogram: 'CP', colorHex: '#60a5fa', tier: 'subscription_hub', wireProtocol: 'open_ai_chat', bestFor: 'Cline Pass unified coding subscription credits', billingHint: 'Subscription', docsUrl: 'https://app.cline.bot', aliases: ['cline', 'clinepass'] },
  // Cloud & Open-Weights Hubs (20)
  { id: 'orcarouter', displayName: 'OrcaRouter', monogram: 'OC', colorHex: '#7c3aed', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Multi-model router with fast DeepSeek & Claude failover', billingHint: 'Pay-per-token', docsUrl: 'https://www.orcarouter.ai', aliases: ['orca-router'] },
  { id: 'nvidia-nim', displayName: 'NVIDIA NIM', monogram: 'NV', colorHex: '#76b900', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Nemotron & TensorRT-LLM accelerated enterprise inference', billingHint: 'Pay-per-token', docsUrl: 'https://build.nvidia.com', aliases: ['nvidia', 'nim'] },
  { id: 'deepinfra', displayName: 'DeepInfra', monogram: 'DI', colorHex: '#38bdf8', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Cost-effective serverless open-weights GPU inference', billingHint: 'Pay-per-token', docsUrl: 'https://deepinfra.com/dash/api_keys', aliases: ['deep-infra'] },
  { id: 'atlascloud', displayName: 'AtlasCloud', monogram: 'AC', colorHex: '#0284c7', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Managed multi-model inference & GPU cloud', billingHint: 'Pay-per-token', docsUrl: 'https://www.atlascloud.ai', aliases: ['atlas-cloud'] },
  { id: 'siliconflow', displayName: 'SiliconFlow', monogram: 'SL', colorHex: '#818cf8', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Global high-throughput open-weights inference hub', billingHint: 'Pay-per-token', docsUrl: 'https://cloud.siliconflow.com', aliases: ['silicon-flow'] },
  { id: 'siliconflow-CN', displayName: 'SiliconFlow (CN)', monogram: 'SC', colorHex: '#6366f1', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Mainland China low-latency SiliconFlow inference hub', billingHint: 'Pay-per-token', docsUrl: 'https://cloud.siliconflow.cn', aliases: ['siliconflow-cn'] },
  { id: 'baseten', displayName: 'Baseten', monogram: 'BT', colorHex: '#10b981', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Dedicated production model deployments & autoscaling', billingHint: 'Pay-per-token', docsUrl: 'https://app.baseten.co', aliases: ['baseten-ai'] },
  { id: 'novita', displayName: 'Novita AI', monogram: 'NO', colorHex: '#a855f7', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Serverless open-weights coding & multimodal endpoints', billingHint: 'Pay-per-token', docsUrl: 'https://novita.ai', aliases: ['novita-ai'] },
  { id: 'huggingface', displayName: 'Hugging Face Router', monogram: 'HF', colorHex: '#f59e0b', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Unified routing across Hugging Face Inference Providers', billingHint: 'Pay-per-token', docsUrl: 'https://huggingface.co/settings/tokens', aliases: ['hf', 'hugging-face'] },
  { id: 'modelscope', displayName: 'ModelScope', monogram: 'MP', colorHex: '#6366f1', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Open-weights inference hub hosted on ModelScope', billingHint: 'Pay-per-token', docsUrl: 'https://modelscope.cn', aliases: ['model-scope'] },
  { id: 'volcengine', displayName: 'Volcengine Ark', monogram: 'VE', colorHex: '#2563eb', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'ByteDance Volcengine Ark enterprise LLM platform', billingHint: 'Pay-per-token', docsUrl: 'https://console.volcengine.com/ark', aliases: ['ark', 'doubao'] },
  { id: 'wanjie-ark', displayName: 'Wanjie Ark', monogram: 'WA', colorHex: '#0ea5e9', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Wanjie Ark managed multi-model gateway', billingHint: 'Pay-per-token', docsUrl: 'https://console.volcengine.com/ark', aliases: ['wanjie'] },
  { id: 'qianfan', displayName: 'Baidu Qianfan', monogram: 'QF', colorHex: '#3b82f6', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Baidu ERNIE & multi-model enterprise cloud', billingHint: 'Pay-per-token', docsUrl: 'https://console.bce.baidu.com/qianfan', aliases: ['baidu', 'ernie'] },
  { id: 'openmodel', displayName: 'OpenModel', monogram: 'OM', colorHex: '#14b8a6', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'OpenModel multi-provider API aggregator', billingHint: 'Pay-per-token', docsUrl: 'https://openmodel.ai', aliases: ['open-model'] },
  { id: 'telecomjs', displayName: 'TelecomJS TokenHub', monogram: 'TJ', colorHex: '#06b6d4', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'TelecomJS TokenHub regional AI inference router', billingHint: 'Pay-per-token', docsUrl: 'https://tokenhub.telecomjs.com', aliases: ['tokenhub'] },
  { id: 'edenai', displayName: 'Eden AI', monogram: 'EA', colorHex: '#ec4899', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Multi-provider workflow & fallback aggregator', billingHint: 'Pay-per-token', docsUrl: 'https://app.edenai.run', aliases: ['eden-ai'] },
  { id: 'zenmux', displayName: 'ZenMux', monogram: 'ZM', colorHex: '#8b5cf6', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'ZenMux intelligent multi-lab routing multiplexer', billingHint: 'Pay-per-token', docsUrl: 'https://zenmux.ai', aliases: ['zen-mux'] },
  { id: 'csdn', displayName: 'CSDN Starmap', monogram: 'CD', colorHex: '#ef4444', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'CSDN Starmap developer model gateway', billingHint: 'Pay-per-token', docsUrl: 'https://ai.csdn.net', aliases: ['starmap', 'csdn-starmap'] },
  { id: 'concentrate', displayName: 'Concentrate AI', monogram: 'CN', colorHex: '#f97316', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Concentrate AI multi-model routing gateway', billingHint: 'Pay-per-token', docsUrl: 'https://concentrate.ai', aliases: ['concentrate-ai'] },
  { id: 'ollama-cloud', displayName: 'Ollama Cloud', monogram: 'OH', colorHex: '#10b981', tier: 'fast_router', wireProtocol: 'open_ai_chat', bestFor: 'Hosted Ollama Cloud endpoints for large open-weights models', billingHint: 'Pay-per-token', docsUrl: 'https://ollama.com', aliases: ['ollama_cloud'] },
  // Local Runtimes (4)
  { id: 'vllm', displayName: 'vLLM (Local)', monogram: 'VL', colorHex: '#2dd4bf', tier: 'local_custom', wireProtocol: 'local_open_ai', isLocal: true, bestFor: 'High-throughput local PagedAttention GPU server ($0.00)', billingHint: 'Free local ($0.00)', docsUrl: 'https://docs.vllm.ai', aliases: ['vllm-local'] },
  { id: 'sglang', displayName: 'SGLang (Local)', monogram: 'SG', colorHex: '#22c55e', tier: 'local_custom', wireProtocol: 'local_open_ai', isLocal: true, bestFor: 'RadixAttention prefix-cached local GPU serving ($0.00)', billingHint: 'Free local ($0.00)', docsUrl: 'https://docs.sglang.ai', aliases: ['sglang-local'] },
  { id: 'lmstudio', displayName: 'LM Studio (Local)', monogram: 'LM', colorHex: '#4ade80', tier: 'local_custom', wireProtocol: 'local_open_ai', isLocal: true, bestFor: 'Desktop GGUF/MLX local workstation inference ($0.00)', billingHint: 'Free local ($0.00)', docsUrl: 'https://lmstudio.ai', aliases: ['lm-studio', 'mlx', 'llama.cpp'] },
  { id: 'apple-playground', displayName: 'On-Device Playground', monogram: 'AP', colorHex: '#a3e635', tier: 'local_custom', wireProtocol: 'local_open_ai', isLocal: true, bestFor: 'Native macOS Apple Intelligence Foundation Models ($0.00)', billingHint: 'Free on-device', docsUrl: 'https://developer.apple.com/documentation/foundationmodels', aliases: ['apple', 'apple-foundation', 'foundation-models'] },
];

export function createEcosystemRankingModules(): RankingProviderModule[] {
  return ECOSYSTEM_SEEDS.map((seed) => new EcosystemRankingModule(seed));
}
