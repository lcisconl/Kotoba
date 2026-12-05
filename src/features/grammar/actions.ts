import {
  addGrammar as apiAddGrammar,
  deleteUserGrammar as apiDeleteUserGrammar,
  markGrammarLevelKnown as apiMarkGrammarLevelKnown,
  updateUserGrammar as apiUpdateUserGrammar,
} from '@/api/client';
import { queryClient } from '@/api/queryClient';
import { qk } from '@/api/queryKeys';
import type { AddGrammar, JlptListLevel, MarkKnownResult, UserGrammar, UserGrammarPatch } from '@/api/types';
import { getStore } from '@/db';
import { syncNow } from '@/sync';

/**
 * Grammar-library mutations shared by the reader, the grammar pages and the level pages: server
 * first, then the local review cache, then query invalidation. Cards and the catalog entry reach
 * the device with the /sync that is started right away.
 */

export function invalidateGrammarQueries(): void {
  void queryClient.invalidateQueries({ queryKey: qk.grammar.all });
  void queryClient.invalidateQueries({ queryKey: qk.sources.all });
  void queryClient.invalidateQueries({ queryKey: qk.levels.all });
  void queryClient.invalidateQueries({ queryKey: qk.reviews.local });
}

async function cache(row: UserGrammar): Promise<void> {
  try {
    await (await getStore()).upsertUserGrammar([row]);
  } catch {
    // refreshed by the next sync
  }
}

export async function addGrammar(grammarId: number, body: AddGrammar = {}): Promise<UserGrammar> {
  const row = await apiAddGrammar(grammarId, body);
  await cache(row);
  invalidateGrammarQueries();
  void syncNow();
  return row;
}

export async function updateUserGrammar(id: number, patch: UserGrammarPatch): Promise<UserGrammar> {
  const row = await apiUpdateUserGrammar(id, patch);
  await cache(row);
  invalidateGrammarQueries();
  if (patch.status) void syncNow();
  return row;
}

export async function removeUserGrammar(id: number): Promise<void> {
  await apiDeleteUserGrammar(id);
  try {
    await (await getStore()).removeUserGrammar(id);
  } catch {
    // ignore: next sync removes it
  }
  invalidateGrammarQueries();
  void syncNow();
}

export async function markGrammarLevelKnown(level: JlptListLevel): Promise<MarkKnownResult> {
  const result = await apiMarkGrammarLevelKnown(level);
  invalidateGrammarQueries();
  void syncNow();
  return result;
}
