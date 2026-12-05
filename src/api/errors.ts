import type { Problem, ProblemCode } from '@/api/types';
import { zh } from '@/i18n/zh';

/** Client-side error codes in addition to the server's ProblemCode values. */
export type ClientErrorCode = 'network' | 'timeout' | 'server_url_missing' | 'server' | 'unknown';

export type ApiErrorCode = ProblemCode | ClientErrorCode;

/**
 * Every failure from src/api/client.ts is an ApiError.
 * - `status` is the HTTP status, or 0 when the request never got a response (network/timeout).
 * - `code` is the problem+json `code` when the server sent one, otherwise a ClientErrorCode.
 */
export class ApiError extends Error {
  readonly status: number;
  readonly code: ApiErrorCode | string;
  readonly problem: Problem | null;

  constructor(status: number, code: ApiErrorCode | string, message: string, problem: Problem | null = null) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
    this.code = code;
    this.problem = problem;
  }

  /** True when the device could not reach the server (offline, wrong URL, timeout). */
  get isNetworkError(): boolean {
    return this.status === 0;
  }
}

export function isApiError(e: unknown): e is ApiError {
  return e instanceof ApiError;
}

export function isNetworkError(e: unknown): boolean {
  return e instanceof ApiError && e.status === 0;
}

export function hasErrorCode(e: unknown, code: ApiErrorCode): boolean {
  return e instanceof ApiError && e.code === code;
}

function isProblem(v: unknown): v is Problem {
  return typeof v === 'object' && v !== null && 'title' in v && 'status' in v;
}

/** Builds an ApiError from a non-2xx response body (problem+json or anything else). */
export function apiErrorFromResponse(status: number, body: unknown): ApiError {
  if (isProblem(body)) {
    const code = body.code ?? defaultCodeForStatus(status);
    return new ApiError(status, code, body.detail ?? body.title, body);
  }
  const code = defaultCodeForStatus(status);
  return new ApiError(status, code, `HTTP ${status}`, null);
}

function defaultCodeForStatus(status: number): ApiErrorCode {
  if (status === 404) return 'not_found';
  if (status === 400 || status === 422) return 'validation';
  if (status >= 500) return 'server';
  return 'unknown';
}

const knownMessages: Readonly<Record<string, string>> = zh.errors;

function knownMessage(code: string): string | null {
  return Object.prototype.hasOwnProperty.call(knownMessages, code) ? (knownMessages[code] ?? null) : null;
}

/** User-facing Simplified-Chinese message for any thrown value. */
export function errorMessage(e: unknown): string {
  if (e instanceof ApiError) {
    const known = knownMessage(e.code);
    if (e.code === 'validation' && e.problem?.detail) return e.problem.detail;
    if (known) return known;
    if (e.problem?.detail) return e.problem.detail;
    if (e.problem?.title) return e.problem.title;
    return zh.errors.unknown;
  }
  if (e instanceof Error && e.message === 'invalid_server_url') return zh.auth.serverUrlInvalid;
  if (e instanceof Error) return knownMessage(e.message) ?? zh.errors.unknown;
  return zh.errors.unknown;
}
