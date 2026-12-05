import { Platform } from 'react-native';

import type { Card, Example, GrammarExample, GrammarPoint, UserGrammar, Word } from '@/api/types';
import { createMemoryStore } from '@/db/memoryStore';
import { createSqliteStore } from '@/db/sqliteStore';
import type { CardFilter, CardSubject, LocalStore } from '@/db/types';
import { startOfLocalDay } from '@/utils/time';

export type {
  ApplySyncInput,
  ApplySyncResult,
  CardFilter,
  CardQuery,
  CardSubject,
  LocalStore,
  LocalWordFilter,
  PendingReview,
  ReviewHistoryEntry,
} from '@/db/types';

/**
 * Local database facade. `getStore()` returns the SQLite store (native; web when cross-origin
 * isolated) or, on web only, an in-memory fallback with the same API.
 *
 *   const store = await getStore();
 *   const word = await store.getWord(12);
 */

let storePromise: Promise<LocalStore> | null = null;
let currentKind: LocalStore['kind'] | null = null;

export function getStore(): Promise<LocalStore> {
  if (!storePromise) {
    storePromise = createSqliteStore()
      .catch((e: unknown) => {
        if (Platform.OS !== 'web') throw e;
        console.warn('[db] SQLite unavailable on this page, using in-memory store', e);
        return createMemoryStore();
      })
      .then((s) => {
        currentKind = s.kind;
        return s;
      })
      .catch((e: unknown) => {
        storePromise = null;
        throw e;
      });
  }
  return storePromise;
}

/** 'sqlite' | 'memory' once the store has been opened, else null. */
export function getStoreKind(): LocalStore['kind'] | null {
  return currentKind;
}

/** Deletes all locally cached data, the review queue and sync state. */
export async function resetLocalData(): Promise<void> {
  const store = await getStore();
  await store.reset();
}

// ---------------------------------------------------------------------------------------------
// Review queue
// ---------------------------------------------------------------------------------------------

export type ReviewQueueOptions = CardFilter & {
  /** Default: now. */
  now?: Date;
  /** User setting dailyNewLimit (new word cards introduced per local day). */
  dailyNewLimit: number;
  /** User setting dailyNewGrammarLimit (new grammar cards per local day, default 5). */
  dailyNewGrammarLimit?: number;
  /** Max due cards to return (default 500). */
  dueLimit?: number;
  /** Cards due within this many ms from now are included (learn-ahead; default 0). */
  learnAheadMs?: number;
};

export type ReviewQueue = {
  /** Cards in learning/review/relearning that are due, earliest first. */
  due: Card[];
  /** New cards allowed today (≤ remaining daily new limit), in the order they were added. */
  newCards: Card[];
  /** Words for every returned card. */
  words: Map<number, Word>;
  /** Examples for every returned card's word (oldest first). */
  examples: Map<number, Example[]>;
  /** Library grammar rows of the returned grammar cards, by id. */
  userGrammar: Map<number, UserGrammar>;
  /** Catalog entries of those rows, by grammar point id. */
  grammarPoints: Map<number, GrammarPoint>;
  /** My sentences per library grammar row (oldest first). */
  grammarExamples: Map<number, GrammarExample[]>;
  /** All matching due cards (not limited by dueLimit). */
  dueCount: number;
  /** New cards still allowed today = min(new cards available, dailyNewLimit − introduced today). */
  newCount: number;
  /** New cards introduced today on this device. */
  newIntroducedToday: number;
};

/** Which subjects a filter can include (pos/tag describe words only). */
function subjectsOf(filter: CardFilter): CardSubject[] {
  const out: CardSubject[] = [];
  if (filter.subject !== 'grammar') out.push('word');
  if (filter.subject !== 'word' && !filter.pos && !filter.tag) out.push('grammar');
  return out;
}

/** New-card budget left today per subject (word and grammar cards have separate daily limits). */
async function newBudget(store: LocalStore, now: Date, opts: Pick<ReviewQueueOptions, 'dailyNewLimit' | 'dailyNewGrammarLimit'>) {
  const since = startOfLocalDay(now);
  const [words, grammar] = await Promise.all([
    store.countNewCardsReviewedSince(since, 'word'),
    store.countNewCardsReviewedSince(since, 'grammar'),
  ]);
  return {
    introduced: words + grammar,
    remaining: {
      word: Math.max(0, opts.dailyNewLimit - words),
      grammar: Math.max(0, (opts.dailyNewGrammarLimit ?? 5) - grammar),
    } satisfies Record<CardSubject, number>,
  };
}

/**
 * Builds a review session from the local database: word cards of words with status 'learning' and
 * grammar cards of library grammar with status 'learning' (override with `wordStatuses`);
 * suspended cards are skipped. Each kind has its own daily new-card budget, counted from new cards
 * first reviewed on this device since local midnight.
 */
export async function getReviewQueue(opts: ReviewQueueOptions): Promise<ReviewQueue> {
  const store = await getStore();
  const now = opts.now ?? new Date();
  const { now: _now, dailyNewLimit, dailyNewGrammarLimit, dueLimit = 500, learnAheadMs = 0, ...filter } = opts;
  const dueQuery = { ...filter, kind: 'due' as const, dueBeforeMs: now.getTime() + learnAheadMs };
  const budget = await newBudget(store, now, { dailyNewLimit, dailyNewGrammarLimit });
  const subjects = subjectsOf(filter);
  const [due, dueCount, ...perSubject] = await Promise.all([
    store.queryCards({ ...dueQuery, limit: dueLimit }),
    store.countCards(dueQuery),
    ...subjects.map(async (subject) => {
      const remaining = budget.remaining[subject];
      const [cards, available] = await Promise.all([
        remaining > 0 ? store.queryCards({ ...filter, subject, kind: 'new', limit: remaining }) : Promise.resolve<Card[]>([]),
        store.countCards({ ...filter, subject, kind: 'new' }),
      ]);
      return { cards, count: Math.min(available, remaining) };
    }),
  ]);
  const newCards = perSubject.flatMap((p) => p.cards);
  const all = [...due, ...newCards];
  const wordIds = [...new Set(all.flatMap((c) => (c.wordId != null ? [c.wordId] : [])))];
  const grammarIds = [...new Set(all.flatMap((c) => (c.userGrammarId != null ? [c.userGrammarId] : [])))];
  const [words, examples, userGrammar, grammarExamples] = await Promise.all([
    store.getWordsByIds(wordIds),
    store.getExamplesForWords(wordIds),
    store.getUserGrammarByIds(grammarIds),
    store.getGrammarExamplesFor(grammarIds),
  ]);
  const grammarPoints = await store.getGrammarPointsByIds([...userGrammar.values()].map((g) => g.grammarId));
  return {
    due,
    newCards,
    words,
    examples,
    userGrammar,
    grammarPoints,
    grammarExamples,
    dueCount,
    newCount: perSubject.reduce((n, p) => n + p.count, 0),
    newIntroducedToday: budget.introduced,
  };
}

/** Counts only (for the review tab summary). */
export async function getReviewCounts(
  opts: Omit<ReviewQueueOptions, 'dueLimit'>,
): Promise<{ dueCount: number; newCount: number; newIntroducedToday: number }> {
  const store = await getStore();
  const now = opts.now ?? new Date();
  const { now: _now, dailyNewLimit, dailyNewGrammarLimit, learnAheadMs = 0, ...filter } = opts;
  const budget = await newBudget(store, now, { dailyNewLimit, dailyNewGrammarLimit });
  const [dueCount, ...available] = await Promise.all([
    store.countCards({ ...filter, kind: 'due', dueBeforeMs: now.getTime() + learnAheadMs }),
    ...subjectsOf(filter).map(async (subject) => Math.min(await store.countCards({ ...filter, subject, kind: 'new' }), budget.remaining[subject])),
  ]);
  return { dueCount, newCount: available.reduce((a, b) => a + b, 0), newIntroducedToday: budget.introduced };
}
