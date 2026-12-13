// [LAYER: UI]
'use client';

import { useCallback, useEffect, useState } from 'react';
import {
  AccountSettings,
  AuthSessionState,
  CreateWorkspacePayload,
  DEFAULT_ACCOUNT_SETTINGS,
  IssuedScopedTokenResponse,
  IssueTokenPayload,
  LoginPayload,
  ScopedTokenSummary,
  SessionSummary,
  SETTINGS_STORAGE_KEY,
  SignupPayload,
} from './types';

export const AUTH_SESSION_EVENT = 'meowacc:auth-changed';

export function notifyAuthSessionChanged(): void {
  if (typeof window === 'undefined') return;
  window.dispatchEvent(new Event(AUTH_SESSION_EVENT));
}

let inFlightSessionSnapshot: Promise<Partial<AuthSessionState> | null> | null = null;

/**
 * Deduplicates simultaneous `/api/auth/session` probes (e.g. StudioHeader + page client mounting together).
 */
export async function fetchAuthSessionSnapshot(): Promise<Partial<AuthSessionState> | null> {
  if (inFlightSessionSnapshot) {
    return inFlightSessionSnapshot;
  }
  const pending = (async () => {
    try {
      const resp = await fetch('/api/auth/session', {
        credentials: 'include',
        cache: 'no-store',
        headers: { Accept: 'application/json' },
      });
      const ct = resp.headers.get('content-type') || '';
      if (!resp.ok || !ct.includes('application/json')) {
        return null;
      }
      return (await resp.json()) as Partial<AuthSessionState>;
    } catch {
      return null;
    }
  })().finally(() => {
    inFlightSessionSnapshot = null;
  });
  inFlightSessionSnapshot = pending;
  return pending;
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
  mode: 'loading' | 'live' | 'offline';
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
  const [mode, setMode] = useState<'loading' | 'live' | 'offline'>('loading');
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
    try {
      const [sessResp, tokResp] = await Promise.all([
        fetch('/api/auth/sessions', { credentials: 'include' }),
        fetch('/api/auth/tokens', { credentials: 'include' }),
      ]);
      if (sessResp.ok) {
        const d = (await sessResp.json()) as { sessions?: SessionSummary[] };
        setSessions(d.sessions ?? []);
      }
      if (tokResp.ok) {
        const d = (await tokResp.json()) as { tokens?: ScopedTokenSummary[] };
        setTokens(d.tokens ?? []);
      }
    } catch {
      // ignore transient network errors
    }
  }, []);

  const refresh = useCallback(async () => {
    const data = await fetchAuthSessionSnapshot();
    if (!data) {
      setMode('offline');
      setSession(EMPTY_SESSION);
      setSessions([]);
      setTokens([]);
      return;
    }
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
        tier_subscribed: data.tier_subscribed,
        subscription_status: data.subscription_status,
        onboarding_completed: data.onboarding_completed,
        onboarding_stage: data.onboarding_stage,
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
  }, [autoFetchSecurityLists, fetchSecurityListsLive]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const onAuthChanged = () => {
      void refresh();
    };
    window.addEventListener(AUTH_SESSION_EVENT, onAuthChanged);
    return () => {
      window.removeEventListener(AUTH_SESSION_EVENT, onAuthChanged);
    };
  }, [refresh]);

  const signup = useCallback(
    async (payload: SignupPayload): Promise<{ ok: boolean; initialDeskKey?: string }> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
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
          tier_subscribed?: boolean;
          subscription_status?: string;
          onboarding_completed?: boolean;
          onboarding_stage?: AuthSessionState['onboarding_stage'];
        };
        if (data.account) {
          setMode('live');
          syncAccountSettingsToLocal(data.account.settings);
          setSession({
            authenticated: true,
            account: data.account,
            active_org_id: data.active_org?.org_id ?? data.account.active_org_id,
            role: data.role ?? data.account.role,
            permissions: data.permissions ?? [],
            workspaces: data.workspaces ?? [],
            session_id: data.session_id ?? null,
            tier_subscribed: data.tier_subscribed,
            subscription_status: data.subscription_status,
            onboarding_completed: data.onboarding_completed,
            onboarding_stage: data.onboarding_stage,
          });
        }
        setNotice('Account created and signed in with an HttpOnly session cookie.');
        notifyAuthSessionChanged();
        return { ok: true, initialDeskKey: data.initial_org_desk_key };
      } catch {
        setError('Network error while creating account.');
        return { ok: false };
      } finally {
        setBusy(false);
      }
    },
    [],
  );

  const login = useCallback(
    async (payload: LoginPayload): Promise<boolean> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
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
        notifyAuthSessionChanged();
        setNotice('Signed in securely.');
        return true;
      } catch {
        setError('Network error while signing in.');
        return false;
      } finally {
        setBusy(false);
      }
    },
    [refresh],
  );

  const logout = useCallback(async () => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await fetch('/api/auth/logout', { method: 'POST', credentials: 'include' }).catch(() => undefined);
      setSession(EMPTY_SESSION);
      setSessions([]);
      setTokens([]);
      notifyAuthSessionChanged();
      setNotice('Signed out and session cookie cleared.');
    } finally {
      setBusy(false);
    }
  }, []);

  const createWorkspace = useCallback(
    async (payload: CreateWorkspacePayload): Promise<{ ok: boolean; deskKey?: string }> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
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
        notifyAuthSessionChanged();
        setNotice(`Workspace "${payload.name.trim()}" provisioned.`);
        return { ok: true, deskKey: data.desk_key };
      } catch {
        setError('Network error while creating workspace.');
        return { ok: false };
      } finally {
        setBusy(false);
      }
    },
    [refresh],
  );

  const switchWorkspace = useCallback(
    async (orgId: string): Promise<boolean> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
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
        notifyAuthSessionChanged();
        setNotice('Active workspace updated across all dashboards.');
        return true;
      } catch {
        setError('Network error while switching workspace.');
        return false;
      } finally {
        setBusy(false);
      }
    },
    [refresh],
  );

  const updateProfile = useCallback(
    async (displayName: string): Promise<boolean> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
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
        notifyAuthSessionChanged();
        setNotice('Profile updated.');
        return true;
      } catch {
        setError('Network error while updating profile.');
        return false;
      } finally {
        setBusy(false);
      }
    },
    [refresh],
  );

  const updateSettings = useCallback(
    async (patch: Partial<AccountSettings>): Promise<boolean> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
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
    [session],
  );

  const changePassword = useCallback(
    async (currentPassword: string, newPassword: string): Promise<boolean> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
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
    [autoFetchSecurityLists, fetchSecurityListsLive],
  );

  const revokeSession = useCallback(
    async (sessionId: string): Promise<boolean> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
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
    [fetchSecurityListsLive],
  );

  const issueToken = useCallback(
    async (payload: IssueTokenPayload): Promise<IssuedScopedTokenResponse | null> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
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
    [fetchSecurityListsLive],
  );

  const revokeToken = useCallback(
    async (tokenId: string): Promise<boolean> => {
      setBusy(true);
      setError(null);
      setNotice(null);
      try {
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
    [fetchSecurityListsLive],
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
