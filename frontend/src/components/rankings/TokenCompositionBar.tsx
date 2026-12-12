// [LAYER: UI]
'use client';

export function formatTokenCount(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return '0';
  if (n >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(2)}B`;
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return Math.round(n).toLocaleString();
}

interface TokenCompositionBarProps {
  promptTokens: number;
  cachedPromptTokens: number;
  completionTokens: number;
  reasoningTokens?: number;
  turns?: number;
  tokensPerVerifiedShip?: number | null;
  exactMeteringRate?: number;
  compact?: boolean;
  tone?: 'dark' | 'light';
}

export function TokenCompositionBar({
  promptTokens,
  cachedPromptTokens,
  completionTokens,
  reasoningTokens = 0,
  turns = 0,
  tokensPerVerifiedShip = null,
  exactMeteringRate,
  compact = false,
  tone = 'dark',
}: TokenCompositionBarProps) {
  const safePrompt = Math.max(0, promptTokens);
  const safeCached = Math.min(Math.max(0, cachedPromptTokens), safePrompt);
  const freshPrompt = Math.max(0, safePrompt - safeCached);
  const safeComp = Math.max(0, completionTokens);
  const safeReas = Math.max(0, reasoningTokens);
  const total = safePrompt + safeComp;
  const barDenom = Math.max(freshPrompt + safeCached + safeComp + safeReas, 1);

  const cachedPct = (safeCached / barDenom) * 100;
  const freshPct = (freshPrompt / barDenom) * 100;
  const compPct = (safeComp / barDenom) * 100;
  const reasPct = (safeReas / barDenom) * 100;

  const cacheHitPct = safePrompt > 0 ? (safeCached / safePrompt) * 100 : 0;
  const inOutRatio = safeComp > 0 ? safePrompt / safeComp : 0;
  const avgPerTurn = turns > 0 ? total / turns : 0;

  const tooltip = [
    `Total: ${formatTokenCount(total)} tok`,
    `Cached input: ${formatTokenCount(safeCached)} (${cacheHitPct.toFixed(1)}% of prompt)`,
    `Fresh input: ${formatTokenCount(freshPrompt)}`,
    `Completion: ${formatTokenCount(safeComp)}`,
    safeReas > 0 ? `Reasoning: ${formatTokenCount(safeReas)}` : null,
    exactMeteringRate != null ? `Exact metering: ${Math.round(exactMeteringRate * 100)}%` : null,
  ]
    .filter(Boolean)
    .join(' · ');

  if (compact) {
    return (
      <div className={`tok-mix tok-mix--compact tok-mix--${tone}`} title={tooltip}>
        <div className="tok-mix__top">
          <code>{formatTokenCount(total)}</code>
          {avgPerTurn > 0 && <small>{formatTokenCount(avgPerTurn)}/t</small>}
        </div>
        <span className="tok-mix__bar" aria-label={tooltip}>
          {cachedPct > 0 && (
            <span className="tok-seg tok-seg--cached" style={{ width: `${cachedPct}%` }} />
          )}
          {freshPct > 0 && (
            <span className="tok-seg tok-seg--fresh" style={{ width: `${freshPct}%` }} />
          )}
          {compPct > 0 && (
            <span
              className="tok-seg tok-seg--out"
              style={{ width: `${Math.max(compPct, 2)}%` }}
            />
          )}
          {reasPct > 0 && (
            <span className="tok-seg tok-seg--reason" style={{ width: `${reasPct}%` }} />
          )}
        </span>
      </div>
    );
  }

  return (
    <div className={`tok-mix tok-mix--full tok-mix--${tone}`}>
      <div className="tok-mix__bar tok-mix__bar--lg" role="img" aria-label={tooltip}>
        {cachedPct > 0 && (
          <span
            className="tok-seg tok-seg--cached"
            style={{ width: `${cachedPct}%` }}
            title={`Cached Prompt Input: ${formatTokenCount(safeCached)} (${cachedPct.toFixed(1)}%)`}
          />
        )}
        {freshPct > 0 && (
          <span
            className="tok-seg tok-seg--fresh"
            style={{ width: `${freshPct}%` }}
            title={`Fresh Prompt Input: ${formatTokenCount(freshPrompt)} (${freshPct.toFixed(1)}%)`}
          />
        )}
        {compPct > 0 && (
          <span
            className="tok-seg tok-seg--out"
            style={{ width: `${Math.max(compPct, 1.5)}%` }}
            title={`Completion Output: ${formatTokenCount(safeComp)} (${compPct.toFixed(1)}%)`}
          />
        )}
        {reasPct > 0 && (
          <span
            className="tok-seg tok-seg--reason"
            style={{ width: `${Math.max(reasPct, 1)}%` }}
            title={`Reasoning Tokens: ${formatTokenCount(safeReas)}`}
          />
        )}
      </div>

      <div className="tok-mix__legend">
        <span className="tok-mix__item">
          <i className="tok-seg--cached" aria-hidden="true" />
          <span>Cached Input</span>
          <code>{formatTokenCount(safeCached)}</code>
          <small>({cacheHitPct.toFixed(1)}%)</small>
        </span>
        <span className="tok-mix__item">
          <i className="tok-seg--fresh" aria-hidden="true" />
          <span>Fresh Input</span>
          <code>{formatTokenCount(freshPrompt)}</code>
        </span>
        <span className="tok-mix__item">
          <i className="tok-seg--out" aria-hidden="true" />
          <span>Output</span>
          <code>{formatTokenCount(safeComp)}</code>
        </span>
        {safeReas > 0 && (
          <span className="tok-mix__item">
            <i className="tok-seg--reason" aria-hidden="true" />
            <span>Reasoning</span>
            <code>{formatTokenCount(safeReas)}</code>
          </span>
        )}
      </div>

      <dl className="tok-mix__stats">
        <div>
          <dt>Total Observed</dt>
          <dd>{formatTokenCount(total)}</dd>
        </div>
        <div>
          <dt>Avg / Turn</dt>
          <dd>{avgPerTurn > 0 ? formatTokenCount(avgPerTurn) : '—'}</dd>
        </div>
        <div>
          <dt>Input : Output</dt>
          <dd>{inOutRatio > 0 ? `${inOutRatio.toFixed(1)} : 1` : '—'}</dd>
        </div>
        <div>
          <dt>Tokens / Verified Ship</dt>
          <dd>{tokensPerVerifiedShip != null ? formatTokenCount(tokensPerVerifiedShip) : '—'}</dd>
        </div>
        {exactMeteringRate != null && (
          <div>
            <dt>Exact Usage Coverage</dt>
            <dd>{Math.round(exactMeteringRate * 100)}%</dd>
          </div>
        )}
      </dl>
    </div>
  );
}
