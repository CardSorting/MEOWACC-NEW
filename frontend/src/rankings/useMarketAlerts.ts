// [LAYER: UI]
'use client';

import { useCallback, useEffect, useMemo, useState } from 'react';
import type { CanonicalModelAsset } from './marketTypes';

export type AlertRuleKind = 'ship_below' | 'p50_above' | 'cache_below' | 'velocity_above';

export interface MarketAlertRule {
  id: string;
  slug: string;
  displayName: string;
  kind: AlertRuleKind;
  threshold: number;
  createdAtMs: number;
}

export interface EvaluatedAlert extends MarketAlertRule {
  triggered: boolean;
  currentValue: number | null;
  summary: string;
}

const STORAGE_KEY = 'meowacc.market.alerts.v1';

function readStoredAlerts(): MarketAlertRule[] {
  if (typeof window === 'undefined') return [];
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? (parsed as MarketAlertRule[]) : [];
  } catch {
    return [];
  }
}

export function describeAlertRule(kind: AlertRuleKind, threshold: number): string {
  switch (kind) {
    case 'ship_below':
      return `Verified Ship % < ${threshold}%`;
    case 'p50_above':
      return `Median Latency p50 > ${(threshold / 1000).toFixed(1)}s`;
    case 'cache_below':
      return `KV-Cache Reuse < ${threshold}%`;
    case 'velocity_above':
      return `Velocity Score ≥ ${threshold}`;
  }
}

export function useMarketAlerts(assets: CanonicalModelAsset[]) {
  const [rules, setRules] = useState<MarketAlertRule[]>([]);

  useEffect(() => {
    setRules(readStoredAlerts());
  }, []);

  const persist = useCallback((next: MarketAlertRule[]) => {
    setRules(next);
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    } catch {
      // Ignore storage quota errors
    }
  }, []);

  const addAlert = useCallback(
    (slug: string, displayName: string, kind: AlertRuleKind, threshold: number) => {
      const rule: MarketAlertRule = {
        id: `${slug}:${kind}:${threshold}:${Date.now()}`,
        slug,
        displayName,
        kind,
        threshold,
        createdAtMs: Date.now(),
      };
      persist([rule, ...rules].slice(0, 32));
    },
    [rules, persist],
  );

  const removeAlert = useCallback(
    (id: string) => {
      persist(rules.filter((r) => r.id !== id));
    },
    [rules, persist],
  );

  const evaluated = useMemo<EvaluatedAlert[]>(() => {
    const bySlug = new Map(assets.map((a) => [a.slug, a]));
    return rules.map((r) => {
      const asset = bySlug.get(r.slug);
      if (!asset) {
        return {
          ...r,
          triggered: false,
          currentValue: null,
          summary: `${describeAlertRule(r.kind, r.threshold)} (awaiting turns)`,
        };
      }
      let currentValue = 0;
      let triggered = false;
      switch (r.kind) {
        case 'ship_below':
          currentValue = asset.verified_ship_rate * 100;
          triggered = currentValue < r.threshold;
          break;
        case 'p50_above':
          currentValue = asset.p50_ms;
          triggered = currentValue > r.threshold;
          break;
        case 'cache_below':
          currentValue = asset.kv_cache_hit_rate * 100;
          triggered = currentValue < r.threshold;
          break;
        case 'velocity_above':
          currentValue = asset.zenith_velocity_score;
          triggered = currentValue >= r.threshold;
          break;
      }
      return {
        ...r,
        triggered,
        currentValue,
        summary: describeAlertRule(r.kind, r.threshold),
      };
    });
  }, [rules, assets]);

  return {
    rules,
    evaluated,
    triggeredCount: evaluated.filter((e) => e.triggered).length,
    addAlert,
    removeAlert,
  };
}
