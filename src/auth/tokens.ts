import { ApiError } from '@/api/errors';
import { httpRequest } from '@/api/http';
import type { AuthResult, User } from '@/api/types';
import { StorageKeys, storageDelete, storageGet, storageSet, storageSetJson } from '@/auth/storage';

/**
 * Access/refresh token manager.
 * - Access token: JWT (15 min), kept in memory and persisted.
 * - Refresh token: opaque, rotated on every refresh, persisted in secure storage.
 * - `refreshAccessToken()` is single-flight: concurrent callers share one /auth/refresh request,
 *   which matters because the refresh token rotates.
 */

type TokenState = {
  accessToken: string | null;
  accessTokenExpiresAt: number | null;
  refreshToken: string | null;
};

const state: TokenState = { accessToken: null, accessTokenExpiresAt: null, refreshToken: null };

/** Refresh this long before expiry to avoid sending a token that expires in flight. */
const EXPIRY_MARGIN_MS = 30_000;

type AuthLostListener = () => void;
type UserListener = (user: User) => void;
const authLostListeners = new Set<AuthLostListener>();
const userListeners = new Set<UserListener>();

let refreshPromise: Promise<string> | null = null;

export async function loadTokens(): Promise<boolean> {
  const [access, expires, refresh] = await Promise.all([
    storageGet(StorageKeys.accessToken),
    storageGet(StorageKeys.accessTokenExpiresAt),
    storageGet(StorageKeys.refreshToken),
  ]);
  state.accessToken = access;
  state.accessTokenExpiresAt = expires ? Date.parse(expires) : null;
  state.refreshToken = refresh;
  return refresh != null;
}

export function hasSession(): boolean {
  return state.refreshToken != null;
}

export function getRefreshToken(): string | null {
  return state.refreshToken;
}

/** Persists tokens (and the cached user) from login/register/refresh. */
export async function saveAuthResult(result: AuthResult): Promise<void> {
  state.accessToken = result.accessToken;
  state.accessTokenExpiresAt = Date.parse(result.accessTokenExpiresAt);
  state.refreshToken = result.refreshToken;
  await Promise.all([
    storageSet(StorageKeys.accessToken, result.accessToken),
    storageSet(StorageKeys.accessTokenExpiresAt, result.accessTokenExpiresAt),
    storageSet(StorageKeys.refreshToken, result.refreshToken),
    storageSetJson(StorageKeys.user, result.user),
  ]);
  userListeners.forEach((l) => l(result.user));
}

export async function clearTokens(): Promise<void> {
  state.accessToken = null;
  state.accessTokenExpiresAt = null;
  state.refreshToken = null;
  await Promise.all([
    storageDelete(StorageKeys.accessToken),
    storageDelete(StorageKeys.accessTokenExpiresAt),
    storageDelete(StorageKeys.refreshToken),
  ]);
}

function accessTokenUsable(): boolean {
  if (!state.accessToken) return false;
  if (state.accessTokenExpiresAt == null || Number.isNaN(state.accessTokenExpiresAt)) return true;
  return state.accessTokenExpiresAt - EXPIRY_MARGIN_MS > Date.now();
}

/**
 * Returns a usable access token, refreshing first when it is missing or about to expire.
 * Throws ApiError('refresh_invalid') when there is no session.
 */
export async function getValidAccessToken(): Promise<string> {
  if (accessTokenUsable() && state.accessToken) return state.accessToken;
  return refreshAccessToken();
}

/**
 * Single-flight refresh. Rejects with ApiError; on refresh_invalid the session is cleared.
 * Pass the access token that was rejected: if another caller has already replaced it, the new
 * token is returned without another /auth/refresh round trip (the refresh token rotates).
 */
export function refreshAccessToken(rejectedToken?: string): Promise<string> {
  if (!refreshPromise && rejectedToken && state.accessToken && state.accessToken !== rejectedToken && accessTokenUsable()) {
    return Promise.resolve(state.accessToken);
  }
  if (!refreshPromise) {
    refreshPromise = doRefresh().finally(() => {
      refreshPromise = null;
    });
  }
  return refreshPromise;
}

async function doRefresh(): Promise<string> {
  const refreshToken = state.refreshToken;
  if (!refreshToken) {
    throw new ApiError(401, 'refresh_invalid', 'no refresh token');
  }
  try {
    const result = await httpRequest<AuthResult>('POST', '/auth/refresh', { body: { refreshToken } });
    await saveAuthResult(result);
    return result.accessToken;
  } catch (e) {
    if (e instanceof ApiError && (e.status === 401 || e.status === 403 || e.code === 'refresh_invalid')) {
      // The rotated token may already have been consumed by another device/tab, or revoked.
      if (state.refreshToken === refreshToken) {
        await clearTokens();
        emitAuthLost();
      }
    }
    throw e;
  }
}

export function emitAuthLost(): void {
  authLostListeners.forEach((l) => l());
}

/** Called when the session is irrecoverably invalid (refresh rejected). */
export function onAuthLost(listener: AuthLostListener): () => void {
  authLostListeners.add(listener);
  return () => {
    authLostListeners.delete(listener);
  };
}

/** Called whenever an AuthResult brings a fresh User object. */
export function onUserUpdated(listener: UserListener): () => void {
  userListeners.add(listener);
  return () => {
    userListeners.delete(listener);
  };
}
