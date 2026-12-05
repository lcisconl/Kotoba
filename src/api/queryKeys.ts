import type {
  GrammarQuery,
  JlptListLevel,
  JobStatus,
  LevelWordsQuery,
  LookupQuery,
  SourcesQuery,
  WordsQuery,
} from '@/api/types';

/**
 * Shared TanStack Query keys. Use these so features can invalidate each other's data, e.g. after
 * adding a word from the reading view: `queryClient.invalidateQueries({ queryKey: qk.words.all })`
 * and `qk.sources.all`.
 */
export const qk = {
  me: ['me'] as const,
  health: ['health'] as const,
  sessions: ['me', 'sessions'] as const,

  sources: {
    all: ['sources'] as const,
    list: (query: SourcesQuery = {}) => ['sources', 'list', query] as const,
    detail: (id: number) => ['sources', 'detail', id] as const,
  },

  jobs: {
    detail: (id: number) => ['jobs', id] as const,
  },

  dict: {
    all: ['dict'] as const,
    lookup: (query: LookupQuery) => ['dict', 'lookup', query.lemma, query.reading ?? null, query.generate ?? false] as const,
    search: (q: string, limit = 20) => ['dict', 'search', q, limit] as const,
  },

  words: {
    all: ['words'] as const,
    list: (query: WordsQuery = {}) => ['words', 'list', query] as const,
    detail: (id: number) => ['words', 'detail', id] as const,
  },

  grammar: {
    all: ['grammar'] as const,
    list: (query: GrammarQuery = {}) => ['grammar', 'list', query] as const,
    detail: (id: number) => ['grammar', 'detail', id] as const,
    explain: (text: string) => ['grammar', 'explain', text] as const,
  },

  levels: {
    all: ['levels'] as const,
    progress: ['levels', 'progress'] as const,
    words: (level: JlptListLevel, query: LevelWordsQuery = {}) => ['levels', 'words', level, query] as const,
  },

  reviews: {
    all: ['reviews'] as const,
    stats: (days = 30) => ['reviews', 'stats', days] as const,
    /** Local (SQLite) review data; the sync engine invalidates this prefix after every sync. */
    local: ['reviews', 'local'] as const,
    /** Local due/new counts (useLocalReviewCounts); invalidated after each submitReview/undoReview. */
    localCounts: ['reviews', 'local', 'counts'] as const,
  },

  tts: {
    voices: ['tts', 'voices'] as const,
  },

  admin: {
    all: ['admin'] as const,
    invites: ['admin', 'invites'] as const,
    users: ['admin', 'users'] as const,
    jobs: (status?: JobStatus) => ['admin', 'jobs', status ?? 'all'] as const,
    stats: ['admin', 'stats'] as const,
  },
} as const;
