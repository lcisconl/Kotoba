import { useCallback, useEffect, useRef, useState } from 'react';

import type { Card, Example, GrammarExample, GrammarPoint, ReviewRating, UserGrammar, Word } from '@/api/types';
import { getReviewQueue, type CardFilter } from '@/db';
import { previewCard, type RatingPreview } from '@/fsrs';
import { submitReview, undoReview, type SubmittedReview } from '@/sync';

export type WordReviewItem = { kind: 'word'; card: Card; word: Word; examples: Example[] };
export type GrammarReviewItem = { kind: 'grammar'; card: Card; grammar: UserGrammar; point: GrammarPoint; examples: GrammarExample[] };
export type ReviewItem = WordReviewItem | GrammarReviewItem;

/** Learning/relearning cards due within this window come back in the same session. */
const LEARN_AHEAD_MS = 20 * 60_000;
/** One new card after every N due cards. */
const NEW_EVERY = 4;

type Done = { item: ReviewItem; submitted: SubmittedReview; requeued: boolean };

export type SessionStats = {
  reviewed: number;
  again: number;
  newLearned: number;
  ratings: Record<ReviewRating, number>;
  startedAt: number;
};

export type ReviewSession = {
  status: 'loading' | 'active' | 'finished' | 'error';
  error: unknown;
  current: ReviewItem | null;
  previews: Record<ReviewRating, RatingPreview> | null;
  /** Cards left (main queue + learning). */
  remaining: { fresh: number; learning: number; review: number };
  total: number;
  stats: SessionStats;
  /** Learning cards that are due later than the learn-ahead window. */
  laterDue: number;
  canUndo: boolean;
  rate(rating: ReviewRating): Promise<void>;
  undo(): Promise<'ok' | 'synced' | 'none'>;
  reload(): Promise<void>;
};

function emptyStats(): SessionStats {
  return { reviewed: 0, again: 0, newLearned: 0, ratings: { 1: 0, 2: 0, 3: 0, 4: 0 }, startedAt: Date.now() };
}

function interleave(due: ReviewItem[], fresh: ReviewItem[]): ReviewItem[] {
  const out: ReviewItem[] = [];
  let n = 0;
  for (const d of due) {
    out.push(d);
    if (++n % NEW_EVERY === 0 && fresh.length) out.push(fresh.shift() as ReviewItem);
  }
  return out.concat(fresh);
}

/**
 * A review session over the local database: due cards with new cards mixed in (bounded by the
 * daily new limit), learning steps re-queued within the session, local FSRS scheduling with the
 * review log queued for /sync, and undo of the last rating while it is not synced.
 */
export function useReviewSession(filter: CardFilter, dailyNewLimit: number, dailyNewGrammarLimit = 5): ReviewSession {
  const [status, setStatus] = useState<ReviewSession['status']>('loading');
  const [error, setError] = useState<unknown>(null);
  const [main, setMain] = useState<ReviewItem[]>([]);
  const [learning, setLearning] = useState<ReviewItem[]>([]);
  const [current, setCurrent] = useState<ReviewItem | null>(null);
  const [previews, setPreviews] = useState<Record<ReviewRating, RatingPreview> | null>(null);
  const [stats, setStats] = useState<SessionStats>(emptyStats);
  const [total, setTotal] = useState(0);
  const [laterDue, setLaterDue] = useState(0);
  const doneRef = useRef<Done[]>([]);
  const [canUndo, setCanUndo] = useState(false);
  const busy = useRef(false);
  const filterKey = JSON.stringify(filter);

  const advance = useCallback((nextMain: ReviewItem[], nextLearning: ReviewItem[]) => {
    const now = Date.now();
    const sorted = [...nextLearning].sort((a, b) => Date.parse(a.card.dueAt) - Date.parse(b.card.dueAt));
    let pick: ReviewItem | null = null;
    if (sorted.length && Date.parse(sorted[0].card.dueAt) <= now) {
      pick = sorted.shift() as ReviewItem;
    } else if (nextMain.length) {
      pick = nextMain[0];
      nextMain = nextMain.slice(1);
    } else if (sorted.length) {
      pick = sorted.shift() as ReviewItem;
    }
    setMain(nextMain);
    setLearning(sorted);
    setCurrent(pick);
    setPreviews(null);
    setStatus(pick ? 'active' : 'finished');
  }, []);

  const load = useCallback(async () => {
    setStatus('loading');
    setError(null);
    try {
      const q = await getReviewQueue({ ...(JSON.parse(filterKey) as CardFilter), dailyNewLimit, dailyNewGrammarLimit });
      const toItem = (card: Card): ReviewItem | null => {
        if (card.wordId != null) {
          const word = q.words.get(card.wordId);
          return word ? { kind: 'word', card, word, examples: q.examples.get(card.wordId) ?? [] } : null;
        }
        const grammar = card.userGrammarId != null ? q.userGrammar.get(card.userGrammarId) : undefined;
        const point = grammar ? q.grammarPoints.get(grammar.grammarId) : undefined;
        return grammar && point ? { kind: 'grammar', card, grammar, point, examples: q.grammarExamples.get(grammar.id) ?? [] } : null;
      };
      const due = q.due.map(toItem).filter((x): x is ReviewItem => x != null);
      const fresh = q.newCards.map(toItem).filter((x): x is ReviewItem => x != null);
      const queue = interleave(due, fresh);
      doneRef.current = [];
      setCanUndo(false);
      setStats(emptyStats());
      setTotal(queue.length);
      setLaterDue(0);
      advance(queue, []);
    } catch (e) {
      setError(e);
      setStatus('error');
    }
  }, [filterKey, dailyNewLimit, dailyNewGrammarLimit, advance]);

  useEffect(() => {
    void load();
  }, [load]);

  // Time the card has been on screen (for durationMs).
  const shownAtRef = useRef<number | null>(null);
  useEffect(() => {
    shownAtRef.current = current ? Date.now() : null;
  }, [current]);

  // Interval previews for the rating buttons.
  useEffect(() => {
    if (!current) return;
    let cancelled = false;
    void previewCard(current.card)
      .then((p) => {
        if (!cancelled) setPreviews(p);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [current]);

  const rate = useCallback(
    async (rating: ReviewRating) => {
      if (!current || busy.current) return;
      busy.current = true;
      try {
        const shownAt = shownAtRef.current ?? Date.now();
        const submitted = await submitReview(current.card, rating, { durationMs: Date.now() - shownAt });
        const next = submitted.card;
        const inLearning = next.state === 1 || next.state === 3;
        const dueIn = Date.parse(next.dueAt) - Date.now();
        const requeued = inLearning && dueIn <= LEARN_AHEAD_MS;
        if (inLearning && !requeued) setLaterDue((n) => n + 1);
        doneRef.current.push({ item: current, submitted, requeued });
        setCanUndo(true);
        setStats((s) => ({
          ...s,
          reviewed: s.reviewed + 1,
          again: s.again + (rating === 1 ? 1 : 0),
          newLearned: s.newLearned + (current.card.state === 0 ? 1 : 0),
          ratings: { ...s.ratings, [rating]: s.ratings[rating] + 1 },
        }));
        advance(main, requeued ? [...learning, { ...current, card: next }] : learning);
      } catch (e) {
        setError(e);
      } finally {
        busy.current = false;
      }
    },
    [current, main, learning, advance],
  );

  const undo = useCallback(async (): Promise<'ok' | 'synced' | 'none'> => {
    const last = doneRef.current[doneRef.current.length - 1];
    if (!last || busy.current) return 'none';
    busy.current = true;
    try {
      const ok = await undoReview(last.submitted);
      if (!ok) return 'synced';
      doneRef.current.pop();
      setCanUndo(doneRef.current.length > 0);
      const rating = last.submitted.rating;
      setStats((s) => ({
        ...s,
        reviewed: Math.max(0, s.reviewed - 1),
        again: Math.max(0, s.again - (rating === 1 ? 1 : 0)),
        newLearned: Math.max(0, s.newLearned - (last.item.card.state === 0 ? 1 : 0)),
        ratings: { ...s.ratings, [rating]: Math.max(0, s.ratings[rating] - 1) },
      }));
      const cardId = last.item.card.id;
      const restLearning = learning.filter((i) => i.card.id !== cardId);
      const restMain = current && current.card.id !== cardId ? [current, ...main] : main;
      setMain(restMain);
      setLearning(restLearning);
      setCurrent(last.item);
      setPreviews(null);
      setStatus('active');
      return 'ok';
    } finally {
      busy.current = false;
    }
  }, [learning, main, current]);

  const count = (items: ReviewItem[]) => {
    let fresh = 0;
    let learn = 0;
    let review = 0;
    for (const i of items) {
      if (i.card.state === 0) fresh++;
      else if (i.card.state === 2) review++;
      else learn++;
    }
    return { fresh, learning: learn, review };
  };
  const remaining = count(current ? [current, ...main, ...learning] : [...main, ...learning]);

  return { status, error, current, previews, remaining, total, stats, laterDue, canUndo, rate, undo, reload: load };
}
