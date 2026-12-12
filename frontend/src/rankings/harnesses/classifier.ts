// [LAYER: UI]
/**
 * 1:1 Factory-Driven TypeScript mirror of `src/domain/telemetry/harnesses/classifier.rs`.
 * Zero duplicated signature tables: compiles all extension IDs, client signatures,
 * env markers, and tool fingerprints directly from `RankingHarnessGuide[]`.
 */

import type { RankingHarnessGuide } from './types';

export type HarnessClassificationSource =
  | 'explicit_arg'
  | 'explicit_header'
  | 'extension_id'
  | 'mcp_client_info'
  | 'mcp_capabilities'
  | 'http_user_agent'
  | 'http_referer_origin'
  | 'env_marker'
  | 'runtime_tool_fingerprint'
  | 'fallback';

export interface HarnessClassificationPreview {
  harnessId: string;
  harnessVersion: string;
  source: HarnessClassificationSource;
  confidence: number;
  matchedSignal: string;
}

const GENERIC_TOKENS = new Set([
  '',
  'auto',
  'default',
  'unknown',
  'none',
  'mcp',
  'custom',
  'custom-mcp',
  'mcp-client',
  'mcp-sdk',
  'modelcontextprotocol',
  'agent',
  'ai-agent',
  'llm',
]);

export function extractSemverToken(raw: string): string {
  for (const part of raw.split(/[\s();]+/)) {
    const candidate = part.includes('/') ? part.split('/').pop() ?? '' : part;
    const trimmed = candidate.replace(/^v/i, '').trim();
    if (/^\d+\.\d+[0-9a-zA-Z.+-]{0,18}$/.test(trimmed)) {
      return trimmed;
    }
  }
  return '';
}

function guidesByPriority(guides: RankingHarnessGuide[]): RankingHarnessGuide[] {
  return [...guides].sort((a, b) => b.matchPriority - a.matchPriority);
}

function matchExtensionId(raw: string, sorted: RankingHarnessGuide[]): string | null {
  const lower = raw.trim().toLowerCase();
  if (!lower || GENERIC_TOKENS.has(lower)) return null;
  for (const g of sorted) {
    if (g.extensionIds.some((e) => lower === e.toLowerCase() || lower.includes(e.toLowerCase()))) {
      return g.id;
    }
  }
  return null;
}

function matchEnvMarker(raw: string, sorted: RankingHarnessGuide[]): string | null {
  const upper = raw.trim().toUpperCase();
  if (!upper) return null;
  for (const g of sorted) {
    if (g.envMarkers.some((m) => m === upper)) {
      return g.id;
    }
  }
  return null;
}

function matchFactorySignature(raw: string, sorted: RankingHarnessGuide[]): string | null {
  const lower = raw.trim().toLowerCase();
  if (!lower || GENERIC_TOKENS.has(lower)) return null;
  const extHit = matchExtensionId(lower, sorted);
  if (extHit) return extHit;
  for (const g of sorted) {
    if (g.id === 'custom-mcp') continue;
    if (g.id === lower || g.aliases.some((a) => a.toLowerCase() === lower)) {
      return g.id;
    }
  }
  for (const g of sorted) {
    if (g.id === 'custom-mcp') continue;
    if (g.clientSignatures.some((needle) => lower.includes(needle.toLowerCase()))) {
      return g.id;
    }
  }
  return null;
}

function matchTools(tools: string[], sorted: RankingHarnessGuide[]): { id: string; signal: string; conf: number } | null {
  if (tools.length === 0) return null;
  let best: { id: string; count: number; prio: number; matched: string[] } | null = null;
  for (const g of sorted) {
    if (g.toolFingerprints.length === 0) continue;
    const matched = g.toolFingerprints.filter((sig) =>
      tools.some((t) => t.trim().toLowerCase() === sig.toLowerCase()),
    );
    if (matched.length >= 2) {
      if (!best || matched.length > best.count || (matched.length === best.count && g.matchPriority > best.prio)) {
        best = { id: g.id, count: matched.length, prio: g.matchPriority, matched };
      }
    }
  }
  if (!best) return null;
  return {
    id: best.id,
    signal: `tools:${best.matched.join(',')}`,
    conf: best.count >= 3 ? 0.84 : 0.76,
  };
}

export function classifyHarnessClientPreview(input: {
  guides: RankingHarnessGuide[];
  explicitHeader?: string;
  clientSignal?: string;
  toolsCsv?: string;
}): HarnessClassificationPreview {
  const sorted = guidesByPriority(input.guides);
  const signal = (input.clientSignal ?? '').trim();
  const header = (input.explicitHeader ?? '').trim();
  const tools = (input.toolsCsv ?? '')
    .split(',')
    .map((t) => t.trim())
    .filter(Boolean);

  if (signal) {
    const version = extractSemverToken(signal);
    const extId = matchExtensionId(signal, sorted);
    if (extId) {
      return {
        harnessId: extId,
        harnessVersion: version,
        source: 'extension_id',
        confidence: 0.96,
        matchedSignal: `extension_id:${signal}`,
      };
    }
    const envHit = matchEnvMarker(signal, sorted);
    if (envHit) {
      return {
        harnessId: envHit,
        harnessVersion: '',
        source: 'env_marker',
        confidence: 0.84,
        matchedSignal: `env:${signal.toUpperCase()}`,
      };
    }
    const matched = matchFactorySignature(signal, sorted);
    const isUa = signal.includes('/');
    if (matched) {
      return {
        harnessId: matched,
        harnessVersion: version,
        source: isUa ? 'http_user_agent' : 'mcp_client_info',
        confidence: isUa ? 0.88 : 0.95,
        matchedSignal: `${isUa ? 'ua' : 'clientInfo'}:${signal}`,
      };
    }
    const slug = signal
      .toLowerCase()
      .replace(/\/.*$/, '')
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '');
    if (slug && !GENERIC_TOKENS.has(slug)) {
      return {
        harnessId: slug.slice(0, 48),
        harnessVersion: version,
        source: 'mcp_client_info',
        confidence: 0.9,
        matchedSignal: `clientInfo.custom:${signal}`,
      };
    }
  }

  const toolHit = matchTools(tools, sorted);
  if (toolHit) {
    return {
      harnessId: toolHit.id,
      harnessVersion: '',
      source: 'runtime_tool_fingerprint',
      confidence: toolHit.conf,
      matchedSignal: toolHit.signal,
    };
  }

  if (header && !GENERIC_TOKENS.has(header.toLowerCase())) {
    return {
      harnessId: matchFactorySignature(header, sorted) ?? header.toLowerCase(),
      harnessVersion: '',
      source: 'explicit_header',
      confidence: 0.98,
      matchedSignal: `header:${header}`,
    };
  }

  return {
    harnessId: 'custom-mcp',
    harnessVersion: '',
    source: 'fallback',
    confidence: 0.3,
    matchedSignal: 'fallback:custom-mcp',
  };
}
