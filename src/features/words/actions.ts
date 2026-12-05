import {
  addWord as apiAddWord,
  deleteWord as apiDeleteWord,
  updateWord as apiUpdateWord,
} from '@/api/client';
import { queryClient } from '@/api/queryClient';
import { qk } from '@/api/queryKeys';
import type { AddWord, DictEntry, PosCategory, VerbClass, Word, WordPatch } from '@/api/types';
import { getStore } from '@/db';
import { syncNow } from '@/sync';

/**
 * Word mutations shared by the reading sheet, library and level pages. Each one updates the
 * server, mirrors the change into the local review cache and invalidates the affected queries.
 * Cards for new words reach the device with the next /sync, which is started right away.
 */

export function invalidateWordQueries(): void {
  void queryClient.invalidateQueries({ queryKey: qk.words.all });
  void queryClient.invalidateQueries({ queryKey: qk.sources.all });
  void queryClient.invalidateQueries({ queryKey: qk.levels.all });
  void queryClient.invalidateQueries({ queryKey: qk.reviews.local });
}

async function cacheWord(word: Word): Promise<void> {
  try {
    const store = await getStore();
    await store.upsertWords([word]);
  } catch {
    // The local cache is refreshed by the next sync anyway.
  }
}

export async function addWord(body: AddWord): Promise<Word> {
  const word = await apiAddWord(body);
  await cacheWord(word);
  invalidateWordQueries();
  void syncNow();
  return word;
}

export async function updateWord(id: number, patch: WordPatch): Promise<Word> {
  const word = await apiUpdateWord(id, patch);
  await cacheWord(word);
  queryClient.setQueryData(qk.words.detail(id), (prev: unknown) =>
    prev && typeof prev === 'object' ? { ...(prev as object), word } : prev,
  );
  invalidateWordQueries();
  if (patch.status) void syncNow();
  return word;
}

export async function deleteWord(id: number): Promise<void> {
  await apiDeleteWord(id);
  try {
    const store = await getStore();
    await store.removeWord(id);
  } catch {
    // ignore: next sync removes it
  }
  queryClient.removeQueries({ queryKey: qk.words.detail(id) });
  invalidateWordQueries();
}

export type PosInfo = { pos: PosCategory; verbClass: VerbClass; suru: boolean };

/** Maps JMdict part-of-speech tags (jmdict-simplified codes) to the app's categories. */
export function posFromJmdict(tags: readonly string[]): PosInfo {
  const has = (t: string) => tags.includes(t);
  const suru = has('vs');
  if (has('vk')) return { pos: 'verb', verbClass: 'kuru', suru: false };
  if (tags.some((t) => t === 'vs-i' || t === 'vs-s' || t === 'vz')) return { pos: 'verb', verbClass: 'suru', suru: false };
  if (tags.some((t) => t === 'v1' || t === 'v1-s')) return { pos: 'verb', verbClass: 'ichidan', suru: false };
  if (tags.some((t) => t.startsWith('v5'))) return { pos: 'verb', verbClass: 'godan', suru: false };
  if (tags.some((t) => t === 'adj-i' || t === 'adj-ix')) return { pos: 'i_adj', verbClass: null, suru: false };
  if (has('adj-na')) return { pos: 'na_adj', verbClass: null, suru: false };
  if (tags.some((t) => t === 'n' || t === 'n-adv' || t === 'n-t' || t === 'pn' || t === 'n-pr')) {
    return { pos: 'noun', verbClass: null, suru };
  }
  if (tags.some((t) => t === 'adv' || t === 'adv-to')) return { pos: 'adverb', verbClass: null, suru: false };
  return { pos: 'other', verbClass: null, suru };
}

/** POS of a dictionary entry: the first sense that maps to something other than 'other'. */
export function posFromEntry(entry: DictEntry): PosInfo {
  for (const sense of entry.senses) {
    const info = posFromJmdict(sense.pos);
    if (info.pos !== 'other') return info;
  }
  return posFromJmdict(entry.senses[0]?.pos ?? []);
}

/** Short Chinese meaning for lists: custom meaning, else dictionary/AI glosses. */
export function wordMeaningText(word: Pick<Word, 'customMeaning' | 'meaning'>, max = 3): string {
  if (word.customMeaning?.trim()) return word.customMeaning.trim();
  return word.meaning.zh.slice(0, max).join('；');
}
