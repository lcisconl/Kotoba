import { StorageKeys } from '@/auth/storage';
import { kv } from '@/utils/kv';

/**
 * Server base URL (the user's home NAS, e.g. http://192.168.1.10:8080).
 * Stored without trailing slash and without the `/api` suffix.
 */

let serverUrl: string | null = null;
let loaded = false;
const listeners = new Set<(url: string | null) => void>();

/**
 * Normalises user input: trims, adds `http://` when no scheme is given, strips trailing slashes
 * and a trailing `/api`. Returns null when the input cannot be a URL.
 */
export function normalizeServerUrl(input: string): string | null {
  let s = input.trim();
  if (!s) return null;
  if (!/^https?:\/\//i.test(s)) s = `http://${s}`;
  s = s.replace(/\/+$/, '').replace(/\/api$/i, '').replace(/\/+$/, '');
  try {
    const u = new URL(s);
    if (!u.hostname) return null;
  } catch {
    return null;
  }
  return s;
}

function ensureLoaded(): void {
  if (loaded) return;
  loaded = true;
  serverUrl = kv.get(StorageKeys.serverUrl);
}

/** Reads the persisted URL (synchronous storage; kept async for call-site symmetry). */
export async function loadServerUrl(): Promise<string | null> {
  ensureLoaded();
  return serverUrl;
}

export function getServerUrl(): string | null {
  ensureLoaded();
  return serverUrl;
}

/** Persists the (normalised) URL and returns it. Throws Error('invalid_server_url'). */
export async function setServerUrl(input: string): Promise<string> {
  const url = normalizeServerUrl(input);
  if (!url) throw new Error('invalid_server_url');
  ensureLoaded();
  serverUrl = url;
  kv.set(StorageKeys.serverUrl, url);
  listeners.forEach((l) => l(url));
  return url;
}

export function subscribeServerUrl(listener: (url: string | null) => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** Absolute URL for an API path such as `/sources/3` (the `/api` prefix is added here). */
export function apiUrl(path: string): string {
  const base = getServerUrl();
  if (!base) throw new Error('server_url_missing');
  const p = path.startsWith('/') ? path : `/${path}`;
  return `${base}/api${p}`;
}
