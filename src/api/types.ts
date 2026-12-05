/**
 * Kotoba API contract types (v1). Mirrors docs/api.md exactly — that document is the single
 * source of truth. All JSON is camelCase, timestamps are ISO-8601 UTC strings, and text offsets
 * (`start`/`end`) are UTF-16 code-unit indices (JavaScript string indices), `end` exclusive.
 */

// ---------------------------------------------------------------------------------------------
// Enumerations (runtime constants + derived types)
// ---------------------------------------------------------------------------------------------

export const POS_CATEGORIES = ['noun', 'verb', 'i_adj', 'na_adj', 'adverb', 'other'] as const;
export type PosCategory = (typeof POS_CATEGORIES)[number];

export type VerbClass = 'godan' | 'ichidan' | 'suru' | 'kuru' | null;

/** Ordered easiest → hardest. `beyond` = above N1 / not on any JLPT list. */
export const JLPT_LEVELS = ['N5', 'N4', 'N3', 'N2', 'N1', 'beyond'] as const;
export type JlptLevel = (typeof JLPT_LEVELS)[number];
/** The five real JLPT levels (used by /levels endpoints). */
export const JLPT_LIST_LEVELS = ['N5', 'N4', 'N3', 'N2', 'N1'] as const;
export type JlptListLevel = Exclude<JlptLevel, 'beyond'>;

/** 'new' = not in my library. */
export const WORD_STATUSES = ['new', 'learning', 'known', 'ignored'] as const;
export type WordStatus = (typeof WORD_STATUSES)[number];
export type LibraryWordStatus = Exclude<WordStatus, 'new'>;

/** Word card types (the user's defaultCardTypes choose among these). */
export const CARD_TYPES = ['recognition', 'recall', 'listening'] as const;
export type WordCardType = (typeof CARD_TYPES)[number];
/** Grammar card types: sentence → meaning/use, and the pattern blanked out (cloze). */
export const GRAMMAR_CARD_TYPES = ['grammar_usage', 'grammar_cloze'] as const;
export type GrammarCardType = (typeof GRAMMAR_CARD_TYPES)[number];
export type CardType = WordCardType | GrammarCardType;
export const isGrammarCardType = (t: CardType): t is GrammarCardType => t === 'grammar_usage' || t === 'grammar_cloze';

/** Image pixel coordinates, four corners clockwise from top-left. */
export type Point = [number, number];
export type Quad = [Point, Point, Point, Point];

// ---------------------------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------------------------

export type ProblemCode =
  | 'invalid_credentials'
  | 'invite_invalid'
  | 'username_taken'
  | 'token_expired'
  | 'refresh_invalid'
  | 'quota_exceeded'
  | 'not_found'
  | 'validation'
  | 'ocr_failed';

/** `application/problem+json` body. */
export type Problem = {
  type?: string;
  title: string;
  status: number;
  detail?: string;
  code?: ProblemCode | string;
};

// ---------------------------------------------------------------------------------------------
// Analysis
// ---------------------------------------------------------------------------------------------

/** `r` = hiragana reading over `t` (only on kanji runs). */
export type RubySegment = { t: string; r?: string };

export type AnalyzedToken = {
  /** Display chunk, e.g. "食べられなかった". */
  text: string;
  start: number;
  end: number;
  /** false for particles, auxiliaries, symbols, numbers. */
  clickable: boolean;
  /** "食べる" */
  lemma: string | null;
  /** Hiragana reading of lemma, "たべる". */
  reading: string | null;
  pos: PosCategory | null;
  verbClass: VerbClass;
  /** Noun that takes する (勉強). */
  suru: boolean;
  /** Proper noun (人名/地名…). */
  proper: boolean;
  /** Furigana for `text`. */
  ruby: RubySegment[];
  /** Present when the chunk is a merged compound; long-press splits into these. */
  parts?: AnalyzedToken[];
  jmdictId: number | null;
  level: JlptLevel | null;
  /** true = estimated from frequency/kanji, false = from the JLPT list. */
  levelEstimated: boolean;
  status: WordStatus;
  /** My word id when status != 'new'. */
  wordId: number | null;
  /** Only for image sources; one quad per OCR line the token touches. */
  boxes?: Quad[];
};

export type Sentence = {
  text: string;
  start: number;
  end: number;
  tokens: AnalyzedToken[];
  /** Grammar points detected in the sentence. */
  grammar: GrammarHit[];
};

/** A grammar point detected in a sentence (rule-based). */
export type GrammarHit = {
  grammarId: number;
  /** N5..N1 */
  level: JlptLevel;
  /** "Verb たことがある" */
  pattern: string;
  /** Offsets into the source text, one per pattern segment (あまり…ない). */
  spans: [number, number][];
  /** panel = very common/ambiguous: listed in the sentence panel only, never underlined. */
  display: 'highlight' | 'panel';
  /** Mine; 'new' = not in my grammar library. */
  status: WordStatus;
  userGrammarId: number | null;
};

export type ArticleDifficulty = {
  /** 0..1, share of clickable non-proper tokens whose word is learning/known. */
  coverage: number;
  /** Clickable non-proper tokens. */
  tokenCount: number;
  /** Token counts per level (unknown level counted as 'beyond'). */
  distribution: Record<JlptLevel, number>;
  /** Lowest level L where tokens at <= L reach 95%. */
  suggestedLevel: JlptLevel | null;
  /** Grammar hits in the text. */
  grammarCount: number;
  grammarDistribution: Record<JlptLevel, number>;
  /** Same 95% rule over grammar hits. */
  grammarSuggestedLevel: JlptLevel | null;
  /** The harder of suggestedLevel and grammarSuggestedLevel. */
  overallLevel: JlptLevel | null;
};

export type SourceType = 'text' | 'url' | 'image' | 'manual';

export type SourceSummary = {
  id: number;
  type: SourceType;
  title: string;
  createdAt: string;
  charCount: number;
  difficulty: ArticleDifficulty | null;
  hasImage: boolean;
};

export type OcrLine = { box: Quad; text: string; start: number; end: number; vertical: boolean };

export type AnalysisImage = { width: number; height: number; lines: OcrLine[] };

export type Analysis = {
  /** null when save=false. */
  source: SourceSummary | null;
  text: string;
  sentences: Sentence[];
  difficulty: ArticleDifficulty;
  /** Image sources only. */
  image?: AnalysisImage;
};

// ---------------------------------------------------------------------------------------------
// Words, examples, cards
// ---------------------------------------------------------------------------------------------

export type MeaningSource = 'custom' | 'tomoshi' | 'wiktionary' | 'ai' | 'none';

export type Meaning = {
  source: MeaningSource;
  /** Short Chinese glosses to show on cards/lists. */
  zh: string[];
  /** AI gloss queued/generating. */
  pending: boolean;
};

export type Word = {
  id: number;
  lemma: string;
  reading: string;
  pos: PosCategory;
  verbClass: VerbClass;
  suru: boolean;
  jmdictId: number | null;
  status: LibraryWordStatus;
  tags: string[];
  customMeaning: string | null;
  mnemonic: string | null;
  meaning: Meaning;
  level: JlptLevel | null;
  levelEstimated: boolean;
  /** 0..100 */
  difficultyScore: number | null;
  /** Accent positions (0 = heiban). */
  pitch: number[] | null;
  createdAt: string;
  updatedAt: string;
  deletedAt: string | null;
};

export type TranslationSource = 'custom' | 'ai' | null;

export type Example = {
  id: number;
  wordId: number;
  text: string;
  /** Offsets of `surface` within `text`. */
  surface: string;
  start: number;
  end: number;
  translation: string | null;
  translationSource: TranslationSource;
  translationPending: boolean;
  sourceId: number | null;
  updatedAt: string;
  deletedAt: string | null;
};

/** FSRS card state, ts-fsrs numbering: 0 New, 1 Learning, 2 Review, 3 Relearning. */
export type CardState = 0 | 1 | 2 | 3;

export type CardScheduleStatus = 'new' | 'learning' | 'review' | 'relearning';

/** FSRS-6 card in the exact shape of ts-fsrs 6.0.1 (id doubles as ts-fsrs cardId). */
export type Card = {
  id: number;
  /** Word cards. */
  wordId: number | null;
  /** Grammar cards (grammar_usage, grammar_cloze). */
  userGrammarId: number | null;
  type: CardType;
  dueAt: string;
  lastReviewAt: string | null;
  stability: number;
  difficulty: number;
  state: CardState;
  scheduleStatus: CardScheduleStatus;
  learningStep: number;
  scheduledDays: number;
  reps: number;
  lapses: number;
  suspended: boolean;
  updatedAt: string;
  deletedAt: string | null;
};

export type UserRole = 'admin' | 'user';

export type UserSettings = {
  /** Reading view only highlights unknown words at/above this level. */
  myLevel: JlptLevel | null;
  /** VOICEVOX style id. */
  voiceId: number;
  /** Default 20. */
  dailyNewLimit: number;
  /** Default true. */
  furiganaDefault: boolean;
  /** Default ['recognition','recall'] (word card types only). */
  defaultCardTypes: WordCardType[];
  /** New grammar cards per day (default 5), separate from dailyNewLimit. */
  dailyNewGrammarLimit: number;
  /** Reader: grammar underlines on by default (default false). */
  grammarUnderline: boolean;
};

export type User = { id: number; username: string; role: UserRole; settings: UserSettings };

export type Paged<T> = { items: T[]; nextCursor: string | null };

// ---------------------------------------------------------------------------------------------
// Auth
// ---------------------------------------------------------------------------------------------

export type AuthResult = {
  accessToken: string;
  accessTokenExpiresAt: string;
  refreshToken: string;
  user: User;
};

export type RegisterRequest = {
  inviteCode: string;
  username: string;
  password: string;
  deviceName: string;
};

export type LoginRequest = { username: string; password: string; deviceName: string };

export type RefreshRequest = { refreshToken: string };

export type ChangePasswordRequest = { oldPassword: string; newPassword: string };

export type DeviceSession = {
  id: number;
  deviceName: string;
  createdAt: string;
  lastSeenAt: string;
  current: boolean;
};

/** Username: 3–32 chars `[A-Za-z0-9_.-]`. */
export const USERNAME_PATTERN = /^[A-Za-z0-9_.-]{3,32}$/;
export const PASSWORD_MIN_LENGTH = 8;
export const PASSWORD_MAX_LENGTH = 128;

// ---------------------------------------------------------------------------------------------
// Analyze & sources
// ---------------------------------------------------------------------------------------------

/** text ≤ 50 000 chars. */
export const ANALYZE_TEXT_MAX_LENGTH = 50_000;
/** Image upload limit (jpeg/png/webp). */
export const ANALYZE_IMAGE_MAX_BYTES = 15 * 1024 * 1024;
/** Poll interval for /jobs/{id}. */
export const JOB_POLL_INTERVAL_MS = 1500;
/** Poll interval for /dict/lookup while aiGlossPending. */
export const AI_GLOSS_POLL_INTERVAL_MS = 3000;

export type AnalyzeTextRequest = { text: string; title?: string; save?: boolean };
export type AnalyzeUrlRequest = { url: string };

export type OcrMode = 'general' | 'manga';

export type AnalyzeImageAccepted = { jobId: number; sourceId: number };

export type JobType = 'ocr' | 'ai_gloss' | 'translate';
export type JobStatus = 'queued' | 'running' | 'done' | 'failed';

export type Job = {
  id: number;
  type: JobType;
  status: JobStatus;
  error: string | null;
  /** For ocr jobs when done. */
  result: Analysis | null;
  createdAt: string;
  updatedAt: string;
};

export type SourceSort = 'recent' | 'difficulty';

export type SourcesQuery = {
  sort?: SourceSort;
  type?: SourceType;
  cursor?: string | null;
  limit?: number;
};

// ---------------------------------------------------------------------------------------------
// Dictionary
// ---------------------------------------------------------------------------------------------

export type DictSense = { pos: string[]; en: string[]; zh: string[] };

export type DictEntry = {
  jmdictId: number;
  kanji: string[];
  kana: string[];
  common: boolean;
  /** zh from Tomoshi (simplified). */
  senses: DictSense[];
  /** Human-written supplement. */
  wiktionaryZh: { pos: string; glosses: string[] }[];
  pitch: number[] | null;
  level: JlptLevel | null;
  levelEstimated: boolean;
  difficultyScore: number | null;
};

export type KanjiInfo = {
  literal: string;
  on: string[];
  kun: string[];
  meanings: string[];
  grade: number | null;
  strokes: number | null;
  freq: number | null;
  jlptOld: number | null;
  radicals: string[];
};

export type TatoebaExample = { ja: string; zh: string };

export type AiGloss = { zh: string[]; createdAt: string };

export type LookupResult = {
  /** Best match first. */
  entries: DictEntry[];
  aiGloss: AiGloss | null;
  /** Server queued an AI gloss because no dictionary has a Chinese meaning. */
  aiGlossPending: boolean;
  /** Each kanji in the lemma, in order. */
  kanji: KanjiInfo[];
  /** Up to 5. */
  examples: TatoebaExample[];
};

export type LookupQuery = {
  lemma: string;
  reading?: string | null;
  /** Forces AI gloss generation for proper nouns. */
  generate?: boolean;
};

// ---------------------------------------------------------------------------------------------
// Words & examples
// ---------------------------------------------------------------------------------------------

export type ExampleSentenceInput = {
  text: string;
  surface: string;
  start: number;
  end: number;
  sourceId?: number;
};

export type AddWord = {
  lemma: string;
  reading: string;
  pos: PosCategory;
  verbClass?: VerbClass;
  suru?: boolean;
  jmdictId?: number | null;
  sentence?: ExampleSentenceInput;
  tags?: string[];
  /** Default = user's defaultCardTypes. */
  cardTypes?: WordCardType[];
};

export type WordSort = 'recent' | 'difficulty' | 'kana';

export type WordsQuery = {
  pos?: PosCategory;
  level?: JlptLevel;
  tag?: string;
  status?: LibraryWordStatus;
  sourceId?: number;
  q?: string;
  sort?: WordSort;
  cursor?: string | null;
  limit?: number;
};

export type WordPatch = {
  reading?: string;
  customMeaning?: string | null;
  mnemonic?: string | null;
  status?: LibraryWordStatus;
  tags?: string[];
  pos?: PosCategory;
  verbClass?: VerbClass;
};

export type WordDetail = { word: Word; examples: Example[]; cards: Card[]; lookup: LookupResult };

export type NewExample = {
  text: string;
  surface: string;
  start: number;
  end: number;
  sourceId?: number;
};

export type ExamplePatch = { translation: string };

export type MarkKnownResult = { created: number; updated: number };

// ---------------------------------------------------------------------------------------------
// Reviews & sync
// ---------------------------------------------------------------------------------------------

export type ReviewRating = 1 | 2 | 3 | 4;

export type DueQuery = {
  limit?: number;
  kind?: 'word' | 'grammar';
  pos?: PosCategory;
  level?: JlptLevel;
  tag?: string;
  sourceId?: number;
  types?: CardType[];
};

export type DueResponse = {
  cards: Card[];
  words: Word[];
  examples: Example[];
  dueCount: number;
  newCount: number;
  userGrammar: UserGrammar[];
  grammarPoints: GrammarPoint[];
  grammarExamples: GrammarExample[];
};

export type SyncReview = {
  /** uuid */
  clientId: string;
  cardId: number;
  rating: ReviewRating;
  reviewedAt: string;
  durationMs?: number;
};

export type SyncRequest = {
  deviceId: string;
  /** serverTime from the previous sync; null = full download. */
  since: string | null;
  reviews: SyncReview[];
};

export type SyncResponse = {
  serverTime: string;
  /** clientIds stored (duplicates are accepted idempotently). */
  accepted: string[];
  /** Changed since `since` (incl. soft-deleted). */
  words: Word[];
  examples: Example[];
  cards: Card[];
  settings: UserSettings;
  userGrammar: UserGrammar[];
  grammarExamples: GrammarExample[];
  /** Catalog entries of my library: new to the device or changed (e.g. Chinese translation ready). */
  grammarPoints: GrammarPoint[];
};

export type DailyStat = { date: string; reviews: number; again: number; newCards: number };

export type Stats = {
  daily: DailyStat[];
  /** Share of reviews with rating > 1 among Review-state cards. */
  retention: number;
  totalWords: number;
  learning: number;
  known: number;
};

// ---------------------------------------------------------------------------------------------
// Levels
// ---------------------------------------------------------------------------------------------

export type LevelProgress = {
  level: JlptListLevel;
  total: number;
  inLibrary: number;
  known: number;
  grammarTotal: number;
  grammarInLibrary: number;
  grammarKnown: number;
};

export type LevelWordsStatusFilter = 'unlearned' | 'all';

export type LevelWordsQuery = {
  status?: LevelWordsStatusFilter;
  cursor?: string | null;
  limit?: number;
};

export type LevelWord = {
  jmdictId: number;
  kanji: string | null;
  kana: string;
  zh: string[];
  freqRank: number | null;
  inLibrary: boolean;
};

// ---------------------------------------------------------------------------------------------
// Grammar
// ---------------------------------------------------------------------------------------------

/** Chinese (local-LLM translation, null until done) and the published English. */
export type GrammarText = { zh: string | null; en: string | null };

/** A grammar point of the catalog (hanabira.org, CC BY 4.0). */
export type GrammarPoint = {
  id: number;
  level: JlptLevel;
  pattern: string;
  romaji: string | null;
  meaning: GrammarText;
  explanation: GrammarText;
  formation: GrammarText;
  zhPending: boolean;
  /** Spans within ja (may be empty). */
  examples: { ja: string; en: string | null; spans: [number, number][] }[];
  /** false: never detected in articles (still learnable). */
  detectable: boolean;
  updatedAt: string;
};

export type GrammarListItem = {
  id: number;
  level: JlptLevel;
  pattern: string;
  meaningZh: string | null;
  meaningEn: string | null;
  detectable: boolean;
  status: WordStatus;
  userGrammarId: number | null;
};

export type UserGrammar = {
  id: number;
  grammarId: number;
  status: LibraryWordStatus;
  note: string | null;
  createdAt: string;
  updatedAt: string;
  deletedAt: string | null;
};

export type GrammarExample = {
  id: number;
  userGrammarId: number;
  text: string;
  /** Offsets within text. */
  spans: [number, number][];
  translation: string | null;
  translationSource: TranslationSource;
  translationPending: boolean;
  sourceId: number | null;
  updatedAt: string;
  deletedAt: string | null;
};

export type GrammarDetail = { point: GrammarPoint; mine: UserGrammar | null; examples: GrammarExample[]; cards: Card[] };

/** mine = in my grammar library (learning, known or ignored). */
export type GrammarStatusFilter = WordStatus | 'mine' | 'unlearned' | 'all';

export type GrammarQuery = {
  level?: JlptListLevel;
  status?: GrammarStatusFilter;
  q?: string;
  cursor?: string | null;
  limit?: number;
};

export type AddGrammar = {
  /** Spans relative to text. */
  sentence?: { text: string; spans: [number, number][]; sourceId?: number };
  cardTypes?: GrammarCardType[];
};

export type UserGrammarPatch = { status?: LibraryWordStatus; note?: string | null };

export type SentenceExplanation = {
  status: 'pending' | 'done' | 'failed';
  translation: string | null;
  /** Only catalog ids. */
  points: { grammarId: number; level: JlptLevel; pattern: string; note: string }[];
  error: string | null;
};

/** Max sentence length for /sentences/explain. */
export const EXPLAIN_MAX_LENGTH = 300;

// ---------------------------------------------------------------------------------------------
// Audio
// ---------------------------------------------------------------------------------------------

export type TtsVoice = { id: number; speaker: string; style: string };

/** Max length for /tts/text. */
export const TTS_TEXT_MAX_LENGTH = 200;

// ---------------------------------------------------------------------------------------------
// Admin
// ---------------------------------------------------------------------------------------------

export type Invite = {
  code: string;
  createdAt: string;
  expiresAt: string;
  maxUses: number;
  uses: number;
};

export type CreateInviteRequest = { expiresInDays?: number; maxUses?: number };

export type UserQuota = { ocrPerDay: number; storageMb: number };

export type AdminUser = {
  id: number;
  username: string;
  role: UserRole;
  disabled: boolean;
  createdAt: string;
  wordCount: number;
  ocrToday: number;
  quota: UserQuota;
};

export type AdminUserPatch = {
  role?: UserRole;
  disabled?: boolean;
  quota?: { ocrPerDay?: number; storageMb?: number };
};

/** /admin/jobs returns jobs without `result`. */
export type AdminJob = Omit<Job, 'result'>;

export type AdminStats = {
  users: number;
  words: number;
  sources: number;
  queue: Record<string, number>;
  diskMb: number;
};

// ---------------------------------------------------------------------------------------------
// Health
// ---------------------------------------------------------------------------------------------

export type Health = {
  status: 'ok';
  db: boolean;
  voicevox: boolean;
  llm: boolean;
  ocr: boolean;
};
