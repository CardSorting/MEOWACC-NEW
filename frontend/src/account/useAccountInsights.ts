// [LAYER: UI]
'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import type {
  AccountInsightsResponse,
  EnrichedErrorCodeDiagnostic,
  ErrorResolutionStatus,
} from './insightsTypes';

export interface UseAccountInsightsOptions {
  enabled: boolean;
  days: number;
  scope: 'personal' | 'workspace';
  activeOrgId: string | null;
}

export function useAccountInsights({
  enabled,
  days,
  scope,
  activeOrgId,
}: UseAccountInsightsOptions) {
  const [data, setData] = useState<AccountInsightsResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [mutating, setMutating] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const abortRef = useRef<AbortController | null>(null);

  const reload = useCallback(async () => {
    if (!enabled) {
      setData(null);
      setLoading(false);
      return;
    }
    abortRef.current?.abort();
    const controller = new AbortController();
    abortRef.current = controller;

    setLoading(true);
    setError(null);
    try {
      const qs = new URLSearchParams({
        days: String(days),
        scope,
        limit: '80',
      });
      const resp = await fetch(`/api/account/insights?${qs.toString()}`, {
        credentials: 'include',
        cache: 'no-store',
        signal: controller.signal,
      });
      if (resp.status === 401) {
        setData(null);
        setLoading(false);
        return;
      }
      if (!resp.ok) {
        const body = (await resp.json().catch(() => null)) as { message?: string } | null;
        throw new Error(body?.message ?? `Could not load usage insights (${resp.status})`);
      }
      const payload = (await resp.json()) as AccountInsightsResponse;
      if (!controller.signal.aborted) {
        setData(payload);
      }
    } catch (err) {
      if ((err as Error)?.name === 'AbortError') return;
      setError(err instanceof Error ? err.message : 'Unable to load usage insights.');
    } finally {
      if (!controller.signal.aborted) {
        setLoading(false);
      }
    }
  }, [enabled, days, scope, activeOrgId]);

  useEffect(() => {
    void reload();
    return () => {
      abortRef.current?.abort();
    };
  }, [reload]);

  const updateErrorStatus = useCallback(
    async (
      code: string,
      status: ErrorResolutionStatus,
      resolutionNote?: string,
    ): Promise<EnrichedErrorCodeDiagnostic | null> => {
      setMutating(true);
      setError(null);
      setNotice(null);
      try {
        const resp = await fetch(
          `/api/account/insights/errors/${encodeURIComponent(code)}`,
          {
            method: 'PATCH',
            credentials: 'include',
            headers: { 'content-type': 'application/json' },
            body: JSON.stringify({
              status,
              resolution_note: resolutionNote?.trim() || undefined,
            }),
          },
        );
        const body = (await resp.json().catch(() => null)) as {
          error_code?: EnrichedErrorCodeDiagnostic;
          message?: string;
        } | null;
        if (!resp.ok || !body?.error_code) {
          throw new Error(body?.message ?? `Failed to update ${code} (${resp.status})`);
        }
        const label =
          status === 'resolved'
            ? 'marked addressed'
            : status === 'acknowledged'
              ? 'acknowledged'
              : 'reopened';
        setNotice(`${code} ${label}.`);
        await reload();
        return body.error_code;
      } catch (err) {
        setError(err instanceof Error ? err.message : 'Could not update error status.');
        return null;
      } finally {
        setMutating(false);
      }
    },
    [reload],
  );

  const logVerificationSession = useCallback(async () => {
    setMutating(true);
    setError(null);
    setNotice(null);
    try {
      const now = Date.now();
      const sessionId = `sess-live-${now.toString(36).slice(-6)}`;
      const resp = await fetch('/api/account/insights/sessions/ingest', {
        method: 'POST',
        credentials: 'include',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          sessionId,
          harness: 'meowacc',
          provider: 'anthropic',
          model: 'claude-sonnet-4-5',
          timestampMs: now,
          sessionStartedAtMs: now - 14 * 60_000,
          sessionEndedAtMs: now,
          activeDurationMs: 14 * 60_000,
          llmWaitMs: 7 * 60_000,
          toolExecMs: 5 * 60_000,
          approvalWaitMs: 2 * 60_000,
          promptTokens: 64_000,
          cachedPromptTokens: 46_000,
          completionTokens: 2_800,
          reasoningTokens: 600,
          estimatedUsd: 0.14,
          linesAdded: 92,
          linesRemoved: 18,
          filesChangedCount: 3,
          ciGateRan: true,
          ciGatePassed: true,
          sessionStatus: 'completed',
        }),
      });
      const body = (await resp.json().catch(() => null)) as { message?: string } | null;
      if (!resp.ok) {
        throw new Error(body?.message ?? `Session test ingest failed (${resp.status})`);
      }
      setNotice(`Logged live verification session ${sessionId}. Your activity square is now active.`);
      await reload();
      return true;
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Could not log verification session.');
      return false;
    } finally {
      setMutating(false);
    }
  }, [reload]);

  return {
    data,
    loading,
    mutating,
    error,
    notice,
    reload,
    updateErrorStatus,
    logVerificationSession,
    clearMessages: () => {
      setError(null);
      setNotice(null);
    },
  };
}
