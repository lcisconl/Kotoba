import type {
  Card,
  CardType,
  Example,
  GrammarExample,
  GrammarPoint,
  JlptLevel,
  LibraryWordStatus,
  PosCategory,
  ReviewRating,
  SyncReview,
  UserGrammar,
  Word,
  WordSort,
} from '@/api/types';

/** What a card belongs to. */
export type CardSubject = 'word' | 'grammar';

/** A review log waiting to be pushed by /sync (exactly the SyncRequest.reviews item). */
export type PendingReview = SyncReview;

/** Local review history (this device only), used for daily new-card limits and local stats. */
export type ReviewHistoryEntry = {
  clientId: string;
  cardId: number;
  /** null for grammar cards. */
  wordId: number | null;
  /** Set for grammar cards. */
  userGrammarId?: number | null;
  cardType: CardType;
  rating: ReviewRating;
  reviewedAtMs: number;
  /** The card was in state New before this review. */
  wasNew: boolean;
  durationMs: number | null;
};

export type LocalWordFilter = {
  pos?: PosCategory;
  /** 'beyond' also matches words without a level. */
  level?: JlptLevel;
  tag?: string;
  status?: LibraryWordStatus;
  /** Only words with an example from this source. */
  sourceId?: number;
  /** Substring match on lemma / reading. */
  q?: string;
  sort?: WordSort;
  limit?: number;
  offset?: number;
};

/** Filters for review cards (all optional; combined with AND). pos/tag only match word cards. */
export type CardFilter = {
  /** Only word cards or only grammar cards (default both). */
  subject?: CardSubject;
  pos?: PosCategory;
  /** 'beyond' also matches words without a level. */
  level?: JlptLevel;
  tag?: string;
  /** Only cards whose word has an example from this source. */
  sourceId?: number;
  /** Card types to include (default: all). */
  types?: readonly CardType[];
  /** Word/grammar statuses whose cards are reviewed (default ['learning']). */
  wordStatuses?: readonly LibraryWordStatus[];
};

export type CardQuery = CardFilter &
  (
    | {
        /** Cards already in learning/review (state 1–3) due at or before `dueBeforeMs`, earliest first. */
        kind: 'due';
        dueBeforeMs: number;
        limit?: number;
      }
    | {
        /** Never-reviewed cards (state 0), in the order they were added. */
        kind: 'new';
        limit?: number;
      }
  );

export type ApplySyncInput = {
  /** clientIds the server stored; removed from pending_reviews. */
  accepted: readonly string[];
  words: readonly Word[];
  examples: readonly Example[];
  cards: readonly Card[];
  userGrammar?: readonly UserGrammar[];
  grammarExamples?: readonly GrammarExample[];
  grammarPoints?: readonly GrammarPoint[];
  /** true = this was a full download (since = null): replace the cached words/examples/cards/grammar. */
  full: boolean;
  /** Key/values written to sync_state in the same transaction (e.g. since, lastSyncAt). */
  state: Record<string, string>;
};

export type ApplySyncResult = {
  /** Cards not overwritten because they still have local reviews waiting to be pushed. */
  skippedCardIds: number[];
};

/**
 * Local database operations. Implemented on SQLite (native, and web when cross-origin isolated)
 * and by an in-memory fallback for browsers where expo-sqlite cannot run.
 * Rows with `deletedAt` set are removed instead of stored.
 */
export interface LocalStore {
  readonly kind: 'sqlite' | 'memory';

  // words
  upsertWords(words: readonly Word[]): Promise<void>;
  getWord(id: number): Promise<Word | null>;
  getWordsByIds(ids: readonly number[]): Promise<Map<number, Word>>;
  listWords(filter?: LocalWordFilter): Promise<Word[]>;
  listTags(): Promise<{ tag: string; count: number }[]>;
  countWordsByStatus(): Promise<Record<LibraryWordStatus, number>>;
  /** Removes a word with its cards and examples. */
  removeWord(id: number): Promise<void>;

  // examples
  upsertExamples(examples: readonly Example[]): Promise<void>;
  getExamplesForWords(wordIds: readonly number[]): Promise<Map<number, Example[]>>;
  removeExample(id: number): Promise<void>;

  // cards
  upsertCards(cards: readonly Card[]): Promise<void>;
  getCard(id: number): Promise<Card | null>;
  getCardsForWord(wordId: number): Promise<Card[]>;
  queryCards(query: CardQuery): Promise<Card[]>;
  countCards(query: CardQuery): Promise<number>;

  // grammar (the catalog entries of my library are cached for offline review)
  upsertUserGrammar(rows: readonly UserGrammar[]): Promise<void>;
  upsertGrammarPoints(points: readonly GrammarPoint[]): Promise<void>;
  upsertGrammarExamples(rows: readonly GrammarExample[]): Promise<void>;
  getUserGrammarByIds(ids: readonly number[]): Promise<Map<number, UserGrammar>>;
  getGrammarPointsByIds(ids: readonly number[]): Promise<Map<number, GrammarPoint>>;
  /** Keyed by userGrammarId, oldest first. */
  getGrammarExamplesFor(userGrammarIds: readonly number[]): Promise<Map<number, GrammarExample[]>>;
  /** Removes a library grammar point with its cards and examples. */
  removeUserGrammar(id: number): Promise<void>;

  // local reviews
  /** Atomically stores the rescheduled card, queues the review log and records history. */
  applyLocalReview(input: { card: Card; review: PendingReview; history: ReviewHistoryEntry }): Promise<void>;
  /**
   * Reverts a local review that has not been pushed yet: restores `previousCard` and deletes the
   * queued log + history. Returns false when the review was already synced (nothing changed).
   */
  undoLocalReview(input: { clientId: string; previousCard: Card }): Promise<boolean>;
  /** Oldest first. */
  listPendingReviews(limit?: number): Promise<PendingReview[]>;
  countPendingReviews(): Promise<number>;
  /** Drops queued reviews (e.g. for cards the server deleted). */
  deletePendingReviews(clientIds: readonly string[]): Promise<void>;
  /** Number of distinct cards first reviewed (state New) at or after `sinceMs` (optionally only word or grammar cards). */
  countNewCardsReviewedSince(sinceMs: number, subject?: CardSubject): Promise<number>;
  listHistorySince(sinceMs: number): Promise<ReviewHistoryEntry[]>;

  // sync
  applySync(input: ApplySyncInput): Promise<ApplySyncResult>;
  getState(key: string): Promise<string | null>;
  setState(key: string, value: string | null): Promise<void>;

  /** Deletes everything (cache, queue, history, sync state). */
  reset(): Promise<void>;
}
