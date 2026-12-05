import {
  DefaultScheduler,
  Rating,
  State,
  type DefaultSchedulerCard,
  type DefaultSchedulerCardInput,
  type Grade,
} from 'ts-fsrs';

import type { Card, CardScheduleStatus, CardState, ReviewRating } from '@/api/types';
import { formatIntervalZh } from '@/utils/time';

/**
 * Local FSRS scheduling with ts-fsrs 6.0.1 (pinned exactly), used to review offline. The server
 * (Kotoba.Srs, a C# port of the same version) is authoritative: it replays every card's review
 * log and overwrites the local state on sync.
 *
 * Every option is explicit, exactly as docs/api.md requires: a bare `DefaultScheduler()` would
 * select FSRS-7 and the client would stop matching the server.
 */

export const FSRS_OPTIONS = {
  version: 'FSRS-6',
  enableFuzz: false,
  enableShortTerm: true,
  learningSteps: ['1m', '10m'],
  relearningSteps: ['10m'],
  desiredRetention: 0.9,
  maximumInterval: 36500,
} as const;

type Scheduler = DefaultScheduler<'FSRS-6'>;
type FsrsCard = DefaultSchedulerCard<'FSRS-6'>;
type FsrsCardInput = DefaultSchedulerCardInput<'FSRS-6'>;

let schedulerPromise: Promise<Scheduler> | null = null;

/** The shared scheduler (created once; ts-fsrs 6 loads its model asynchronously). */
export function getScheduler(): Promise<Scheduler> {
  if (!schedulerPromise) {
    schedulerPromise = DefaultScheduler<'FSRS-6'>({
      ...FSRS_OPTIONS,
      learningSteps: [...FSRS_OPTIONS.learningSteps],
      relearningSteps: [...FSRS_OPTIONS.relearningSteps],
    }).catch((e: unknown) => {
      schedulerPromise = null;
      throw e;
    });
  }
  return schedulerPromise;
}

export const RATINGS: readonly ReviewRating[] = [1, 2, 3, 4];

/** API state numbering is identical to ts-fsrs `State` (0 New, 1 Learning, 2 Review, 3 Relearning). */
export const CARD_STATE = {
  New: State.New,
  Learning: State.Learning,
  Review: State.Review,
  Relearning: State.Relearning,
} as const satisfies Record<string, CardState>;

function toGrade(rating: ReviewRating): Grade {
  switch (rating) {
    case 1:
      return Rating.Again;
    case 2:
      return Rating.Hard;
    case 3:
      return Rating.Good;
    case 4:
      return Rating.Easy;
  }
}

function toCardState(state: State): CardState {
  switch (state) {
    case State.New:
      return 0;
    case State.Learning:
      return 1;
    case State.Review:
      return 2;
    case State.Relearning:
      return 3;
  }
}

/** API Card → ts-fsrs 6 card input (the card id doubles as the ts-fsrs cardId). */
export function toFsrsCard(card: Card): FsrsCardInput {
  return {
    cardId: card.id,
    dueAt: new Date(card.dueAt),
    lastReviewAt: card.lastReviewAt ? new Date(card.lastReviewAt) : null,
    stability: card.stability,
    difficulty: card.difficulty,
    state: card.state as State,
    scheduleStatus: card.scheduleStatus,
    learningStep: card.learningStep,
    scheduledDays: card.scheduledDays,
    reps: card.reps,
    lapses: card.lapses,
  } as FsrsCardInput;
}

function iso(value: unknown): string {
  return value instanceof Date ? value.toISOString() : new Date(value as string | number).toISOString();
}

/**
 * ts-fsrs card → API Card. Identity fields (id, wordId, type, suspended, deletedAt) come from
 * `base`; `updatedAt` is set to `now` (local modification time).
 */
export function fromFsrsCard(base: Card, next: FsrsCard, now: Date = new Date()): Card {
  return {
    ...base,
    dueAt: iso(next.dueAt),
    lastReviewAt: next.lastReviewAt == null ? null : iso(next.lastReviewAt),
    stability: next.stability,
    difficulty: next.difficulty,
    state: toCardState(next.state),
    scheduleStatus: next.scheduleStatus as CardScheduleStatus,
    learningStep: next.learningStep,
    scheduledDays: next.scheduledDays,
    reps: next.reps,
    lapses: next.lapses,
    updatedAt: now.toISOString(),
  };
}

export type ScheduleResult = {
  /** The card after the review. */
  card: Card;
};

/** Applies a rating to a card (pure; does not touch storage — use submitReview from '@/sync'). */
export async function scheduleCard(card: Card, rating: ReviewRating, now: Date = new Date()): Promise<ScheduleResult> {
  const scheduler = await getScheduler();
  const result = scheduler.review({ card: toFsrsCard(card), grade: toGrade(rating), now });
  return { card: fromFsrsCard(card, result.card, now) };
}

export type RatingPreview = {
  rating: ReviewRating;
  card: Card;
  /** Milliseconds from `now` until the next due time. */
  intervalMs: number;
  /** Compact Chinese label for the rating button, e.g. "10分钟", "3天". */
  label: string;
};

/** Outcome of each rating (for showing intervals under the 重来/困难/良好/简单 buttons). */
export async function previewCard(card: Card, now: Date = new Date()): Promise<Record<ReviewRating, RatingPreview>> {
  const scheduler = await getScheduler();
  const out = {} as Record<ReviewRating, RatingPreview>;
  for (const item of scheduler.preview({ card: toFsrsCard(card), now })) {
    const rating = item.grade as ReviewRating;
    const next = fromFsrsCard(card, item.card, now);
    const intervalMs = Date.parse(next.dueAt) - now.getTime();
    out[rating] = { rating, card: next, intervalMs, label: formatIntervalZh(intervalMs) };
  }
  return out;
}

/** Probability of recall now (0..1); 0 for new cards. */
export async function retrievability(card: Card, now: Date = new Date()): Promise<number> {
  if (card.state === 0 || !card.lastReviewAt) return 0;
  const scheduler = await getScheduler();
  const elapsed = Math.max(0, scheduler.chrono.difference(new Date(card.lastReviewAt), now));
  return scheduler.model.forgettingCurve(toFsrsCard(card) as FsrsCard, elapsed);
}

export function isNewCard(card: Card): boolean {
  return card.state === 0;
}

/** True when the card is due at `now` (new cards are always "due"; suspended never). */
export function isDue(card: Card, now: Date = new Date()): boolean {
  if (card.suspended || card.deletedAt) return false;
  return card.state === 0 || Date.parse(card.dueAt) <= now.getTime();
}
