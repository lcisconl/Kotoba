import * as Network from 'expo-network';
import { AppState, Platform, type AppStateStatus } from 'react-native';

import { errorMessage, isNetworkError, postSync } from '@/api/client';
import { getServerUrl } from '@/api/config';
import { queryClient } from '@/api/queryClient';
import { qk } from '@/api/queryKeys';
import type { SyncResponse } from '@/api/types';
import { getDeviceId } from '@/auth/device';
import { hasSession } from '@/auth/tokens';
import { getStore } from '@/db';
import { registerBeforeLogout, useSession } from '@/state/session';
import { patchSyncStatus, useSyncStatus } from '@/sync/status';

/**
 * Sync engine: pushes queued review logs and pulls changed words/examples/cards/settings with
 * POST /sync. Idempotent: every review carries a uuid clientId and is removed locally only once
 * the server lists it in `accepted`, so retries after a lost response are harmless.
 *
 * - `syncNow()` is single-flight; a call made while a sync is running schedules one more pass
 *   (so reviews recorded meanwhile are pushed) and resolves after it.
 * - The first sync (no stored `since`) is a full download that replaces the local cache.
 * - Cards that still have queued reviews keep their local scheduling (see LocalStore.applySync).
 */

export const SYNC_STATE_KEYS = {
  since: 'since',
  lastSyncAt: 'lastSyncAt',
} as const;

/** Reviews pushed per request. */
const BATCH_SIZE = 500;
/** Minimum gap between automatic (foreground/interval) syncs. */
const AUTO_SYNC_MIN_GAP_MS = 30_000;
const AUTO_SYNC_INTERVAL_MS = 10 * 60_000;

export type SyncOutcome =
  | { status: 'ok'; pushed: number; pulled: { words: number; examples: number; cards: number }; serverTime: string }
  | { status: 'skipped'; reason: 'signed_out' | 'no_server' }
  | { status: 'error'; error: unknown; offline: boolean };

export type SyncOptions = {
  /** Ignore the stored `since` and re-download everything. */
  full?: boolean;
};

type SyncListener = (outcome: SyncOutcome) => void;
const listeners = new Set<SyncListener>();

/** Called after every sync attempt. Returns an unsubscribe function. */
export function onSyncComplete(listener: SyncListener): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

let running: Promise<SyncOutcome> | null = null;
let rerunRequested = false;
let fullRequested = false;
let lastAttemptAt = 0;

/** Refreshes `pendingCount` in the status store from the local queue. */
export async function refreshPendingCount(): Promise<number> {
  try {
    const store = await getStore();
    const n = await store.countPendingReviews();
    patchSyncStatus({ pendingCount: n });
    return n;
  } catch {
    return useSyncStatus.getState().pendingCount;
  }
}

async function runOnce(full: boolean): Promise<SyncOutcome> {
  if (!getServerUrl()) return { status: 'skipped', reason: 'no_server' };
  if (!hasSession()) return { status: 'skipped', reason: 'signed_out' };
  const store = await getStore();
  const deviceId = await getDeviceId();
  let since = full ? null : await store.getState(SYNC_STATE_KEYS.since);
  let pushed = 0;
  const pulled = { words: 0, examples: 0, cards: 0 };
  let response: SyncResponse | null = null;

  for (;;) {
    const reviews = await store.listPendingReviews(BATCH_SIZE);
    response = await postSync({ deviceId, since, reviews });
    const now = new Date().toISOString();
    await store.applySync({
      accepted: response.accepted,
      words: response.words,
      examples: response.examples,
      cards: response.cards,
      userGrammar: response.userGrammar ?? [],
      grammarExamples: response.grammarExamples ?? [],
      grammarPoints: response.grammarPoints ?? [],
      full: since === null,
      state: { [SYNC_STATE_KEYS.since]: response.serverTime, [SYNC_STATE_KEYS.lastSyncAt]: now },
    });
    useSession.getState().applyServerSettings(response.settings);

    // Reviews the server refused whose card no longer exists (deleted on the server) can never
    // be accepted: drop them so the queue does not grow forever.
    const accepted = new Set(response.accepted);
    const refused = reviews.filter((r) => !accepted.has(r.clientId));
    if (refused.length > 0) {
      const orphaned: string[] = [];
      for (const r of refused) if (!(await store.getCard(r.cardId))) orphaned.push(r.clientId);
      await store.deletePendingReviews(orphaned);
    }

    pushed += response.accepted.length;
    pulled.words += response.words.length;
    pulled.examples += response.examples.length;
    pulled.cards += response.cards.length;
    since = response.serverTime;
    patchSyncStatus({ lastSyncAt: now });
    // Another batch only if this one was full and made progress.
    if (reviews.length < BATCH_SIZE || response.accepted.length === 0) break;
  }

  return { status: 'ok', pushed, pulled, serverTime: response.serverTime };
}

async function runLoop(): Promise<SyncOutcome> {
  patchSyncStatus({ phase: 'syncing' });
  let outcome: SyncOutcome;
  do {
    rerunRequested = false;
    const full = fullRequested;
    fullRequested = false;
    try {
      outcome = await runOnce(full);
    } catch (error) {
      outcome = { status: 'error', error, offline: isNetworkError(error) };
      break;
    }
  } while (rerunRequested);

  await refreshPendingCount();
  if (outcome.status === 'ok') {
    patchSyncStatus({ phase: 'idle', lastError: null });
    void queryClient.invalidateQueries({ queryKey: qk.reviews.local });
  } else if (outcome.status === 'error') {
    patchSyncStatus({ phase: outcome.offline ? 'offline' : 'error', lastError: errorMessage(outcome.error) });
  } else {
    patchSyncStatus({ phase: 'idle' });
  }
  listeners.forEach((l) => l(outcome));
  return outcome;
}

/** Pushes queued reviews and pulls changes. Never rejects; inspect the outcome. */
export function syncNow(opts: SyncOptions = {}): Promise<SyncOutcome> {
  lastAttemptAt = Date.now();
  if (opts.full) fullRequested = true;
  if (running) {
    rerunRequested = true;
    return running;
  }
  running = runLoop().finally(() => {
    running = null;
  });
  return running;
}

export function isSyncing(): boolean {
  return running !== null;
}

/** Loads lastSyncAt / pendingCount into the status store (call on startup). */
export async function loadSyncStatus(): Promise<void> {
  try {
    const store = await getStore();
    const [lastSyncAt, pendingCount] = await Promise.all([store.getState(SYNC_STATE_KEYS.lastSyncAt), store.countPendingReviews()]);
    patchSyncStatus({ lastSyncAt, pendingCount });
  } catch (e) {
    console.warn('[sync] local database unavailable', e);
  }
}

function autoSync(): void {
  if (Date.now() - lastAttemptAt < AUTO_SYNC_MIN_GAP_MS) return;
  void syncNow();
}

/**
 * Starts automatic syncing while signed in: immediately, whenever the app returns to the
 * foreground, when the network comes back, and every 10 minutes. Returns a stop function.
 */
export function startAutoSync(): () => void {
  void loadSyncStatus().then(() => syncNow());

  const appStateSub = AppState.addEventListener('change', (state: AppStateStatus) => {
    if (state === 'active') autoSync();
  });

  let wasConnected = true;
  const netSub =
    Platform.OS === 'web'
      ? null
      : Network.addNetworkStateListener((s) => {
          const connected = s.isConnected !== false;
          if (connected && !wasConnected) autoSync();
          wasConnected = connected;
        });

  const onOnline = () => autoSync();
  if (Platform.OS === 'web' && typeof window !== 'undefined') window.addEventListener('online', onOnline);

  const timer = setInterval(() => {
    if (AppState.currentState === 'active') autoSync();
  }, AUTO_SYNC_INTERVAL_MS);

  return () => {
    appStateSub.remove();
    netSub?.remove();
    if (Platform.OS === 'web' && typeof window !== 'undefined') window.removeEventListener('online', onOnline);
    clearInterval(timer);
  };
}

// Push queued reviews before logging out (best effort, bounded by the request timeout).
registerBeforeLogout(async () => {
  const pending = await refreshPendingCount();
  if (pending > 0) await syncNow();
});
