import { useQuery } from '@tanstack/react-query';

import { qk } from '@/api/queryKeys';
import { getReviewCounts, type CardFilter } from '@/db';
import { useSession, useSettings } from '@/state/session';

/**
 * Due / new card counts from the local database (works offline). Refreshed after each sync,
 * after submitReview/undoReview and every minute.
 */
export function useLocalReviewCounts(filter: CardFilter = {}) {
  const { dailyNewLimit, dailyNewGrammarLimit } = useSettings();
  const signedIn = useSession((s) => s.status === 'signedIn');
  return useQuery({
    queryKey: [...qk.reviews.localCounts, filter, dailyNewLimit, dailyNewGrammarLimit],
    queryFn: () => getReviewCounts({ ...filter, dailyNewLimit, dailyNewGrammarLimit }),
    enabled: signedIn,
    staleTime: 0,
    refetchInterval: 60_000,
    networkMode: 'always',
  });
}
