// [LAYER: UI]
'use client';

import { useMemo, useState } from 'react';
import type { CanonicalModelAsset } from '../../rankings/marketTypes';
import {
  formatCompactTokens,
  formatLatencyMs,
  formatUsdPrice,
} from '../../rankings/tokenomics';

type ConverterBasis = 'turns' | 'ships' | 'engineers';

const PRESETS: Record<ConverterBasis, Array<{ label: string; value: number }>> = {
  turns: [
    { label: '40t (1d)', value: 40 },
    { label: '200t (1w)', value: 200 },
    { label: '1,000t', value: 1000 },
  ],
  ships: [
    { label: '25 ships', value: 25 },
    { label: '100 ships', value: 100 },
    { label: '500 ships', value: 500 },
  ],
  engineers: [
    { label: '1 eng/mo', value: 1 },
    { label: '5 eng/mo', value: 5 },
    { label: '20 eng/mo', value: 20 },
  ],
};

export function TokenomicsConverter({ asset }: { asset: CanonicalModelAsset }) {
  const [basis, setBasis] = useState<ConverterBasis>('turns');
  const [amount, setAmount] = useState<number>(40);

  const safeAmount = Number.isFinite(amount) && amount > 0 ? Math.min(amount, 1_000_000) : 1;

  const projections = useMemo(() => {
    const venues = asset.venues.length > 0 ? asset.venues : [];
    return venues.map((v) => {
      const shipRate = Math.min(1, Math.max(0, v.verified_ship_rate));
      const unachievableShips = basis === 'ships' && shipRate <= 0;
      const turnsNeeded = unachievableShips
        ? null
        : basis === 'turns'
          ? safeAmount
          : basis === 'ships'
            ? Math.ceil(safeAmount / shipRate)
            : safeAmount * 800; // 40 turns/day * 20 workdays/month
      const expectedShips = turnsNeeded != null ? Math.round(turnsNeeded * shipRate) : 0;
      const avgTokPerTurn = v.turns > 0 ? v.raw_token_volume / v.turns : 0;
      const avgCachedPerTurn = v.turns > 0 ? v.cached_prompt_tokens / v.turns : 0;
      const totalTokens = turnsNeeded != null ? Math.round(turnsNeeded * avgTokPerTurn) : 0;
      const cachedTokens = turnsNeeded != null ? Math.round(turnsNeeded * avgCachedPerTurn) : 0;
      const waitMinutes = turnsNeeded != null ? (turnsNeeded * v.p50_ms) / 60_000 : null;
      const linesPerShip =
        v.completed_turns > 0 && v.verified_lines_changed > 0
          ? v.verified_lines_changed / v.completed_turns
          : asset.completed_turns > 0 && asset.verified_lines_changed > 0
            ? asset.verified_lines_changed / asset.completed_turns
            : 0;
      const projectedLines = linesPerShip > 0 ? Math.round(expectedShips * linesPerShip) : 0;

      let costLabel = unachievableShips ? 'N/A (0% ship)' : 'Unpriced';
      let numericUsd: number | null = null;
      if (!unachievableShips && turnsNeeded != null) {
        if (v.is_local || v.billing_mode === 'local_no_bill') {
          costLabel = '$0.00 (Local)';
          numericUsd = 0;
        } else if (v.billing_mode === 'subscription' && v.unit_ship_cost_usd == null) {
          costLabel = 'Included in Sub Seat';
        } else if (v.cost_per_run_usd != null && v.cost_per_run_usd > 0) {
          numericUsd = v.cost_per_run_usd * turnsNeeded;
          costLabel =
            numericUsd < 1
              ? `$${numericUsd.toFixed(3)}`
              : `$${numericUsd.toLocaleString('en-US', {
                  minimumFractionDigits: 2,
                  maximumFractionDigits: 2,
                })}`;
        } else if (v.unit_ship_cost_usd != null && v.unit_ship_cost_usd > 0) {
          numericUsd = v.unit_ship_cost_usd * expectedShips;
          costLabel =
            numericUsd < 1
              ? `$${numericUsd.toFixed(3)}`
              : `$${numericUsd.toLocaleString('en-US', {
                  minimumFractionDigits: 2,
                  maximumFractionDigits: 2,
                })}`;
        }
      }

      return {
        venue: v,
        unachievableShips,
        turnsNeeded,
        expectedShips,
        projectedLines,
        totalTokens,
        cachedTokens,
        waitMinutes,
        costLabel,
        numericUsd,
      };
    });
  }, [asset.completed_turns, asset.venues, asset.verified_lines_changed, basis, safeAmount]);

  return (
    <section className="cmc-plate" aria-label={`${asset.display_name} Tokenomics Converter`}>
      <div className="cmc-plate__head">
        <h2 className="cmc-plate__title">Run-Cost Converter</h2>
        <div className="cmc-mini-tabs" role="tablist" aria-label="Converter unit">
          {(
            [
              ['turns', 'Turns'],
              ['ships', 'Ships'],
              ['engineers', 'Team/mo'],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={basis === id}
              className={basis === id ? 'is-active' : ''}
              onClick={() => {
                setBasis(id);
                setAmount(PRESETS[id][0].value);
              }}
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      <div className="cmc-converter__input-row">
        <label htmlFor="cmc-converter-qty" className="cmc-converter__label">
          {basis === 'turns'
            ? 'Coding Turns'
            : basis === 'ships'
              ? 'Target Verified Ships'
              : 'Engineers (800t/mo ea)'}
        </label>
        <input
          id="cmc-converter-qty"
          type="number"
          min={1}
          max={1000000}
          value={amount}
          onChange={(e) => setAmount(Math.max(1, Number(e.target.value) || 1))}
          className="cmc-converter__input"
        />
      </div>

      <div className="cmc-converter__presets">
        {PRESETS[basis].map((p) => (
          <button
            key={p.label}
            type="button"
            className={`cmc-converter__preset ${amount === p.value ? 'is-active' : ''}`}
            onClick={() => setAmount(p.value)}
          >
            {p.label}
          </button>
        ))}
      </div>

      <div className="cmc-converter__rows">
        {projections.map((row) => (
          <div key={row.venue.key} className="cmc-converter__row">
            <div className="cmc-converter__venue">
              <span
                className="cmc-monogram cmc-monogram--sm"
                style={{ background: row.venue.provider_color }}
              >
                {row.venue.provider_monogram}
              </span>
              <div>
                <div className="cmc-converter__vname">{row.venue.provider_display_name}</div>
                <div className="cmc-converter__vmeta">
                  {row.unachievableShips ? (
                    '0% observed ship rate — target ships not achievable'
                  ) : (
                    <>
                      {row.expectedShips.toLocaleString()} ships
                      {row.projectedLines > 0
                        ? ` · ~${formatCompactTokens(row.projectedLines)} lines`
                        : ''}{' '}
                      · {formatCompactTokens(row.totalTokens)} tok
                      {row.cachedTokens > 0
                        ? ` (${Math.round((row.cachedTokens / Math.max(1, row.totalTokens)) * 100)}% cached)`
                        : ''}
                    </>
                  )}
                </div>
              </div>
            </div>
            <div className="cmc-converter__output">
              <strong>{row.costLabel}</strong>
              <span>
                {row.waitMinutes == null
                  ? '—'
                  : row.waitMinutes >= 60
                    ? `${(row.waitMinutes / 60).toFixed(1)}h wait`
                    : `${row.waitMinutes.toFixed(1)}m wait`}{' '}
                · {formatLatencyMs(row.venue.p50_ms)}
              </span>
            </div>
          </div>
        ))}
      </div>

      <div className="cmc-plate__foot" style={{ marginTop: 4 }}>
        <span>
          Observed basis <strong>{asset.turns.toLocaleString()} turns</strong>
        </span>
        <span>
          Unit price{' '}
          <strong>
            {asset.best_unit_ship_cost_usd != null && asset.best_unit_ship_cost_usd > 0
              ? formatUsdPrice(asset.best_unit_ship_cost_usd, 'metered')
              : asset.billing_badge}
          </strong>
        </span>
      </div>
    </section>
  );
}
