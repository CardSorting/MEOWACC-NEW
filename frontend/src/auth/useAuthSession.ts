// [LAYER: UI]
'use client';

import { useCallback, useEffect, useState } from 'react';
import {
  AccountSettings,
  AuthSessionState,
  CreateWorkspacePayload,
  DEFAULT_ACCOUNT_SETTINGS,
  DEMO_AUTH_STATE,
  IssuedScopedTokenResponse,
  IssueTokenPayload,
  LoginPayload,
  ScopedTokenSummary,
  SessionSummary,
  SETTINGS_STORAGE_KEY,
  SignupPayload,
} from './types';

const DEMO_STORAGE_KEY = 'meowacc.auth.preview.v1';

interface StoredPreview {
  session: AuthSessionState;
  sessions: SessionSummary[];
  tokens: ScopedTokenSummary[];
}

function readStoredPreview(): StoredPreview {
  if (typeof window === 'undefined') {
    return DEMO_AUTH_STATE;
  }
  try {
    const raw = window.sessionStorage.getItem(DEMO_STORAGE_KEY);
    if (!raw) return DEMO_AUTH_STATE;
    const parsed = JSON.parse(raw) as StoredPreview;
    if (parsed && parsed.session) return parsed;
  } catch {
    // ignore storage errors
  }
  return DEMO_AUTH_STATE;
}

function writeStoredPreview(data: StoredPreview) {
  if (typeof window === 'undefined') return;
  try {
    window.sessionStorage.setItem(DEMO_STORAGE_KEY, JSON.stringify(data));
  } catch {
    // ignore storage errors
  }
}

export function syncAccountSettingsToLocal(settings: AccountSettings) {
  if (typeof window === 'undefined') return;
  try {
    window.localStorage.setItem(SETTINGS_STORAGE_KEY, JSON.stringify(settings));
  } catch {
    // ignore storage errors
  }
}

export function readCachedAccountSettings(): AccountSettings {
  if (typeof window === 'undefined') return DEFAULT_ACCOUNT_SETTINGS;
  try {
    const raw = window.localStorage.getItem(SETTINGS_STORAGE_KEY);
    if (!raw) return DEFAULT_ACCOUNT_SETTINGS;
    return { ...DEFAULT_ACCOUNT_SETTINGS, ...(JSON.parse(raw) as Partial<AccountSettings>) };
  } catch {
    return DEFAULT_ACCOUNT_SETTINGS;
  }
}

async function parseErrorMessage(resp: Response, fallback: string): Promise<string> {
  try {
    const data = (await resp.json()) as { message?: string; error?: string };
    return data.message || data.error || fallback;
  } catch {
    return fallback;
  }
}

export interface UseAuthSessionResult {
  mode: 'loading' | 'live' | 'preview';
  session: AuthSessionState;
  sessions: SessionSummary[];
  tokens: ScopedTokenSummary[];
  busy: boolean;
  error: string | null;
  notice: string | null;
  clearMessages: () => void;
  refresh: () => Promise<void>;
  signup: (payload: SignupPayload) => Promise<{ ok: boolean; initialDeskKey?: string }>;
  login: (payload: LoginPayload) => Promise<boolean>;
  logout: () => Promise<void>;
  createWorkspace: (
    payload: CreateWorkspacePayload,
  ) => Promise<{ ok: boolean; deskKey?: string }>;
  switchWorkspace: (orgId: string) => Promise<boolean>;
  updateProfile: (displayName: string) => Promise<boolean>;
  updateSettings: (patch: Partial<AccountSettings>) => Promise<boolean>;
  changePassword: (currentPassword: string, newPassword: string) => Promise<boolean>;
  revokeSession: (sessionId: string) => Promise<boolean>;
  issueToken: (payload: IssueTokenPayload) => Promise<IssuedScopedTokenResponse | null>;
  revokeToken: (tokenId: string) => Promise<boolean>;
}

const EMPTY_SESSION: AuthSessionState = {
  authenticated: false,
  account: null,
  active_org_id: null,
  role: null,
  permissions: [],
  workspaces: [],
  session_id: null,
};

export function useAuthSession(opts?: { autoFetchSecurityLists?: boolean }): UseAuthSessionResult {
  const autoFetchSecurityLists = opts?.autoFetchSecurityLists ?? false;
  const [mode, setMode] = useState<'loading' | 'live' | 'preview'>('loading');
  const [session, setSession] = useState<AuthSessionState>(EMPTY_SESSION);
  const [sessions, setSessions] = useState<SessionSummary[]>([]);
  const [tokens, setTokens] = useState<ScopedTokenSummary[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const clearMessages = useCallback(() => {
    setError(null);
    setNotice(null);
  }, []);

  const fetchSecurityListsLive = useCallback(async () => {
    const [sResp, tResp] = await Promise.all([
      fetch('/api/auth/sessions', { credentials: 'include' }),
      fetch('/api/auth/tokens', { credentials: 'include' }),
    ]);
    if (sResp.ok) {
      const data = (await sResp.json()) as { sessions?: SessionSummary[] };
      setSessions(data.sessions ?? []);
    }
    if (tResp.ok) {
      const data = (await tResp.json()) as { tokens?: ScopedTokenSummary[] };
      setTokens(data.tokens ?? []);
    }
  }, []);

  const refresh = useCallback(async () => {
    try {
      const resp = await fetch('/api/auth/session', {
        credentials: 'include',
        headers: { Accept: 'application/json' },
      });
      const ct = resp.headers.get('content-type') || '';
      if (!resp.ok || !ct.includes('application/json')) {
        throw new Error('backend-unavailable');
      }
      const data = (await resp.json()) as Partial<AuthSessionState>;
      setMode('live');
      if (data.authenticated && data.account) {
        const next: AuthSessionState = {
          authenticated: true,
          account: data.account,
          active_org_id: data.active_org_id ?? data.account.active_org_id,
          role: data.role ?? data.account.role,
          permissions: data.permissions ?? [],
          workspaces: data.workspaces ?? [],
          session_id: data.session_id ?? null,
        };
        setSession(next);
        syncAccountSettingsToLocal(data.account.settings);
        if (autoFetchSecurityLists) {
          await fetchSecurityListsLive();
        }
      } else {
        setSession(EMPTY_SESSION);
        setSessions([]);
        setTokens([]);
      }
    } catch {
      const preview = readStoredPreview();
      setMode('preview');
      setSession(preview.session);
      setSessions(preview.sessions);
      setTokens(preview.tokens);
      if (preview.session.account) {
        syncAccountSettingsToLocal(preview.session.account.settings);
      }
    }
  }, [autoFetchSecurityLists, fetchSecurityListsLive]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const persistPreview = useCallback(
    (nextSession: AuthSessionState, nextSessions = sessions, nextTokens = tokens) => {
      setSession(nextSession);
      setSessions(nextSessions);
      setTokens(nextTokens);
      writeStoredPreview({
        session: nextSession,
        sessions: nextSessions,
        tokens: nextTokens,
      });
      if (nextSession.account) {
        syncAccountSettingsToLocal(nextSession.account.settings);
      }
    },
    [sessions, tokens],
  );

  const signup = useCallback(
    async (payload: SignupPayload): Promise<{ ok: boolean; initialDeskKey?: string }> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
        if (mode === 'preview') {
          const orgId = `org_${Math.random().toString(16).slice(2, 10)}`;
          const now = new Date().toISOString();
          const newAccount = {
            account_id: `usr_${Math.random().toString(16).slice(2, 12)}`,
            email: payload.email.trim().toLowerCase(),
            display_name: payload.display_name.trim(),
            role: 'owner' as const,
            active_org_id: orgId,
            org_ids: [orgId],
            settings: { ...DEFAULT_ACCOUNT_SETTINGS },
            created_at: now,
            last_login_at: now,
          };
          const ws = {
            org_id: orgId,
            name: payload.workspace_name?.trim() || `${newAccount.display_name} Workspace`,
            tier: payload.tier ?? 'studio',
            cost_center_code: payload.cost_center_code?.trim() || 'GL-6420-AI',
            seat_limit: payload.tier === 'solo' ? 1 : payload.tier === 'enterprise' ? 500 : 25,
            active: true,
          };
          const nextSession: AuthSessionState = {
            authenticated: true,
            account: newAccount,
            active_org_id: orgId,
            role: 'owner',
            permissions: DEMO_AUTH_STATE.session.permissions,
            workspaces: [ws],
            session_id: 'sess_preview_new',
          };
          persistPreview(nextSession, [
            {
              session_id: 'sess_preview_new',
              active_org_id: orgId,
              device_label: 'Web Signup (Static Preview)',
              created_at: now,
              expires_at: new Date(Date.now() + 7 * 86400 * 1000).toISOString(),
              revoked_at: null,
              is_current: true,
            },
          ], []);
          setNotice('Workspace provisioned in preview mode.');
          return { ok: true, initialDeskKey: 'meow_org_preview_local_only' };
        }

        const resp = await fetch('/api/auth/signup', {
          method: 'POST',
          credentials: 'include',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(payload),
        });
        if (!resp.ok) {
          setError(await parseErrorMessage(resp, 'Could not create account.'));
          return { ok: false };
        }
        const data = (await resp.json()) as {
          account: AuthSessionState['account'];
          active_org?: { org_id: string };
          role?: AuthSessionState['role'];
          permissions?: string[];
          workspaces?: AuthSessionState['workspaces'];
          session_id?: string;
          initial_org_desk_key?: string;
        };
        if (data.account) {
          syncAccountSettingsToLocal(data.account.settings);
          setSession({
            authenticated: true,
            account: data.account,
            active_org_id: data.active_org?.org_id ?? data.account.active_org_id,
            role: data.role ?? data.account.role,
            permissions: data.permissions ?? [],
            workspaces: data.workspaces ?? [],
            session_id: data.session_id ?? null,
          });
        }
        setNotice('Account created and signed in with an HttpOnly session cookie.');
        return { ok: true, initialDeskKey: data.initial_org_desk_key };
      } catch {
        setError('Network error while creating account.');
        return { ok: false };
      } finally {
        setBusy(false);
      }
    },
    [mode, persistPreview],
  );

  const login = useCallback(
    async (payload: LoginPayload): Promise<boolean> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
        if (mode === 'preview') {
          const preview = readStoredPreview();
          const email = payload.email.trim().toLowerCase();
          const nextAccount = {
            ...(preview.session.account ?? DEMO_AUTH_STATE.session.account!),
            email,
            last_login_at: new Date().toISOString(),
          };
          persistPreview({
            ...DEMO_AUTH_STATE.session,
            authenticated: true,
            account: nextAccount,
          });
          setNotice('Signed in to interactive preview workspace.');
          return true;
        }

        const resp = await fetch('/api/auth/login', {
          method: 'POST',
          credentials: 'include',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            email: payload.email,
            password: payload.password,
            device_label: payload.device_label || 'MEOW/ACC Web Session',
          }),
        });
        if (!resp.ok) {
          setError(await parseErrorMessage(resp, 'Invalid email or password.'));
          return false;
        }
        await refresh();
        setNotice('Signed in securely.');
        return true;
      } catch {
        setError('Network error while signing in.');
        return false;
      } finally {
        setBusy(false);
      }
    },
    [mode, persistPreview, refresh],
  );

  const logout = useCallback(async () => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      if (mode === 'live') {
        await fetch('/api/auth/logout', { method: 'POST', credentials: 'include' });
      } else {
        persistPreview(EMPTY_SESSION, [], []);
      }
      setSession(EMPTY_SESSION);
      setSessions([]);
      setTokens([]);
      setNotice('Signed out and session cookie cleared.');
    } finally {
      setBusy(false);
    }
  }, [mode, persistPreview]);

  const createWorkspace = useCallback(
    async (payload: CreateWorkspacePayload): Promise<{ ok: boolean; deskKey?: string }> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
        if (mode === 'preview' && session.account) {
          const orgId = `org_${Math.random().toString(16).slice(2, 10)}`;
          const nextWorkspaces = [
            ...session.workspaces.map((w) => ({ ...w, active: false })),
            {
              org_id: orgId,
              name: payload.name.trim(),
              tier: payload.tier,
              cost_center_code: payload.cost_center_code?.trim() || 'GL-6420-AI',
              seat_limit: payload.tier === 'solo' ? 1 : payload.tier === 'enterprise' ? 500 : 25,
              active: true,
            },
          ];
          const nextAccount = {
            ...session.account,
            active_org_id: orgId,
            org_ids: [...session.account.org_ids, orgId],
          };
          persistPreview({
            ...session,
            account: nextAccount,
            active_org_id: orgId,
            workspaces: nextWorkspaces,
          });
          setNotice(`Workspace "${payload.name.trim()}" created and activated.`);
          return { ok: true, deskKey: 'meow_org_preview_workspace_key' };
        }

        const resp = await fetch('/api/auth/workspaces', {
          method: 'POST',
          credentials: 'include',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(payload),
        });
        if (!resp.ok) {
          setError(await parseErrorMessage(resp, 'Could not create workspace.'));
          return { ok: false };
        }
        const data = (await resp.json()) as { desk_key?: string };
        await refresh();
        setNotice(`Workspace "${payload.name.trim()}" provisioned.`);
        return { ok: true, deskKey: data.desk_key };
      } catch {
        setError('Network error while creating workspace.');
        return { ok: false };
      } finally {
        setBusy(false);
      }
    },
    [mode, persistPreview, refresh, session],
  );

  const switchWorkspace = useCallback(
    async (orgId: string): Promise<boolean> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
        if (mode === 'preview' && session.account) {
          const nextWorkspaces = session.workspaces.map((w) => ({
            ...w,
            active: w.org_id === orgId,
          }));
          persistPreview({
            ...session,
            account: { ...session.account, active_org_id: orgId },
            active_org_id: orgId,
            workspaces: nextWorkspaces,
          });
          setNotice('Switched active workspace.');
          return true;
        }
        const resp = await fetch('/api/auth/switch-workspace', {
          method: 'POST',
          credentials: 'include',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ org_id: orgId }),
        });
        if (!resp.ok) {
          setError(await parseErrorMessage(resp, 'Could not switch workspace.'));
          return false;
        }
        await refresh();
        setNotice('Active workspace updated across all dashboards.');
        return true;
      } catch {
        setError('Network error while switching workspace.');
        return false;
      } finally {
        setBusy(false);
      }
    },
    [mode, persistPreview, refresh, session],
  );

  const updateProfile = useCallback(
    async (displayName: string): Promise<boolean> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
        if (mode === 'preview' && session.account) {
          persistPreview({
            ...session,
            account: { ...session.account, display_name: displayName.trim() },
          });
          setNotice('Profile saved.');
          return true;
        }
        const resp = await fetch('/api/auth/profile', {
          method: 'PATCH',
          credentials: 'include',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ display_name: displayName }),
        });
        if (!resp.ok) {
          setError(await parseErrorMessage(resp, 'Could not update profile.'));
          return false;
        }
        await refresh();
        setNotice('Profile updated.');
        return true;
      } catch {
        setError('Network error while updating profile.');
        return false;
      } finally {
        setBusy(false);
      }
    },
    [mode, persistPreview, refresh, session],
  );

  const updateSettings = useCallback(
    async (patch: Partial<AccountSettings>): Promise<boolean> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
        if (mode === 'preview' && session.account) {
          const merged = { ...session.account.settings, ...patch };
          persistPreview({
            ...session,
            account: { ...session.account, settings: merged },
          });
          setNotice('Settings saved and synced to dashboards.');
          return true;
        }
        const resp = await fetch('/api/auth/settings', {
          method: 'PATCH',
          credentials: 'include',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(patch),
        });
        if (!resp.ok) {
          setError(await parseErrorMessage(resp, 'Could not save settings.'));
          return false;
        }
        const updated = (await resp.json()) as AccountSettings;
        syncAccountSettingsToLocal(updated);
        if (session.account) {
          setSession({
            ...session,
            account: { ...session.account, settings: updated },
          });
        }
        setNotice('Settings saved and synced to Rankings and Operations.');
        return true;
      } catch {
        setError('Network error while saving settings.');
        return false;
      } finally {
        setBusy(false);
      }
    },
    [mode, persistPreview, session],
  );

  const changePassword = useCallback(
    async (currentPassword: string, newPassword: string): Promise<boolean> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
        if (mode === 'preview') {
          if (newPassword.length < 8) {
            setError('New password must be at least 8 characters.');
            return false;
          }
          const onlyCurrent = sessions.filter((s) => s.is_current);
          persistPreview(session, onlyCurrent, tokens);
          setNotice('Password rotated and other sessions revoked.');
          return true;
        }
        const resp = await fetch('/api/auth/change-password', {
          method: 'POST',
          credentials: 'include',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            current_password: currentPassword,
            new_password: newPassword,
          }),
        });
        if (!resp.ok) {
          setError(await parseErrorMessage(resp, 'Could not rotate password.'));
          return false;
        }
        if (autoFetchSecurityLists) {
          await fetchSecurityListsLive();
        }
        setNotice('Password rotated. All other active sessions have been revoked.');
        return true;
      } catch {
        setError('Network error while changing password.');
        return false;
      } finally {
        setBusy(false);
      }
    },
    [autoFetchSecurityLists, fetchSecurityListsLive, mode, persistPreview, session, sessions, tokens],
  );

  const revokeSession = useCallback(
    async (sessionId: string): Promise<boolean> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
        if (mode === 'preview') {
          const next = sessions.map((s) =>
            s.session_id === sessionId ? { ...s, revoked_at: new Date().toISOString() } : s,
          );
          persistPreview(session, next, tokens);
          setNotice('Session revoked.');
          return true;
        }
        const resp = await fetch('/api/auth/sessions/revoke', {
          method: 'POST',
          credentials: 'include',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ session_id: sessionId }),
        });
        if (!resp.ok) {
          setError(await parseErrorMessage(resp, 'Could not revoke session.'));
          return false;
        }
        await fetchSecurityListsLive();
        setNotice('Session revoked.');
        return true;
      } catch {
        setError('Network error while revoking session.');
        return false;
      } finally {
        setBusy(false);
      }
    },
    [fetchSecurityListsLive, mode, persistPreview, session, sessions, tokens],
  );

  const issueToken = useCallback(
    async (payload: IssueTokenPayload): Promise<IssuedScopedTokenResponse | null> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
        if (mode === 'preview') {
          const now = new Date().toISOString();
          const tokenId = `tok_${Math.random().toString(16).slice(2, 12)}`;
          const orgId = session.active_org_id || 'org_preview_studio';
          const expiresAt = payload.expires_in_days
            ? new Date(Date.now() + payload.expires_in_days * 86400 * 1000).toISOString()
            : null;
          const summary: ScopedTokenSummary = {
            token_id: tokenId,
            org_id: orgId,
            label: payload.label.trim(),
            role: session.role ?? 'owner',
            scopes: payload.scopes,
            created_at: now,
            expires_at: expiresAt,
            revoked_at: null,
          };
          persistPreview(session, sessions, [summary, ...tokens]);
          setNotice('Scoped token issued. Copy it now — it is only shown once.');
          return {
            ...summary,
            bearer_token: `meow_tok_preview_${Math.random().toString(36).slice(2, 18)}`,
          };
        }
        const resp = await fetch('/api/auth/tokens', {
          method: 'POST',
          credentials: 'include',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(payload),
        });
        if (!resp.ok) {
          setError(await parseErrorMessage(resp, 'Could not issue scoped token.'));
          return null;
        }
        const issued = (await resp.json()) as IssuedScopedTokenResponse;
        await fetchSecurityListsLive();
        setNotice('Scoped token issued. Copy it now — it is only shown once.');
        return issued;
      } catch {
        setError('Network error while issuing scoped token.');
        return null;
      } finally {
        setBusy(false);
      }
    },
    [fetchSecurityListsLive, mode, persistPreview, session, sessions, tokens],
  );

  const revokeToken = useCallback(
    async (tokenId: string): Promise<boolean> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
        if (mode === 'preview') {
          const next = tokens.map((t) =>
            t.token_id === tokenId ? { ...t, revoked_at: new Date().toISOString() } : t,
          );
          persistPreview(session, sessions, next);
          setNotice('Scoped API token revoked immediately.');
          return true;
        }
        const resp = await fetch('/api/auth/tokens/revoke', {
          method: 'POST',
          credentials: 'include',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ token_id: tokenId }),
        });
        if (!resp.ok) {
          setError(await parseErrorMessage(resp, 'Could not revoke token.'));
          return false;
        }
        await fetchSecurityListsLive();
        setNotice('Scoped API token revoked immediately.');
        return true;
      } catch {
        setError('Network error while revoking token.');
        return false;
      } finally {
        setBusy(false);
      }
    },
    [fetchSecurityListsLive, mode, persistPreview, session, sessions, tokens],
  );

  return {
    mode,
    session,
    sessions,
    tokens,
    busy,
    error,
    notice,
    clearMessages,
    refresh,
    signup,
    login,
    logout,
    createWorkspace,
    switchWorkspace,
    updateProfile,
    updateSettings,
    changePassword,
    revokeSession,
    issueToken,
    revokeToken,
  };
}
