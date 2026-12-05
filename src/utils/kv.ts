import { Storage as SQLiteKv } from 'expo-sqlite/kv-store';
import { Platform } from 'react-native';

/**
 * Synchronous, non-secret key/value storage that works on every platform.
 * - Native: expo-sqlite's kv-store (a small SQLite file, survives restarts).
 * - Web: window.localStorage (silently unavailable in some private modes).
 *
 * Use this for preferences, cached user data and device ids. Secrets (tokens) go through
 * src/auth/storage.ts, which uses expo-secure-store on native.
 */

type SyncStore = {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
};

function webStore(): SyncStore | null {
  try {
    return typeof globalThis.localStorage !== 'undefined' ? globalThis.localStorage : null;
  } catch {
    return null;
  }
}

const nativeStore: SyncStore = {
  getItem: (key) => SQLiteKv.getItemSync(key),
  setItem: (key, value) => SQLiteKv.setItemSync(key, value),
  removeItem: (key) => {
    SQLiteKv.removeItemSync(key);
  },
};

function store(): SyncStore | null {
  return Platform.OS === 'web' ? webStore() : nativeStore;
}

export const kv = {
  get(key: string): string | null {
    try {
      return store()?.getItem(key) ?? null;
    } catch {
      return null;
    }
  },
  set(key: string, value: string): void {
    try {
      store()?.setItem(key, value);
    } catch (e) {
      console.warn('[kv] write failed', key, e);
    }
  },
  remove(key: string): void {
    try {
      store()?.removeItem(key);
    } catch {
      // ignore
    }
  },
  getJson<T>(key: string): T | null {
    const raw = kv.get(key);
    if (raw == null) return null;
    try {
      return JSON.parse(raw) as T;
    } catch {
      return null;
    }
  },
  setJson(key: string, value: unknown): void {
    kv.set(key, JSON.stringify(value));
  },
};

/** zustand `persist` compatible storage (use with createJSONStorage(() => kvStateStorage)). */
export const kvStateStorage = {
  getItem: (name: string): string | null => kv.get(name),
  setItem: (name: string, value: string): void => kv.set(name, value),
  removeItem: (name: string): void => kv.remove(name),
};
