// [LAYER: UI]
'use client';

import { useMemo } from 'react';
import Link from 'next/link';
import type { MarketHarnessSummary } from '../../rankings/marketTypes';
import { rankingHarnessFactory } from '../../rankings/harnesses';
import { formatCompactTokens, formatLatencyMs } from '../../rankings/tokenomics';

interface HarnessSliceRow {
  harnessId: string;
  displayName: string;
  monogram: string;
  colorHex: string;
  category: string;
  viaProviders: string[];
  rawTokens: number;
  turns: number;
  shipRate: number;
  cacheRate: number;
  p50Ms: number;
  sharePct: number;
}

/**
 * Reverse Harness Attribution Plate:
 * - On `/models/[slug]`: shows which coding harnesses are driving tokens to this model (and via which provider rails).
 * - On `/providers/[id]`: shows which coding harnesses are routing traffic through this provider exchange + compatible Factory harnesses.
 */
export function HarnessAttributionStrip({
  mode,
  targetId,
  targetLabel,
  harnesses,
}: {
  mode: 'model' | 'provider';
  targetId: string;
  targetLabel: string;
  harnesses: MarketHarnessSummary[];
}) {
  const rows = useMemo<HarnessSliceRow[]>(() => {
    const rawList: Array<Omit<HarnessSliceRow, 'sharePct'>> = [];

    for (const h of harnesses) {
      if (!h.observed_live) continue;

      if (mode === 'model') {
        const matches = (h.provider_model_matrix ?? []).filter(
          (pm) => pm.model_slug === targetId,
        );
        if (matches.length === 0) continue;
        const rawTokens = matches.reduce((s, m) => s + m.raw_token_volume, 0);
        const turns = matches.reduce((s, m) => s + m.turns, 0);
        const completed = matches.reduce((s, m) => s + m.completed_turns, 0);
        const wDenom = Math.max(1, turns);
        const cacheRate =
          matches.reduce((s, m) => s + m.avg_kv_cache_hit_rate * m.turns, 0) / wDenom;
        const p50Ms = Math.round(
          matches.reduce((s, m) => s + m.median_p50_ms * m.turns, 0) / wDenom,
        );
        rawList.push({
          harnessId: h.id,
          displayName: h.display_name,
          monogram: h.monogram,
          colorHex: h.color_hex,
          category: h.category,
          viaProviders: Array.from(new Set(matches.map((m) => m.provider_display_name))),
          rawTokens,
          turns,
          shipRate: turns > 0 ? completed / turns : 0,
          cacheRate,
          p50Ms,
        });
      } else {
        const match = (h.provider_breakdown ?? []).find((p) => p.provider === targetId);
        if (!match) continue;
        const modelsUsed = (h.provider_model_matrix ?? [])
          .filter((pm) => pm.provider === targetId)
          .slice(0, 3)
          .map((pm) => pm.model_display_name);
        rawList.push({
          harnessId: h.id,
          displayName: h.display_name,
          monogram: h.monogram,
          colorHex: h.color_hex,
          category: h.category,
          viaProviders: modelsUsed,
          rawTokens: match.raw_token_volume,
          turns: match.turns,
          shipRate: match.verified_ship_rate,
          cacheRate: match.avg_kv_cache_hit_rate,
          p50Ms: match.median_p50_ms,
        });
      }
    }

    const totalTokens = rawList.reduce((s, r) => s + r.rawTokens, 0);
    return rawList
      .sort((a, b) => b.rawTokens - a.rawTokens)
      .map((r) => ({
        ...r,
        sharePct: totalTokens > 0 ? (r.rawTokens / totalTokens) * 100 : 0,
      }));
  }, [harnesses, mode, targetId]);

  const compatibleHarnesses = useMemo(() => {
    if (mode !== 'provider') return [];
    return rankingHarnessFactory
      .catalogGuides()
      .filter((h) => h.nativeProviders.includes(targetId));
  }, [mode, targetId]);

  return (
    <section
      className="cmc-plate"
      aria-label={
        mode === 'model'
          ? `Coding harnesses driving ${targetLabel}`
          : `Coding harnesses routing through ${targetLabel}`
      }
    >
      <div className="cmc-plate__head">
        <div>
          <h2 className="cmc-plate__title">
            {mode === 'model'
              ? `Coding Harnesses Driving ${targetLabel}`
              : `Coding Harnesses Routing Through ${targetLabel}`}
          </h2>
          <p className="cmc-story-sub">
            {mode === 'model'
              ? `Live token attribution by agent harness across MEOWACC and external MCP-synced harnesses.`
              : `Observed coding agents sending traffic to ${targetLabel}, plus compatible Factory harnesses ready to sync via /mcp.`}
          </p>
        </div>
        <Link
          href="/harnesses#mcp-sync"
          className="cmc-plate__badge cmc-plate__badge--neutral cmc-plate__badge-link"
        >
          Sync Your Harness (MCP) →
        </Link>
      </div>

      {rows.length > 0 ? (
        <>
          {/* Proportional multi-harness share bar */}
          <div className="cmc-turn-anatomy__bar" style={{ height: 12 }}>
            {rows.map((r) => (
              <span
                key={r.harnessId}
                style={{
                  width: `${Math.max(4, r.sharePct)}%`,
                  background: r.colorHex,
                }}
                title={`${r.displayName}: ${r.sharePct.toFixed(1)}% (${formatCompactTokens(r.rawTokens)} tok)`}
              />
            ))}
          </div>

          <div className="cmc-harness-pair-list" style={{ marginTop: 4 }}>
            {rows.map((r) => (
              <div key={r.harnessId} className="cmc-harness-pair-row">
                <div className="cmc-harness-pair-row__left">
                  <span
                    className="cmc-monogram cmc-monogram--sm"
                    style={{ background: r.colorHex }}
                  >
                    {r.monogram}
                  </span>
                  <div>
                    <Link
                      href={`/harnesses/${r.harnessId}`}
                      className="cmc-asset__name cmc-asset__name-link"
                      style={{ fontSize: '0.84rem' }}
                    >
                      {r.displayName}
                    </Link>
                    <div className="cmc-cell-sub">
                      {r.category} ·{' '}
                      {mode === 'model'
                        ? `via ${r.viaProviders.join(', ')}`
                        : r.viaProviders.length > 0
                          ? `models: ${r.viaProviders.join(', ')}`
                          : `${r.turns} turns`}
                    </div>
                  </div>
                </div>
                <div className="cmc-harness-pair-row__right">
                  <strong>
                    {formatCompactTokens(r.rawTokens)} tok ({r.sharePct.toFixed(1)}%)
                  </strong>
                  <small>
                    {r.turns} turns · {(r.shipRate * 100).toFixed(0)}% ship ·{' '}
                    {Math.round(r.cacheRate * 100)}% cache
                    {r.p50Ms > 0 ? ` · ${formatLatencyMs(r.p50Ms)}` : ''}
                  </small>
                </div>
              </div>
            ))}
          </div>
        </>
      ) : (
        <p className="cmc-story-sub">
          No external or native harness turns observed for {targetLabel} in this window yet. Connect
          your harness via <code>https://meowacc.com/mcp</code> to attribute live volume here.
        </p>
      )}

      {mode === 'provider' && compatibleHarnesses.length > 0 && (
        <div
          style={{
            marginTop: 8,
            paddingTop: 10,
            borderTop: '1px solid rgba(169, 185, 255, 0.14)',
          }}
        >
          <div className="cmc-cell-sub" style={{ marginBottom: 7 }}>
            Native Compatible Harnesses ({compatibleHarnesses.length}):
          </div>
          <div className="cmc-catalog-chips">
            {compatibleHarnesses.map((h) => (
              <Link key={h.id} href={`/harnesses/${h.id}`} className="cmc-catalog-chip">
                <span
                  className="cmc-mcp-dot"
                  style={{ background: h.colorHex }}
                  aria-hidden="true"
                />
                <span>{h.displayName}</span>
              </Link>
            ))}
          </div>
        </div>
      )}
    </section>
  );
}
