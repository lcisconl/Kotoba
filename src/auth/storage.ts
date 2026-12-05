import * as SecureStore from 'expo-secure-store';
import { Platform } from 'react-native';

import { kv } from '@/utils/kv';

/**
 * Persistence for auth and device-level config.
 * - Secret keys (tokens): expo-secure-store (Keychain / Keystore) on native, localStorage on web.
 * - Other keys (server URL, cached user, device id): src/utils/kv (SQLite kv-store / localStorage).
 * Keys may only contain [A-Za-z0-9._-].
 */

export const StorageKeys = {
  serverUrl: 'kotoba.serverUrl',
  accessToken: 'kotoba.accessToken',
  accessTokenExpiresAt: 'kotoba.accessTokenExpiresAt',
  refreshToken: 'kotoba.refreshToken',
  user: 'kotoba.user',
  deviceId: 'kotoba.deviceId',
  /** `${serverUrl}|${userId}` of the account whose data is in the local database. */
  localDataOwner: 'kotoba.localDataOwner',
} as const;

export type StorageKey = (typeof StorageKeys)[keyof typeof StorageKeys];

const SECRET_KEYS: ReadonlySet<StorageKey> = new Set<StorageKey>([
  StorageKeys.accessToken,
  StorageKeys.accessTokenExpiresAt,
  StorageKeys.refreshToken,
]);

const useSecureStore = (key: StorageKey) => Platform.OS !== 'web' && SECRET_KEYS.has(key);

export async function storageGet(key: StorageKey): Promise<string | null> {
  if (!useSecureStore(key)) return kv.get(key);
  try {
    return await SecureStore.getItemAsync(key);
  } catch {
    // A corrupted keychain entry (e.g. after restoring a backup) must not brick the app.
    return null;
  }
}

export async function storageSet(key: StorageKey, value: string): Promise<void> {
  if (!useSecureStore(key)) {
    kv.set(key, value);
    return;
  }
  await SecureStore.setItemAsync(key, value);
}

export async function storageDelete(key: StorageKey): Promise<void> {
  if (!useSecureStore(key)) {
    kv.remove(key);
    return;
  }
  try {
    await SecureStore.deleteItemAsync(key);
  } catch {
    // ignore missing keys
  }
}

export async function storageGetJson<T>(key: StorageKey): Promise<T | null> {
  const raw = await storageGet(key);
  if (raw == null) return null;
  try {
    return JSON.parse(raw) as T;
  } catch {
    return null;
  }
}

export async function storageSetJson(key: StorageKey, value: unknown): Promise<void> {
  await storageSet(key, JSON.stringify(value));
}
