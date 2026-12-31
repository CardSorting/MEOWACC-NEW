// [LAYER: UI]
//! Shared pure formatting, browser storage, and external-store subscription helpers.

export function formatCompactTokenCount(
  value: number,
  options?: { millionDecimals?: number; thousandDecimals?: number; plainZero?: boolean },
): string {
  const mDec = options?.millionDecimals ?? 2;
  const kDec = options?.thousandDecimals ?? 1;
  if (!Number.isFinite(value) || value <= 0) {
    return options?.plainZero === false ? String(value) : '0';
  }
  if (value >= 1_000_000_000) return `${(value / 1_000_000_000).toFixed(2)}B`;
  if (value >= 1_000_000) return `${(value / 1_000_000).toFixed(mDec)}M`;
  if (value >= 1_000) return `${(value / 1_000).toFixed(kDec)}K`;
  return Math.round(value).toLocaleString();
}

export function formatShortIsoDate(iso: string | null, emptyLabel = 'No expiry'): string {
  if (!iso) return emptyLabel;
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toISOString().slice(0, 10);
}

export function formatUtcTimestampShort(
  ms: number | null | undefined,
  includeSeconds = false,
): string {
  if (!ms) return '—';
  const d = new Date(ms);
  if (Number.isNaN(d.getTime())) return '—';
  return `${d.toISOString().replace('T', ' ').slice(0, includeSeconds ? 19 : 16)} UTC`;
}

export function writeBrowserJsonStorage(
  kind: 'local' | 'session',
  key: string,
  payload: unknown,
): void {
  if (typeof window === 'undefined') return;
  try {
    const store = kind === 'local' ? window.localStorage : window.sessionStorage;
    store.setItem(key, JSON.stringify(payload));
  } catch {
    // Ignore browser storage quota or privacy-mode errors
  }
}

export function subscribeListenerSet(
  listeners: Set<() => void>,
  listener: () => void,
): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function lookupWithFallback<T>(
  table: Map<string, T>,
  key: string,
  fallbackKey: string,
): T {
  return table.get(key) ?? table.get(fallbackKey)!;
}
