import { Directory, File, Paths } from 'expo-file-system';
import { Platform } from 'react-native';

import { downloadToFile, fetchBlob } from '@/api/client';
import type { Query } from '@/api/http';

/**
 * Local cache for VOICEVOX wav files.
 * - Native: files under <cache>/tts (expo-file-system), downloaded with the Authorization header.
 * - Web: in-memory object URLs (LRU) of authenticated blob downloads.
 */

const WEB_CACHE_LIMIT = 64;
const webCache = new Map<string, string>();

function ttsDir(): Directory {
  const dir = new Directory(Paths.cache, 'tts');
  if (!dir.exists) dir.create({ intermediates: true, idempotent: true });
  return dir;
}

/** Short stable hash for cache file names (FNV-1a, 32-bit). */
export function hashKey(input: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < input.length; i++) {
    h ^= input.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return (h >>> 0).toString(16).padStart(8, '0');
}

function safeName(key: string): string {
  return `${key.replace(/[^A-Za-z0-9_-]/g, '_')}.wav`;
}

/** Returns a playable URI for the cached audio, downloading it first if needed. */
export async function getCachedAudioUri(key: string, path: string, query?: Query): Promise<string> {
  if (Platform.OS === 'web') {
    const hit = webCache.get(key);
    if (hit) {
      webCache.delete(key);
      webCache.set(key, hit);
      return hit;
    }
    const blob = await fetchBlob(path, query);
    const url = URL.createObjectURL(blob);
    webCache.set(key, url);
    while (webCache.size > WEB_CACHE_LIMIT) {
      const oldest = webCache.keys().next().value;
      if (oldest === undefined) break;
      const oldUrl = webCache.get(oldest);
      webCache.delete(oldest);
      if (oldUrl) URL.revokeObjectURL(oldUrl);
    }
    return url;
  }
  const file = new File(ttsDir(), safeName(key));
  if (file.exists && (file.size ?? 0) > 44) return file.uri;
  const tmp = new File(ttsDir(), `${safeName(key)}.part`);
  const downloaded = await downloadToFile(path, tmp, query);
  if (file.exists) file.delete();
  await downloaded.move(file);
  return file.uri;
}

/** True when the audio for `key` is available without network. */
export function isAudioCached(key: string): boolean {
  if (Platform.OS === 'web') return webCache.has(key);
  try {
    return new File(Paths.cache, 'tts', safeName(key)).exists;
  } catch {
    return false;
  }
}

/** Deletes all cached audio. */
export async function clearAudioCache(): Promise<void> {
  if (Platform.OS === 'web') {
    for (const url of webCache.values()) URL.revokeObjectURL(url);
    webCache.clear();
    return;
  }
  const dir = new Directory(Paths.cache, 'tts');
  if (dir.exists) dir.delete();
}

/** Size of the native audio cache in bytes (0 on web). */
export function audioCacheSize(): number {
  if (Platform.OS === 'web') return 0;
  const dir = new Directory(Paths.cache, 'tts');
  if (!dir.exists) return 0;
  return dir.size ?? 0;
}
