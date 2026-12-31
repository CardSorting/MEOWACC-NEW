// [LAYER: UI]
/**
 * CoinMarketCap-style AI Model Tokenomics formatting & filter contracts.
 */

export type ValuationMode = 'verified_cap' | 'raw_cap';

export type MarketCategoryFilter =
  | 'all'
  | 'watchlist'
  | 'flagship'
  | 'subscription_hub'
  | 'fast_router'
  | 'local_custom'
  | 'efficiency_leader'
  | 'spend_trap';

export type MarketSortKey =
  | 'rank'
  | 'name'
  | 'velocity'
  | 'ship_rate'
  | 'momentum'
  | 'verified_cap'
  | 'volume'
  | 'cache_supply'
  | 'latency';

export type MarketColumnKey =
  | 'velocity'
  | 'ship_rate'
  | 'momentum'
  | 'verified_cap'
  | 'volume'
  | 'cache_supply'
  | 'latency'
  | 'sparkline';

export const DEFAULT_VISIBLE_COLUMNS: Record<MarketColumnKey, boolean> = {
  velocity: true,
  ship_rate: true,
  momentum: true,
  verified_cap: true,
  volume: true,
  cache_supply: true,
  latency: true,
  sparkline: true,
};

export interface VelocitySentimentGauge {
  score: number;
  label:
    | 'Peak Velocity'
    | 'High Efficiency'
    | 'Balanced'
    | 'Cache Friction'
    | 'Token Thrashing';
  tone: 'emerald' | 'lime' | 'amber' | 'coral' | 'crimson';
  shipComponent: number;
  cacheComponent: number;
  speedComponent: number;
  hygieneComponent: number;
}

export function deriveModelTicker(provider: string, model: string): string {
  const lower = model.toLowerCase().trim();
  const isCodex = provider.toLowerCase().includes('codex') || lower.includes('codex');
  const versionMatch = lower.match(/(\d+(?:\.\d+)?)/);
  const compactVer = versionMatch ? versionMatch[1].replace('.', '').slice(0, 3) : '';
  const suffixParts: string[] = [];
  if (lower.includes('pro')) suffixParts.push('P');
  else if (lower.includes('luna')) suffixParts.push('L');
  else if (lower.includes('astra')) suffixParts.push('A');
  else if (lower.includes('terra')) suffixParts.push('T');
  else if (lower.includes('mini')) suffixParts.push('M');
  else if (lower.includes('flash')) suffixParts.push('F');
  const suffix = suffixParts.join('');

  const known: Array<[RegExp, string]> = [
    [/claude[-_ ]?opus/, 'CLD-O'],
    [/claude[-_ ]?sonnet/, 'CLD-S'],
    [/claude[-_ ]?haiku/, 'CLD-H'],
    [/gpt/, isCodex ? 'CDX' : 'GPT'],
    [/codex/, 'CDX'],
    [/^o(\d+)/, 'O'],
    [/gemini/, 'GEM'],
    [/deepseek/, 'DSK'],
    [/qwen/, 'QWN'],
    [/glm/, 'GLM'],
    [/grok/, 'GRK'],
    [/mistral|codestral|devstral/, 'MST'],
    [/llama/, 'LLM'],
    [/kimi/, 'KMI'],
    [/minimax/, 'MMX'],
  ];

  for (const [pattern, prefix] of known) {
    if (pattern.test(lower)) {
      if (prefix === 'O') {
        const m = lower.match(/^o(\d+)(?:[-_ ]?(mini|pro))?/);
        const tag = m?.[2] === 'mini' ? 'M' : m?.[2] === 'pro' ? 'P' : '';
        return `O${m?.[1] ?? '3'}${tag}`;
      }
      if (prefix === 'DSK') {
        const sub = lower.includes('r1') ? 'R1' : lower.includes('v3') ? 'V3' : compactVer || '1';
        return `DSK-${sub}`;
      }
      if (prefix.startsWith('CLD-')) {
        return `${prefix}${compactVer || '4'}`;
      }
      const code = `${compactVer}${suffix}`;
      return code ? `${prefix}-${code}` : prefix;
    }
  }

  const parts = lower
    .replace(/[^a-z0-9]+/g, ' ')
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (parts.length === 0) {
    return provider.slice(0, 4).toUpperCase() || 'MDL';
  }
  const head = parts[0].slice(0, 3).toUpperCase();
  const tail = parts.length > 1 ? parts[parts.length - 1].slice(0, 3).toUpperCase() : '';
  return tail && tail !== head ? `${head}-${tail}` : head;
}

export function formatCompactTokens(value: number): string {
  const n = Math.max(0, value);
  if (n >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(2)}B`;
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return Math.round(n).toLocaleString();
}

export function formatUsdPrice(usd: number | null, billingMode: string): string {
  if (billingMode === 'local_no_bill') return '$0.000';
  if (billingMode === 'subscription') return 'Seat';
  if (usd == null || !Number.isFinite(usd)) return '—';
  if (usd === 0) return '$0.000';
  if (usd < 0.001) return `$${usd.toFixed(5)}`;
  if (usd < 0.1) return `$${usd.toFixed(4)}`;
  if (usd < 10) return `$${usd.toFixed(3)}`;
  return `$${usd.toFixed(2)}`;
}

export function formatLatencyMs(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return '—';
  if (ms >= 1000) return `${(ms / 1000).toFixed(1)}s`;
  return `${Math.round(ms)}ms`;
}
