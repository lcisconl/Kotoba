import { useEffect, useState } from 'react';
import { Platform } from 'react-native';

import { authedSource, fetchBlob } from '@/api/client';

export type AuthedImageSource = { uri: string; headers?: Record<string, string> };

export type AuthedImageState = {
  /** Pass to expo-image `source` (or RN Image / react-native-svg <Image href>). Null while loading. */
  source: AuthedImageSource | null;
  loading: boolean;
  error: unknown;
};

/**
 * Image source for an auth-protected endpoint such as `sourceImagePath(id)`.
 * Native: `{ uri, headers: { Authorization } }` (expo-image sends the headers).
 * Web: browsers cannot add headers to <img>, so the bytes are fetched and exposed as a blob: URL
 * (revoked on unmount).
 */
export function useAuthedImageSource(path: string | null): AuthedImageState {
  const [state, setState] = useState<AuthedImageState>({ source: null, loading: path != null, error: null });

  useEffect(() => {
    if (!path) {
      setState({ source: null, loading: false, error: null });
      return;
    }
    let cancelled = false;
    let objectUrl: string | null = null;
    setState({ source: null, loading: true, error: null });
    const load = async () => {
      try {
        if (Platform.OS === 'web') {
          const blob = await fetchBlob(path);
          if (cancelled) return;
          objectUrl = URL.createObjectURL(blob);
          setState({ source: { uri: objectUrl }, loading: false, error: null });
        } else {
          const src = await authedSource(path);
          if (!cancelled) setState({ source: src, loading: false, error: null });
        }
      } catch (error) {
        if (!cancelled) setState({ source: null, loading: false, error });
      }
    };
    void load();
    return () => {
      cancelled = true;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [path]);

  return state;
}
