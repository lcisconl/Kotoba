import { create } from 'zustand';

/** Observable sync status for the UI (review tab, me tab). */

export type SyncPhase = 'idle' | 'syncing' | 'error' | 'offline';

export type SyncStatus = {
  phase: SyncPhase;
  /** ISO time of the last successful sync on this device. */
  lastSyncAt: string | null;
  /** User-facing message of the last failure (null after a success). */
  lastError: string | null;
  /** Reviews waiting to be pushed. */
  pendingCount: number;
};

export const useSyncStatus = create<SyncStatus>()(() => ({
  phase: 'idle',
  lastSyncAt: null,
  lastError: null,
  pendingCount: 0,
}));

export function patchSyncStatus(patch: Partial<SyncStatus>): void {
  useSyncStatus.setState(patch);
}
