import type { CardFilter } from '@/db';
import type { CardType, JlptLevel, PosCategory } from '@/api/types';
import { usePref } from '@/state';

/** Review scope chosen on the review tab and used by the session (stored per device). */
export type ReviewFilter = {
  /** Only word cards or only grammar cards (default both). */
  subject?: 'word' | 'grammar';
  pos?: PosCategory;
  level?: JlptLevel;
  tag?: string;
  sourceId?: number;
  /** Empty / undefined = all card types. */
  types?: CardType[];
};

export const REVIEW_FILTER_PREF = 'review.filter';
export const REVIEW_AUTOPLAY_PREF = 'review.autoplay';

export function useReviewFilter() {
  return usePref<ReviewFilter>(REVIEW_FILTER_PREF, {});
}

export function toCardFilter(f: ReviewFilter): CardFilter {
  return {
    ...(f.subject ? { subject: f.subject } : {}),
    ...(f.pos ? { pos: f.pos } : {}),
    ...(f.level ? { level: f.level } : {}),
    ...(f.tag ? { tag: f.tag } : {}),
    ...(f.sourceId != null ? { sourceId: f.sourceId } : {}),
    ...(f.types && f.types.length ? { types: f.types } : {}),
  };
}

export function filterCount(f: ReviewFilter): number {
  return [f.subject, f.pos, f.level, f.tag, f.sourceId, f.types && f.types.length ? f.types : undefined].filter((v) => v != null).length;
}
