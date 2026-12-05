import type { Card, Example, GrammarExample, GrammarPoint, LibraryWordStatus, UserGrammar, Word } from '@/api/types';
import type { CardFilter, CardQuery, LocalStore, LocalWordFilter, PendingReview, ReviewHistoryEntry } from '@/db/types';
import { kv } from '@/utils/kv';

/**
 * In-memory LocalStore used on web when expo-sqlite cannot run (the page is not cross-origin
 * isolated, e.g. served over plain http from the NAS). Words/examples/cards live only for the
 * page's lifetime (sync state is not persisted, so every page load does a full /sync download);
 * the review queue and the local history are persisted in localStorage so no review is lost.
 */

const PENDING_KEY = 'kotoba.memory.pendingReviews';
const HISTORY_KEY = 'kotoba.memory.reviewHistory';
const HISTORY_KEEP_MS = 40 * 24 * 60 * 60 * 1000;
const DEFAULT_WORD_STATUSES: readonly LibraryWordStatus[] = ['learning'];

function compareStrings(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

export function createMemoryStore(): LocalStore {
  const words = new Map<number, Word>();
  const examples = new Map<number, Example>();
  const cards = new Map<number, Card>();
  const userGrammar = new Map<number, UserGrammar>();
  const grammarPoints = new Map<number, GrammarPoint>();
  const grammarExamples = new Map<number, GrammarExample>();
  const state = new Map<string, string>();
  let pending: PendingReview[] = kv.getJson<PendingReview[]>(PENDING_KEY) ?? [];
  let history: ReviewHistoryEntry[] = (kv.getJson<ReviewHistoryEntry[]>(HISTORY_KEY) ?? []).filter(
    (h) => h.reviewedAtMs >= Date.now() - HISTORY_KEEP_MS,
  );

  const persistQueue = () => {
    kv.setJson(PENDING_KEY, pending);
    kv.setJson(HISTORY_KEY, history);
  };

  const removeWordData = (id: number) => {
    words.delete(id);
    for (const [cid, c] of cards) if (c.wordId === id) cards.delete(cid);
    for (const [eid, e] of examples) if (e.wordId === id) examples.delete(eid);
  };

  const removeUserGrammarData = (id: number) => {
    userGrammar.delete(id);
    for (const [cid, c] of cards) if (c.userGrammarId === id) cards.delete(cid);
    for (const [eid, e] of grammarExamples) if (e.userGrammarId === id) grammarExamples.delete(eid);
  };
  const writeUserGrammar = (list: readonly UserGrammar[]) => {
    for (const g of list) {
      if (g.deletedAt) removeUserGrammarData(g.id);
      else userGrammar.set(g.id, g);
    }
  };
  const writeGrammarExamples = (list: readonly GrammarExample[]) => {
    for (const e of list) {
      if (e.deletedAt) grammarExamples.delete(e.id);
      else grammarExamples.set(e.id, e);
    }
  };
  const writeGrammarPoints = (list: readonly GrammarPoint[]) => {
    for (const p of list) grammarPoints.set(p.id, p);
  };

  const writeWords = (list: readonly Word[]) => {
    for (const w of list) {
      if (w.deletedAt) removeWordData(w.id);
      else words.set(w.id, w);
    }
  };
  const writeExamples = (list: readonly Example[]) => {
    for (const e of list) {
      if (e.deletedAt) examples.delete(e.id);
      else examples.set(e.id, e);
    }
  };
  const writeCards = (list: readonly Card[], skip?: ReadonlySet<number>) => {
    for (const c of list) {
      if (skip?.has(c.id)) continue;
      if (c.deletedAt) cards.delete(c.id);
      else cards.set(c.id, c);
    }
  };

  const wordHasSource = (wordId: number, sourceId: number) => {
    for (const e of examples.values()) if (e.wordId === wordId && e.sourceId === sourceId) return true;
    return false;
  };

  const matchesLevel = (w: Word, level: string) => (level === 'beyond' ? w.level === 'beyond' || w.level == null : w.level === level);

  const grammarCardMatches = (c: Card, q: CardFilter): boolean => {
    if (q.subject === 'word' || q.pos || q.tag || c.userGrammarId == null) return false;
    const g = userGrammar.get(c.userGrammarId);
    if (!g || !(q.wordStatuses ?? DEFAULT_WORD_STATUSES).includes(g.status)) return false;
    if (q.level) {
      const level = grammarPoints.get(g.grammarId)?.level ?? null;
      if (q.level === 'beyond' ? level != null && level !== 'beyond' : level !== q.level) return false;
    }
    if (q.sourceId != null && ![...grammarExamples.values()].some((e) => e.userGrammarId === g.id && e.sourceId === q.sourceId)) return false;
    return true;
  };

  const cardMatches = (c: Card, q: CardFilter): boolean => {
    if (c.suspended) return false;
    if (q.types && q.types.length > 0 && !q.types.includes(c.type)) return false;
    if (c.wordId == null) return grammarCardMatches(c, q);
    if (q.subject === 'grammar') return false;
    const w = words.get(c.wordId);
    if (!w) return false;
    if (!(q.wordStatuses ?? DEFAULT_WORD_STATUSES).includes(w.status)) return false;
    if (q.pos && w.pos !== q.pos) return false;
    if (q.level && !matchesLevel(w, q.level)) return false;
    if (q.tag && !w.tags.includes(q.tag)) return false;
    if (q.sourceId != null && !wordHasSource(w.id, q.sourceId)) return false;
    return true;
  };

  const runCardQuery = (q: CardQuery): Card[] => {
    let list = [...cards.values()].filter((c) => cardMatches(c, q));
    if (q.kind === 'due') {
      list = list.filter((c) => c.state !== 0 && Date.parse(c.dueAt) <= q.dueBeforeMs);
      list.sort((a, b) => Date.parse(a.dueAt) - Date.parse(b.dueAt) || a.id - b.id);
    } else {
      list = list.filter((c) => c.state === 0);
      list.sort((a, b) => a.id - b.id);
    }
    return q.limit != null ? list.slice(0, q.limit) : list;
  };

  const store: LocalStore = {
    kind: 'memory',

    async upsertWords(list) {
      writeWords(list);
    },
    async getWord(id) {
      return words.get(id) ?? null;
    },
    async getWordsByIds(ids) {
      const map = new Map<number, Word>();
      for (const id of ids) {
        const w = words.get(id);
        if (w) map.set(id, w);
      }
      return map;
    },
    async listWords(filter: LocalWordFilter = {}) {
      const q = filter.q?.toLowerCase();
      let list = [...words.values()].filter((w) => {
        if (filter.pos && w.pos !== filter.pos) return false;
        if (filter.level && !matchesLevel(w, filter.level)) return false;
        if (filter.status && w.status !== filter.status) return false;
        if (filter.tag && !w.tags.includes(filter.tag)) return false;
        if (filter.sourceId != null && !wordHasSource(w.id, filter.sourceId)) return false;
        if (q && !w.lemma.toLowerCase().includes(q) && !w.reading.toLowerCase().includes(q)) return false;
        return true;
      });
      if (filter.sort === 'kana') list.sort((a, b) => compareStrings(a.reading, b.reading) || a.id - b.id);
      else if (filter.sort === 'difficulty')
        list.sort((a, b) => (a.difficultyScore ?? 101) - (b.difficultyScore ?? 101) || compareStrings(a.reading, b.reading));
      else list.sort((a, b) => compareStrings(b.createdAt, a.createdAt) || b.id - a.id);
      const offset = filter.offset ?? 0;
      list = list.slice(offset, offset + (filter.limit ?? 50));
      return list;
    },
    async listTags() {
      const counts = new Map<string, number>();
      for (const w of words.values()) for (const t of new Set(w.tags)) counts.set(t, (counts.get(t) ?? 0) + 1);
      return [...counts.entries()]
        .map(([tag, count]) => ({ tag, count }))
        .sort((a, b) => b.count - a.count || compareStrings(a.tag, b.tag));
    },
    async countWordsByStatus() {
      const result: Record<LibraryWordStatus, number> = { learning: 0, known: 0, ignored: 0 };
      for (const w of words.values()) result[w.status] += 1;
      return result;
    },
    async removeWord(id) {
      removeWordData(id);
    },

    async upsertExamples(list) {
      writeExamples(list);
    },
    async getExamplesForWords(wordIds) {
      const wanted = new Set(wordIds);
      const map = new Map<number, Example[]>();
      const sorted = [...examples.values()].sort((a, b) => a.id - b.id);
      for (const e of sorted) {
        if (!wanted.has(e.wordId)) continue;
        const list = map.get(e.wordId);
        if (list) list.push(e);
        else map.set(e.wordId, [e]);
      }
      return map;
    },
    async removeExample(id) {
      examples.delete(id);
    },

    async upsertCards(list) {
      writeCards(list);
    },
    async getCard(id) {
      return cards.get(id) ?? null;
    },
    async getCardsForWord(wordId) {
      return [...cards.values()].filter((c) => c.wordId === wordId).sort((a, b) => a.id - b.id);
    },
    async queryCards(query) {
      return runCardQuery(query);
    },
    async countCards(query) {
      return runCardQuery({ ...query, limit: undefined }).length;
    },

    async upsertUserGrammar(list) {
      writeUserGrammar(list);
    },
    async upsertGrammarPoints(list) {
      writeGrammarPoints(list);
    },
    async upsertGrammarExamples(list) {
      writeGrammarExamples(list);
    },
    async getUserGrammarByIds(ids) {
      const map = new Map<number, UserGrammar>();
      for (const id of ids) {
        const g = userGrammar.get(id);
        if (g) map.set(id, g);
      }
      return map;
    },
    async getGrammarPointsByIds(ids) {
      const map = new Map<number, GrammarPoint>();
      for (const id of ids) {
        const p = grammarPoints.get(id);
        if (p) map.set(id, p);
      }
      return map;
    },
    async getGrammarExamplesFor(ids) {
      const wanted = new Set(ids);
      const map = new Map<number, GrammarExample[]>();
      for (const e of [...grammarExamples.values()].sort((a, b) => a.id - b.id)) {
        if (!wanted.has(e.userGrammarId)) continue;
        const list = map.get(e.userGrammarId);
        if (list) list.push(e);
        else map.set(e.userGrammarId, [e]);
      }
      return map;
    },
    async removeUserGrammar(id) {
      removeUserGrammarData(id);
    },

    async applyLocalReview({ card, review, history: entry }) {
      writeCards([card]);
      pending = [...pending.filter((p) => p.clientId !== review.clientId), review];
      history = [...history.filter((h) => h.clientId !== entry.clientId), entry];
      persistQueue();
    },
    async undoLocalReview({ clientId, previousCard }) {
      if (!pending.some((p) => p.clientId === clientId)) return false;
      pending = pending.filter((p) => p.clientId !== clientId);
      history = history.filter((h) => h.clientId !== clientId);
      writeCards([previousCard]);
      persistQueue();
      return true;
    },
    async listPendingReviews(limit) {
      return limit != null ? pending.slice(0, limit) : [...pending];
    },
    async countPendingReviews() {
      return pending.length;
    },
    async deletePendingReviews(clientIds) {
      const drop = new Set(clientIds);
      pending = pending.filter((p) => !drop.has(p.clientId));
      persistQueue();
    },
    async countNewCardsReviewedSince(sinceMs, subject) {
      const isGrammar = (h: ReviewHistoryEntry) => h.wordId == null;
      return new Set(
        history
          .filter((h) => h.wasNew && h.reviewedAtMs >= sinceMs && (subject == null || isGrammar(h) === (subject === 'grammar')))
          .map((h) => h.cardId),
      ).size;
    },
    async listHistorySince(sinceMs) {
      return history.filter((h) => h.reviewedAtMs >= sinceMs).sort((a, b) => a.reviewedAtMs - b.reviewedAtMs);
    },

    async applySync(input) {
      const accepted = new Set(input.accepted);
      pending = pending.filter((p) => !accepted.has(p.clientId));
      persistQueue();
      const skip = new Set(pending.map((p) => p.cardId));
      if (input.full) {
        words.clear();
        examples.clear();
        userGrammar.clear();
        grammarExamples.clear();
        grammarPoints.clear();
        for (const id of [...cards.keys()]) if (!skip.has(id)) cards.delete(id);
      }
      writeWords(input.words);
      writeExamples(input.examples);
      writeGrammarPoints(input.grammarPoints ?? []);
      writeUserGrammar(input.userGrammar ?? []);
      writeGrammarExamples(input.grammarExamples ?? []);
      writeCards(input.cards, skip);
      for (const [key, value] of Object.entries(input.state)) state.set(key, value);
      return { skippedCardIds: input.cards.filter((c) => skip.has(c.id)).map((c) => c.id) };
    },
    async getState(key) {
      return state.get(key) ?? null;
    },
    async setState(key, value) {
      if (value == null) state.delete(key);
      else state.set(key, value);
    },

    async reset() {
      words.clear();
      examples.clear();
      cards.clear();
      userGrammar.clear();
      grammarPoints.clear();
      grammarExamples.clear();
      state.clear();
      pending = [];
      history = [];
      persistQueue();
    },
  };

  return store;
}
