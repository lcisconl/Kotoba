import { useCallback } from 'react';
import { create } from 'zustand';
import { createJSONStorage, persist } from 'zustand/middleware';

import { kvStateStorage } from '@/utils/kv';

/**
 * Device-local UI preferences (not synced to the server), persisted on every platform.
 * Features pick their own namespaced keys, e.g. 'review.filters', 'library.sort', 'sources.sort'.
 *
 *   const [sort, setSort] = usePref<'recent' | 'difficulty'>('sources.sort', 'recent');
 */

type PrefsState = {
  values: Record<string, unknown>;
  setValue(key: string, value: unknown): void;
  removeValue(key: string): void;
};

export const usePrefsStore = create<PrefsState>()(
  persist(
    (set) => ({
      values: {},
      setValue: (key, value) => set((s) => ({ values: { ...s.values, [key]: value } })),
      removeValue: (key) =>
        set((s) => {
          const next = { ...s.values };
          delete next[key];
          return { values: next };
        }),
    }),
    {
      name: 'kotoba.prefs',
      version: 1,
      storage: createJSONStorage(() => kvStateStorage),
      partialize: (s) => ({ values: s.values }),
    },
  ),
);

export function getPref<T>(key: string, defaultValue: T): T {
  const v = usePrefsStore.getState().values[key];
  return v === undefined ? defaultValue : (v as T);
}

export function setPref<T>(key: string, value: T): void {
  usePrefsStore.getState().setValue(key, value);
}

/** React state persisted under `key` (device-local). */
export function usePref<T>(key: string, defaultValue: T): [T, (value: T | ((prev: T) => T)) => void] {
  const stored = usePrefsStore((s) => s.values[key]);
  const value = stored === undefined ? defaultValue : (stored as T);
  const setValue = useCallback(
    (next: T | ((prev: T) => T)) => {
      const prev = getPref(key, defaultValue);
      const resolved = typeof next === 'function' ? (next as (p: T) => T)(prev) : next;
      setPref(key, resolved);
    },
    [key, defaultValue],
  );
  return [value, setValue];
}
