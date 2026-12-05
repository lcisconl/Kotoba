import { getCalendars } from 'expo-localization';

import { apiUrl, getServerUrl } from '@/api/config';
import { ApiError, apiErrorFromResponse } from '@/api/errors';

/**
 * Low-level HTTP helper without authentication. src/api/client.ts wraps it with the bearer
 * token + refresh logic; only auth endpoints use it directly.
 */

export type QueryValue = string | number | boolean | null | undefined | readonly (string | number)[];
export type Query = Record<string, QueryValue>;

export type ResponseType = 'json' | 'text' | 'blob' | 'void';

export type HttpOptions = {
  query?: Query;
  /** JSON body (serialised with JSON.stringify). */
  body?: unknown;
  /** Multipart body; takes precedence over `body`. */
  formData?: FormData;
  headers?: Record<string, string>;
  signal?: AbortSignal;
  /** Default 'json'. 'void' ignores the body (204 etc.). */
  responseType?: ResponseType;
  /** Milliseconds; default 30 s (uploads should pass more). */
  timeoutMs?: number;
};

export const DEFAULT_TIMEOUT_MS = 30_000;

let cachedTimeZone: string | null = null;

/** IANA time zone of the device, sent as `X-Timezone` so the server counts "today" like we do. */
export function deviceTimeZone(): string {
  if (cachedTimeZone) return cachedTimeZone;
  let tz: string | null = null;
  try {
    tz = getCalendars()[0]?.timeZone ?? null;
  } catch {
    tz = null;
  }
  if (!tz) {
    try {
      tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
    } catch {
      tz = null;
    }
  }
  cachedTimeZone = tz || 'Asia/Tokyo';
  return cachedTimeZone;
}

export function buildQueryString(query: Query | undefined): string {
  if (!query) return '';
  const parts: string[] = [];
  for (const [key, value] of Object.entries(query)) {
    if (value === undefined || value === null || value === '') continue;
    const str = Array.isArray(value) ? value.join(',') : String(value);
    if (Array.isArray(value) && value.length === 0) continue;
    parts.push(`${encodeURIComponent(key)}=${encodeURIComponent(str)}`);
  }
  return parts.length ? `?${parts.join('&')}` : '';
}

/** Absolute URL for an API path plus query string. Throws `server_url_missing` if unset. */
export function buildUrl(path: string, query?: Query): string {
  return apiUrl(path) + buildQueryString(query);
}

async function readBody(res: Response): Promise<unknown> {
  const text = await res.text();
  if (!text) return null;
  try {
    return JSON.parse(text) as unknown;
  } catch {
    return text;
  }
}

/**
 * Performs one HTTP request. Resolves with the parsed body; rejects with ApiError for HTTP
 * errors (status ≥ 400) and with ApiError(status 0, 'network' | 'timeout') when no response.
 */
export async function httpRequest<T>(method: string, path: string, opts: HttpOptions = {}): Promise<T> {
  if (!getServerUrl()) {
    throw new ApiError(0, 'server_url_missing', 'server_url_missing');
  }
  const url = buildUrl(path, opts.query);
  const headers: Record<string, string> = {
    Accept: 'application/json, application/problem+json',
    'X-Timezone': deviceTimeZone(),
    ...opts.headers,
  };
  let body: BodyInit | undefined;
  if (opts.formData) {
    body = opts.formData;
  } else if (opts.body !== undefined) {
    headers['Content-Type'] = 'application/json';
    body = JSON.stringify(opts.body);
  }

  const controller = new AbortController();
  let timedOut = false;
  const timer = setTimeout(() => {
    timedOut = true;
    controller.abort();
  }, opts.timeoutMs ?? DEFAULT_TIMEOUT_MS);
  const onExternalAbort = () => controller.abort();
  if (opts.signal) {
    if (opts.signal.aborted) controller.abort();
    else opts.signal.addEventListener('abort', onExternalAbort);
  }

  let res: Response;
  try {
    res = await fetch(url, { method, headers, body, signal: controller.signal });
  } catch (e) {
    clearTimeout(timer);
    opts.signal?.removeEventListener('abort', onExternalAbort);
    if (opts.signal?.aborted) throw e;
    if (timedOut) throw new ApiError(0, 'timeout', 'timeout');
    throw new ApiError(0, 'network', e instanceof Error ? e.message : 'network');
  }

  try {
    if (!res.ok) {
      throw apiErrorFromResponse(res.status, await readBody(res));
    }
    const type = opts.responseType ?? 'json';
    if (type === 'void' || res.status === 204) return undefined as T;
    if (type === 'blob') return (await res.blob()) as T;
    if (type === 'text') return (await res.text()) as T;
    return (await readBody(res)) as T;
  } catch (e) {
    if (e instanceof ApiError) throw e;
    if (opts.signal?.aborted) throw e;
    if (timedOut) throw new ApiError(0, 'timeout', 'timeout');
    throw new ApiError(0, 'network', e instanceof Error ? e.message : 'network');
  } finally {
    clearTimeout(timer);
    opts.signal?.removeEventListener('abort', onExternalAbort);
  }
}
