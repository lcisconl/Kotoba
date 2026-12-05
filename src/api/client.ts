import { Platform } from 'react-native';
import { File } from 'expo-file-system';

import { normalizeServerUrl } from '@/api/config';
import { ApiError } from '@/api/errors';
import { buildUrl, deviceTimeZone, httpRequest, type HttpOptions, type Query } from '@/api/http';
import {
  JOB_POLL_INTERVAL_MS,
  type AddGrammar,
  type AddWord,
  type AdminJob,
  type AdminStats,
  type AdminUser,
  type AdminUserPatch,
  type Analysis,
  type AnalyzeImageAccepted,
  type AnalyzeTextRequest,
  type AnalyzeUrlRequest,
  type AuthResult,
  type ChangePasswordRequest,
  type CreateInviteRequest,
  type DeviceSession,
  type DictEntry,
  type DueQuery,
  type DueResponse,
  type Example,
  type ExamplePatch,
  type GrammarDetail,
  type GrammarExample,
  type GrammarListItem,
  type GrammarQuery,
  type Health,
  type Invite,
  type Job,
  type JobStatus,
  type JlptLevel,
  type JlptListLevel,
  type LevelProgress,
  type LevelWord,
  type LevelWordsQuery,
  type LoginRequest,
  type LookupQuery,
  type LookupResult,
  type MarkKnownResult,
  type SentenceExplanation,
  type UserGrammar,
  type UserGrammarPatch,
  type NewExample,
  type OcrMode,
  type Paged,
  type RegisterRequest,
  type SourceSummary,
  type SourcesQuery,
  type Stats,
  type SyncRequest,
  type SyncResponse,
  type TtsVoice,
  type User,
  type UserSettings,
  type Word,
  type WordDetail,
  type WordPatch,
  type WordsQuery,
} from '@/api/types';
import { getValidAccessToken, refreshAccessToken } from '@/auth/tokens';

export { ApiError, errorMessage, hasErrorCode, isApiError, isNetworkError } from '@/api/errors';

// =============================================================================================
// Core authenticated request
// =============================================================================================

export type RequestOptions = HttpOptions & {
  /** Default true. false = no Authorization header (auth endpoints, /health). */
  auth?: boolean;
};

function withAuth(opts: HttpOptions, token: string): HttpOptions {
  return { ...opts, headers: { ...opts.headers, Authorization: `Bearer ${token}` } };
}

/** A 401 that a token refresh can fix (expired/unknown access token, not e.g. a wrong password). */
function isRefreshable401(e: unknown): boolean {
  return e instanceof ApiError && e.status === 401 && (e.code === 'token_expired' || e.code === 'unknown');
}

/**
 * Sends a request with `Authorization: Bearer <access token>`. The token is refreshed up front
 * when it is about to expire, and on a 401 `token_expired` the request is retried once after a
 * single-flight refresh (concurrent 401s share one /auth/refresh call). Rejects with ApiError.
 */
export async function request<T>(method: string, path: string, opts: RequestOptions = {}): Promise<T> {
  const { auth = true, ...http } = opts;
  if (!auth) return httpRequest<T>(method, path, http);
  const token = await getValidAccessToken();
  try {
    return await httpRequest<T>(method, path, withAuth(http, token));
  } catch (e) {
    if (isRefreshable401(e)) {
      const fresh = await refreshAccessToken(token);
      return httpRequest<T>(method, path, withAuth(http, fresh));
    }
    throw e;
  }
}

/** Authorization header for the current session (refreshing first if needed). */
export async function getAuthHeaders(): Promise<Record<string, string>> {
  const token = await getValidAccessToken();
  return { Authorization: `Bearer ${token}` };
}

/**
 * Absolute URL + auth headers for a binary GET endpoint. Native image/audio components accept
 * `{ uri, headers }` sources (expo-image, expo-audio). On web, use `fetchBlob` instead because
 * browsers cannot attach headers to <img>/<audio>.
 */
export async function authedSource(path: string, query?: Query): Promise<{ uri: string; headers: Record<string, string> }> {
  return { uri: buildUrl(path, query), headers: await getAuthHeaders() };
}

/** Authenticated GET returning a Blob (works on web and native). */
export function fetchBlob(path: string, query?: Query, signal?: AbortSignal): Promise<Blob> {
  return request<Blob>('GET', path, { query, signal, responseType: 'blob', timeoutMs: 120_000 });
}

/**
 * Native only: downloads an authenticated GET endpoint into `destination` (overwriting it).
 * Retries once after refreshing the token if the server answers 401.
 */
export async function downloadToFile(path: string, destination: File, query?: Query): Promise<File> {
  if (Platform.OS === 'web') throw new Error('downloadToFile is not available on web; use fetchBlob');
  const url = buildUrl(path, query);
  const attempt = (token: string) =>
    File.downloadFileAsync(url, destination, {
      headers: { Authorization: `Bearer ${token}`, 'X-Timezone': deviceTimeZone() },
      idempotent: true,
    });
  const toApiError = (e: unknown): ApiError => {
    const msg = e instanceof Error ? e.message : String(e);
    const status = /status (\d{3})|HTTP (\d{3})/.exec(msg);
    const code = status ? Number(status[1] ?? status[2]) : 0;
    if (code === 401) return new ApiError(401, 'token_expired', msg);
    if (code === 404) return new ApiError(404, 'not_found', msg);
    if (code >= 400) return new ApiError(code, code >= 500 ? 'server' : 'unknown', msg);
    return new ApiError(0, 'network', msg);
  };
  const token = await getValidAccessToken();
  try {
    return await attempt(token);
  } catch (e) {
    const err = toApiError(e);
    if (err.status !== 401) throw err;
  }
  const fresh = await refreshAccessToken(token);
  try {
    return await attempt(fresh);
  } catch (e) {
    throw toApiError(e);
  }
}

function sleep(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted) {
      reject(new Error('aborted'));
      return;
    }
    const t = setTimeout(() => {
      signal?.removeEventListener('abort', onAbort);
      resolve();
    }, ms);
    const onAbort = () => {
      clearTimeout(t);
      reject(new Error('aborted'));
    };
    signal?.addEventListener('abort', onAbort);
  });
}

// =============================================================================================
// Health
// =============================================================================================

/** GET /health on the configured server (no auth). */
export function getHealth(): Promise<Health> {
  return request<Health>('GET', '/health', { auth: false, timeoutMs: 8000 });
}

/**
 * GET /health on an arbitrary base URL (used by the login screen before saving the URL).
 * Rejects with ApiError('network') when unreachable.
 */
export async function checkServer(baseUrlInput: string): Promise<Health> {
  const base = normalizeServerUrl(baseUrlInput);
  if (!base) throw new Error('invalid_server_url');
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 8000);
  try {
    const res = await fetch(`${base}/api/health`, { signal: controller.signal, headers: { Accept: 'application/json' } });
    if (!res.ok) throw new ApiError(res.status, 'server', `HTTP ${res.status}`);
    return (await res.json()) as Health;
  } catch (e) {
    if (e instanceof ApiError) throw e;
    throw new ApiError(0, 'network', e instanceof Error ? e.message : 'network');
  } finally {
    clearTimeout(timer);
  }
}

// =============================================================================================
// Auth (prefer the useAuth store actions for login/register/logout — they also persist tokens)
// =============================================================================================

export function register(body: RegisterRequest): Promise<AuthResult> {
  return request<AuthResult>('POST', '/auth/register', { body, auth: false });
}

export function login(body: LoginRequest): Promise<AuthResult> {
  return request<AuthResult>('POST', '/auth/login', { body, auth: false });
}

export function logout(refreshToken: string): Promise<void> {
  return request<void>('POST', '/auth/logout', { body: { refreshToken }, auth: false, responseType: 'void' });
}

export function getMe(): Promise<User> {
  return request<User>('GET', '/me');
}

export function updateSettings(patch: Partial<UserSettings>): Promise<UserSettings> {
  return request<UserSettings>('PATCH', '/me/settings', { body: patch });
}

export function changePassword(body: ChangePasswordRequest): Promise<void> {
  return request<void>('POST', '/me/password', { body, responseType: 'void' });
}

export function listSessions(): Promise<DeviceSession[]> {
  return request<DeviceSession[]>('GET', '/me/sessions');
}

export function revokeSession(id: number): Promise<void> {
  return request<void>('DELETE', `/me/sessions/${id}`, { responseType: 'void' });
}

// =============================================================================================
// Analyze & sources
// =============================================================================================

export function analyzeText(body: AnalyzeTextRequest): Promise<Analysis> {
  return request<Analysis>('POST', '/analyze/text', { body, timeoutMs: 120_000 });
}

export function analyzeUrl(body: AnalyzeUrlRequest): Promise<Analysis> {
  return request<Analysis>('POST', '/analyze/url', { body, timeoutMs: 120_000 });
}

export type UploadImage = {
  /** file://, content://, blob: or data: URI (e.g. from expo-image-picker / expo-image-manipulator). */
  uri: string;
  /** File name sent in the multipart part; default derived from mimeType. */
  name?: string;
  /** image/jpeg | image/png | image/webp; default image/jpeg. */
  mimeType?: string;
  /** Web only: the image data itself (e.g. a File from an <input type="file">); `uri` is then ignored. */
  blob?: Blob;
};

/** POST /analyze/image (multipart). Returns 202 `{ jobId, sourceId }`; then use `pollJob`. */
export async function analyzeImage(image: UploadImage, mode: OcrMode, title?: string): Promise<AnalyzeImageAccepted> {
  const mimeType = image.mimeType ?? 'image/jpeg';
  const ext = mimeType === 'image/png' ? 'png' : mimeType === 'image/webp' ? 'webp' : 'jpg';
  const name = image.name ?? `upload.${ext}`;
  const form = new FormData();
  if (Platform.OS === 'web') {
    const blob = image.blob ?? (await (await fetch(image.uri)).blob());
    form.append('file', blob, name);
  } else {
    // React Native's FormData accepts { uri, name, type } file parts.
    form.append('file', { uri: image.uri, name, type: mimeType } as unknown as Blob);
  }
  form.append('mode', mode);
  if (title) form.append('title', title);
  return request<AnalyzeImageAccepted>('POST', '/analyze/image', { formData: form, timeoutMs: 180_000 });
}

export function getJob(id: number, signal?: AbortSignal): Promise<Job> {
  return request<Job>('GET', `/jobs/${id}`, { signal });
}

export type PollJobOptions = {
  signal?: AbortSignal;
  /** Called after every poll (including the final one). */
  onUpdate?: (job: Job) => void;
  /** Default 1500 ms (contract). */
  intervalMs?: number;
};

const TERMINAL_JOB_STATUSES: readonly JobStatus[] = ['done', 'failed'];

/**
 * Polls /jobs/{id} every 1.5 s while queued/running and resolves with the finished job
 * (status 'done' or 'failed'). Tolerates up to 3 consecutive network errors.
 * Rejects with Error('aborted') when `signal` aborts.
 */
export async function pollJob(id: number, opts: PollJobOptions = {}): Promise<Job> {
  const interval = opts.intervalMs ?? JOB_POLL_INTERVAL_MS;
  let networkFailures = 0;
  for (;;) {
    try {
      const job = await getJob(id, opts.signal);
      networkFailures = 0;
      opts.onUpdate?.(job);
      if (TERMINAL_JOB_STATUSES.includes(job.status)) return job;
    } catch (e) {
      if (opts.signal?.aborted) throw new Error('aborted');
      if (e instanceof ApiError && e.status === 0 && networkFailures < 3) {
        networkFailures += 1;
      } else {
        throw e;
      }
    }
    await sleep(interval, opts.signal);
  }
}

export function listSources(query: SourcesQuery = {}): Promise<Paged<SourceSummary>> {
  return request<Paged<SourceSummary>>('GET', '/sources', { query });
}

/** Analysis re-computed with my current word statuses. */
export function getSource(id: number): Promise<Analysis> {
  return request<Analysis>('GET', `/sources/${id}`);
}

/** Path of the (auth-required) source image; use with useAuthedImageSource / authedSource. */
export function sourceImagePath(id: number): string {
  return `/sources/${id}/image`;
}

export function deleteSource(id: number): Promise<void> {
  return request<void>('DELETE', `/sources/${id}`, { responseType: 'void' });
}

// =============================================================================================
// Dictionary
// =============================================================================================

export function lookup(query: LookupQuery, signal?: AbortSignal): Promise<LookupResult> {
  return request<LookupResult>('GET', '/dict/lookup', {
    query: { lemma: query.lemma, reading: query.reading ?? undefined, generate: query.generate ? 'true' : undefined },
    signal,
  });
}

export function searchDict(q: string, limit = 20, signal?: AbortSignal): Promise<DictEntry[]> {
  return request<DictEntry[]>('GET', '/dict/search', { query: { q, limit }, signal });
}

// =============================================================================================
// Words & examples
// =============================================================================================

/** POST /words — 201 new word, 200 existing word (example appended). */
export function addWord(body: AddWord): Promise<Word> {
  return request<Word>('POST', '/words', { body });
}

export function listWords(query: WordsQuery = {}): Promise<Paged<Word>> {
  return request<Paged<Word>>('GET', '/words', { query });
}

export function getWord(id: number): Promise<WordDetail> {
  return request<WordDetail>('GET', `/words/${id}`);
}

export function updateWord(id: number, patch: WordPatch): Promise<Word> {
  return request<Word>('PATCH', `/words/${id}`, { body: patch });
}

/** Soft delete (also deletes its cards/examples). */
export function deleteWord(id: number): Promise<void> {
  return request<void>('DELETE', `/words/${id}`, { responseType: 'void' });
}

export function addExample(wordId: number, body: NewExample): Promise<Example> {
  return request<Example>('POST', `/words/${wordId}/examples`, { body });
}

export function updateExample(id: number, patch: ExamplePatch): Promise<Example> {
  return request<Example>('PATCH', `/examples/${id}`, { body: patch });
}

/** Re-runs AI translation; the returned example has translationPending = true. */
export function retranslateExample(id: number): Promise<Example> {
  return request<Example>('POST', `/examples/${id}/translate`);
}

export function deleteExample(id: number): Promise<void> {
  return request<void>('DELETE', `/examples/${id}`, { responseType: 'void' });
}

/** Marks every JLPT-list word at that level known (creates words, no cards). */
export function markLevelKnown(level: JlptLevel): Promise<MarkKnownResult> {
  return request<MarkKnownResult>('POST', '/words/mark-known', { body: { level }, timeoutMs: 120_000 });
}

// =============================================================================================
// Grammar
// =============================================================================================

export function listGrammar(query: GrammarQuery = {}): Promise<Paged<GrammarListItem>> {
  return request<Paged<GrammarListItem>>('GET', '/grammar', { query });
}

export function getGrammar(id: number): Promise<GrammarDetail> {
  return request<GrammarDetail>('GET', `/grammar/${id}`);
}

/** POST /grammar/{id}/add — 201 new, 200 existing (back to learning, sentence appended). */
export function addGrammar(id: number, body: AddGrammar = {}): Promise<UserGrammar> {
  return request<UserGrammar>('POST', `/grammar/${id}/add`, { body });
}

/** Every grammar point of the level known (no cards). */
export function markGrammarLevelKnown(level: JlptListLevel): Promise<MarkKnownResult> {
  return request<MarkKnownResult>('POST', '/grammar/mark-known', { body: { level }, timeoutMs: 60_000 });
}

export function updateUserGrammar(id: number, patch: UserGrammarPatch): Promise<UserGrammar> {
  return request<UserGrammar>('PATCH', `/user-grammar/${id}`, { body: patch });
}

/** Soft delete (also its cards and sentences). */
export function deleteUserGrammar(id: number): Promise<void> {
  return request<void>('DELETE', `/user-grammar/${id}`, { responseType: 'void' });
}

export function addGrammarExample(userGrammarId: number, body: { text: string; spans: [number, number][]; sourceId?: number }): Promise<GrammarExample> {
  return request<GrammarExample>('POST', `/user-grammar/${userGrammarId}/examples`, { body });
}

export function deleteGrammarExample(id: number): Promise<void> {
  return request<void>('DELETE', `/grammar-examples/${id}`, { responseType: 'void' });
}

/** Local-LLM grammar analysis of one sentence; post again to poll while status is pending. */
export function explainSentence(text: string): Promise<SentenceExplanation> {
  return request<SentenceExplanation>('POST', '/sentences/explain', { body: { text } });
}

// =============================================================================================
// Reviews & sync (offline review should go through src/sync + src/db instead of getDue)
// =============================================================================================

export function getDue(query: DueQuery = {}): Promise<DueResponse> {
  return request<DueResponse>('GET', '/reviews/due', { query });
}

/** Low-level /sync call; use `sync()` from '@/sync/syncEngine' in app code. */
export function postSync(body: SyncRequest): Promise<SyncResponse> {
  return request<SyncResponse>('POST', '/sync', { body, timeoutMs: 120_000 });
}

export function getStats(days = 30): Promise<Stats> {
  return request<Stats>('GET', '/reviews/stats', { query: { days } });
}

// =============================================================================================
// Levels
// =============================================================================================

export function getLevelProgress(): Promise<LevelProgress[]> {
  return request<LevelProgress[]>('GET', '/levels/progress');
}

export function getLevelWords(level: JlptListLevel, query: LevelWordsQuery = {}): Promise<Paged<LevelWord>> {
  return request<Paged<LevelWord>>('GET', `/levels/${level}/words`, { query });
}

// =============================================================================================
// Audio (binary endpoints — play them through useAudio from '@/features/audio/useAudio')
// =============================================================================================

export function ttsWordPath(wordId: number): string {
  return `/tts/word/${wordId}`;
}

export function ttsExamplePath(exampleId: number): string {
  return `/tts/example/${exampleId}`;
}

/** Path + query for /tts/text (text ≤ 200 chars). */
export function ttsTextRequest(text: string, reading?: string | null, voice?: number | null): { path: string; query: Query } {
  return { path: '/tts/text', query: { text, reading: reading ?? undefined, voice: voice ?? undefined } };
}

export function listVoices(): Promise<TtsVoice[]> {
  return request<TtsVoice[]>('GET', '/tts/voices');
}

// =============================================================================================
// Export (binary — download with downloadToFile (native) / fetchBlob (web), then share)
// =============================================================================================

export const EXPORT_PATHS = {
  csv: '/export/csv',
  anki: '/export/anki',
} as const;

export const EXPORT_FILE_NAMES = {
  csv: 'kotoba-words.csv',
  anki: 'kotoba.apkg',
} as const;

export const EXPORT_MIME_TYPES = {
  csv: 'text/csv',
  anki: 'application/octet-stream',
} as const;

// =============================================================================================
// Admin (role 'admin')
// =============================================================================================

export function listInvites(): Promise<Invite[]> {
  return request<Invite[]>('GET', '/admin/invites');
}

export function createInvite(body: CreateInviteRequest = {}): Promise<Invite> {
  return request<Invite>('POST', '/admin/invites', { body });
}

export function deleteInvite(code: string): Promise<void> {
  return request<void>('DELETE', `/admin/invites/${encodeURIComponent(code)}`, { responseType: 'void' });
}

export function listUsers(): Promise<AdminUser[]> {
  return request<AdminUser[]>('GET', '/admin/users');
}

export function updateUser(id: number, patch: AdminUserPatch): Promise<AdminUser> {
  return request<AdminUser>('PATCH', `/admin/users/${id}`, { body: patch });
}

export function listJobs(status?: JobStatus): Promise<AdminJob[]> {
  return request<AdminJob[]>('GET', '/admin/jobs', { query: { status } });
}

export function getAdminStats(): Promise<AdminStats> {
  return request<AdminStats>('GET', '/admin/stats');
}
