import { useMemo } from 'react';
import { create } from 'zustand';

import * as api from '@/api/client';
import { getServerUrl, loadServerUrl, setServerUrl as persistServerUrl } from '@/api/config';
import { queryClient } from '@/api/queryClient';
import type { AuthResult, User, UserSettings, WordCardType } from '@/api/types';
import { getDeviceName } from '@/auth/device';
import { StorageKeys, storageGetJson, storageSetJson } from '@/auth/storage';
import { clearTokens, getRefreshToken, loadTokens, onAuthLost, onUserUpdated, saveAuthResult } from '@/auth/tokens';
import { resetLocalData } from '@/db';
import { kv } from '@/utils/kv';

/**
 * Session store: auth status, the signed-in user (with server-side settings) and the server URL.
 *
 *   const status = useSession((s) => s.status);           // 'loading' | 'signedOut' | 'signedIn'
 *   const settings = useSettings();                       // UserSettings (defaults until loaded)
 *   await useSession.getState().login({ serverUrl, username, password });
 */

export type SessionStatus = 'loading' | 'signedOut' | 'signedIn';

export const DEFAULT_CARD_TYPES: readonly WordCardType[] = ['recognition', 'recall'];

export const DEFAULT_SETTINGS: UserSettings = {
  myLevel: null,
  voiceId: 3,
  dailyNewLimit: 20,
  furiganaDefault: true,
  defaultCardTypes: [...DEFAULT_CARD_TYPES],
  dailyNewGrammarLimit: 5,
  grammarUnderline: false,
};

export type LoginInput = { serverUrl: string; username: string; password: string };
export type RegisterInput = LoginInput & { inviteCode: string };

type SessionState = {
  status: SessionStatus;
  user: User | null;
  serverUrl: string | null;
  /** Set when the session ended because the refresh token was rejected (shown on the login screen). */
  sessionExpired: boolean;

  /** Loads the persisted session; called once by the root layout. */
  bootstrap(): Promise<void>;
  login(input: LoginInput): Promise<User>;
  register(input: RegisterInput): Promise<User>;
  /** Runs the registered before-logout hooks (e.g. pushing queued reviews), revokes the refresh token, clears the session. */
  logout(): Promise<void>;
  /** GET /me; keeps the cached user when offline. */
  refreshUser(): Promise<User | null>;
  /** Optimistic PATCH /me/settings; reverts and rethrows on failure. */
  updateSettings(patch: Partial<UserSettings>): Promise<UserSettings>;
  /** Replaces settings with the server's copy (used by /sync). */
  applyServerSettings(settings: UserSettings): void;
  setServerUrl(input: string): Promise<string>;
};

type BeforeLogoutHook = () => Promise<void>;
const beforeLogoutHooks = new Set<BeforeLogoutHook>();

/** Registers work to run before logout (errors are ignored). Returns an unregister function. */
export function registerBeforeLogout(hook: BeforeLogoutHook): () => void {
  beforeLogoutHooks.add(hook);
  return () => {
    beforeLogoutHooks.delete(hook);
  };
}

function persistUser(user: User | null): void {
  if (user) void storageSetJson(StorageKeys.user, user);
  else kv.remove(StorageKeys.user);
}

/** Clears the local database when a different account (or server) signs in on this device. */
async function claimLocalData(user: User): Promise<void> {
  const owner = `${getServerUrl() ?? ''}|${user.id}`;
  const previous = kv.get(StorageKeys.localDataOwner);
  if (previous === owner) return;
  try {
    await resetLocalData();
  } catch (e) {
    console.warn('[session] could not reset local data', e);
  }
  kv.set(StorageKeys.localDataOwner, owner);
}

let listenersInstalled = false;

export const useSession = create<SessionState>()((set, get) => {
  const onAuthenticated = async (result: AuthResult): Promise<User> => {
    await saveAuthResult(result);
    await claimLocalData(result.user);
    queryClient.clear();
    persistUser(result.user);
    set({ status: 'signedIn', user: result.user, sessionExpired: false });
    return result.user;
  };

  return {
    status: 'loading',
    user: null,
    serverUrl: getServerUrl(),
    sessionExpired: false,

    async bootstrap() {
      if (!listenersInstalled) {
        listenersInstalled = true;
        onAuthLost(() => {
          queryClient.clear();
          set({ status: 'signedOut', user: null, sessionExpired: true });
        });
        onUserUpdated((user) => {
          persistUser(user);
          if (get().status === 'signedIn') set({ user });
        });
      }
      const serverUrl = await loadServerUrl();
      let hasSession = false;
      try {
        hasSession = await loadTokens();
      } catch (e) {
        console.warn('[session] could not read tokens', e);
      }
      if (!hasSession || !serverUrl) {
        set({ status: 'signedOut', user: null, serverUrl });
        return;
      }
      const cached = await storageGetJson<User>(StorageKeys.user);
      set({ status: 'signedIn', user: cached, serverUrl });
      void get().refreshUser();
    },

    async login({ serverUrl, username, password }) {
      const url = await get().setServerUrl(serverUrl);
      set({ serverUrl: url });
      const result = await api.login({ username, password, deviceName: getDeviceName() });
      return onAuthenticated(result);
    },

    async register({ serverUrl, inviteCode, username, password }) {
      const url = await get().setServerUrl(serverUrl);
      set({ serverUrl: url });
      const result = await api.register({ inviteCode, username, password, deviceName: getDeviceName() });
      return onAuthenticated(result);
    },

    async logout() {
      for (const hook of beforeLogoutHooks) {
        try {
          await hook();
        } catch (e) {
          console.warn('[session] before-logout hook failed', e);
        }
      }
      const refreshToken = getRefreshToken();
      if (refreshToken) {
        try {
          await api.logout(refreshToken);
        } catch {
          // Offline or already revoked: the local session is cleared anyway.
        }
      }
      await clearTokens();
      queryClient.clear();
      set({ status: 'signedOut', user: null, sessionExpired: false });
    },

    async refreshUser() {
      try {
        const user = await api.getMe();
        persistUser(user);
        if (get().status === 'signedIn') set({ user });
        return user;
      } catch (e) {
        if (!api.isNetworkError(e)) console.warn('[session] GET /me failed', e);
        return get().user;
      }
    },

    async updateSettings(patch) {
      const before = get().user;
      if (before) {
        const optimistic: User = { ...before, settings: { ...before.settings, ...patch } };
        set({ user: optimistic });
      }
      try {
        const settings = await api.updateSettings(patch);
        get().applyServerSettings(settings);
        return settings;
      } catch (e) {
        if (before) set({ user: before });
        throw e;
      }
    },

    applyServerSettings(settings) {
      const user = get().user;
      if (!user) return;
      const next: User = { ...user, settings };
      persistUser(next);
      set({ user: next });
    },

    async setServerUrl(input) {
      const url = await persistServerUrl(input);
      set({ serverUrl: url });
      return url;
    },
  };
});

// ---------------------------------------------------------------------------------------------
// Selectors
// ---------------------------------------------------------------------------------------------

export function useUser(): User | null {
  return useSession((s) => s.user);
}

/** Current settings merged over defaults (defaults while the user is not loaded yet). Stable identity. */
export function useSettings(): UserSettings {
  const settings = useSession((s) => s.user?.settings);
  return useMemo(() => (settings ? { ...DEFAULT_SETTINGS, ...settings } : DEFAULT_SETTINGS), [settings]);
}

/** Non-hook accessor for settings (e.g. inside async code). */
export function getSettings(): UserSettings {
  const settings = useSession.getState().user?.settings;
  return settings ? { ...DEFAULT_SETTINGS, ...settings } : DEFAULT_SETTINGS;
}

export function useIsAdmin(): boolean {
  return useSession((s) => s.user?.role === 'admin');
}
