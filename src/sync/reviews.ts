import { queryClient } from '@/api/queryClient';
import { qk } from '@/api/queryKeys';
import type { Card, ReviewRating } from '@/api/types';
import { getStore, type PendingReview } from '@/db';
import { scheduleCard } from '@/fsrs';
import { refreshPendingCount } from '@/sync/engine';
import { uuid } from '@/utils/uuid';

/**
 * Records a review offline: schedules the card locally with FSRS, stores the new card state,
 * queues the review log (uuid clientId) for /sync and appends to the local history.
 * Call `syncNow()` after the session (the engine also syncs on foreground).
 */

export type SubmittedReview = {
  clientId: string;
  rating: ReviewRating;
  /** Card state before the review (for undo). */
  previousCard: Card;
  /** Card state after the review. */
  card: Card;
  reviewedAt: string;
};

export type SubmitReviewOptions = {
  /** Time spent on the card (shown → rated). */
  durationMs?: number;
  /** Review time (default now). */
  now?: Date;
};

export async function submitReview(card: Card, rating: ReviewRating, opts: SubmitReviewOptions = {}): Promise<SubmittedReview> {
  const now = opts.now ?? new Date();
  const { card: next } = await scheduleCard(card, rating, now);
  const clientId = uuid();
  const durationMs = opts.durationMs != null && Number.isFinite(opts.durationMs) ? Math.max(0, Math.round(opts.durationMs)) : null;
  const review: PendingReview = { clientId, cardId: card.id, rating, reviewedAt: now.toISOString() };
  if (durationMs != null) review.durationMs = durationMs;
  const store = await getStore();
  await store.applyLocalReview({
    card: next,
    review,
    history: {
      clientId,
      cardId: card.id,
      wordId: card.wordId ?? null,
      userGrammarId: card.userGrammarId ?? null,
      cardType: card.type,
      rating,
      reviewedAtMs: now.getTime(),
      wasNew: card.state === 0,
      durationMs,
    },
  });
  void refreshPendingCount();
  void queryClient.invalidateQueries({ queryKey: qk.reviews.localCounts });
  return { clientId, rating, previousCard: card, card: next, reviewedAt: review.reviewedAt };
}

/**
 * Undoes a review recorded with submitReview if it has not been synced yet.
 * Returns false when it was already pushed (the server has it; nothing changes locally).
 */
export async function undoReview(submitted: SubmittedReview): Promise<boolean> {
  const store = await getStore();
  const undone = await store.undoLocalReview({ clientId: submitted.clientId, previousCard: submitted.previousCard });
  void refreshPendingCount();
  void queryClient.invalidateQueries({ queryKey: qk.reviews.localCounts });
  return undone;
}
