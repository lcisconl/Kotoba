import { Directory, File, Paths } from 'expo-file-system';
import * as Sharing from 'expo-sharing';
import { Platform } from 'react-native';

import { downloadToFile, EXPORT_FILE_NAMES, EXPORT_MIME_TYPES, EXPORT_PATHS, fetchBlob } from '@/api/client';
import type { Query } from '@/api/http';

export type DownloadAndShareOptions = {
  /** API path, e.g. '/export/csv'. */
  path: string;
  query?: Query;
  fileName: string;
  mimeType: string;
  /** Android share sheet title. */
  dialogTitle?: string;
  /** iOS Uniform Type Identifier (e.g. 'public.comma-separated-values-text'). */
  uti?: string;
};

/**
 * Downloads an authenticated file and hands it to the user:
 * native → saved in the cache directory, then the system share sheet (expo-sharing);
 * web → browser download. Rejects with ApiError on HTTP/network errors and
 * Error('sharing_unavailable') when the device cannot share files.
 */
export async function downloadAndShare(opts: DownloadAndShareOptions): Promise<void> {
  if (Platform.OS === 'web') {
    const blob = await fetchBlob(opts.path, opts.query);
    const url = URL.createObjectURL(blob);
    try {
      const a = document.createElement('a');
      a.href = url;
      a.download = opts.fileName;
      document.body.appendChild(a);
      a.click();
      a.remove();
    } finally {
      setTimeout(() => URL.revokeObjectURL(url), 30_000);
    }
    return;
  }
  const dir = new Directory(Paths.cache, 'exports');
  if (!dir.exists) dir.create({ intermediates: true, idempotent: true });
  const file = await downloadToFile(opts.path, new File(dir, opts.fileName), opts.query);
  if (!(await Sharing.isAvailableAsync())) throw new Error('sharing_unavailable');
  await Sharing.shareAsync(file.uri, { mimeType: opts.mimeType, dialogTitle: opts.dialogTitle, UTI: opts.uti });
}

/** Export my words as CSV or an Anki deck and share/download it. */
export function exportWords(kind: 'csv' | 'anki'): Promise<void> {
  return downloadAndShare({
    path: EXPORT_PATHS[kind],
    fileName: EXPORT_FILE_NAMES[kind],
    mimeType: EXPORT_MIME_TYPES[kind],
    uti: kind === 'csv' ? 'public.comma-separated-values-text' : 'public.data',
  });
}
