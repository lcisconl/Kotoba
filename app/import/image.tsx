import { Image } from 'expo-image';
import { ImageManipulator, SaveFormat } from 'expo-image-manipulator';
import * as ImagePicker from 'expo-image-picker';
import { router } from 'expo-router';
import { useEffect, useRef, useState } from 'react';
import { ActivityIndicator, Platform, StyleSheet, View } from 'react-native';

import { analyzeImage, pollJob, type UploadImage } from '@/api/client';
import { errorMessage } from '@/api/errors';
import { queryClient } from '@/api/queryClient';
import { qk } from '@/api/queryKeys';
import { ANALYZE_IMAGE_MAX_BYTES, type JobStatus, type OcrMode } from '@/api/types';
import { AppText, Button, Screen, SegmentedControl, Surface, TextField } from '@/components';
import { zh } from '@/i18n/zh';
import { useTheme } from '@/theme';

const MODES = [
  { value: 'general' as const, label: zh.ocrMode.general },
  { value: 'manga' as const, label: zh.ocrMode.manga },
];

/** Long side after resizing (the server's OCR works at ≤ 2560 px; keep a little headroom). */
const MAX_SIDE = 3000;
const ACCEPTED = ['image/jpeg', 'image/png', 'image/webp'];

type Picked = { uri: string; width: number; height: number; mimeType: string; fileName?: string; file?: File; fileSize?: number };
type Phase = 'idle' | 'uploading' | JobStatus;

/**
 * Pick or take a photo, crop it (native editor), choose 普通/漫画, upload it to /analyze/image and
 * poll the OCR job; opens the reading view when the job is done.
 */
export default function ImportImageScreen() {
  const { colors } = useTheme();
  const [picked, setPicked] = useState<Picked | null>(null);
  const [mode, setMode] = useState<OcrMode>('general');
  const [title, setTitle] = useState('');
  const [phase, setPhase] = useState<Phase>('idle');
  const [error, setError] = useState<string | null>(null);
  const [preparing, setPreparing] = useState(false);
  const abortRef = useRef<AbortController | null>(null);

  useEffect(() => () => abortRef.current?.abort(), []);

  const busy = phase === 'uploading' || phase === 'queued' || phase === 'running';

  async function pick(fromCamera: boolean) {
    setError(null);
    try {
      if (fromCamera) {
        const perm = await ImagePicker.requestCameraPermissionsAsync();
        if (!perm.granted) {
          setError('没有相机权限，请在系统设置中允许 Kotoba 使用相机');
          return;
        }
      } else if (Platform.OS !== 'web') {
        const perm = await ImagePicker.requestMediaLibraryPermissionsAsync();
        if (!perm.granted) {
          setError('没有相册权限，请在系统设置中允许 Kotoba 访问照片');
          return;
        }
      }
      const options: ImagePicker.ImagePickerOptions = {
        mediaTypes: ['images'],
        allowsEditing: Platform.OS !== 'web',
        quality: 1,
        exif: false,
      };
      const result = fromCamera ? await ImagePicker.launchCameraAsync(options) : await ImagePicker.launchImageLibraryAsync(options);
      if (result.canceled || !result.assets[0]) return;
      const a = result.assets[0];
      setPreparing(true);
      setPicked(
        await prepare({
          uri: a.uri,
          width: a.width,
          height: a.height,
          mimeType: a.mimeType ?? 'image/jpeg',
          fileName: a.fileName ?? undefined,
          file: a.file,
          fileSize: a.fileSize,
        }),
      );
      setPhase('idle');
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setPreparing(false);
    }
  }

  async function rotate() {
    if (!picked) return;
    setPreparing(true);
    try {
      setPicked(await reencode(picked, 90));
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setPreparing(false);
    }
  }

  async function upload() {
    if (!picked || busy) return;
    setError(null);
    setPhase('uploading');
    const controller = new AbortController();
    abortRef.current = controller;
    try {
      const image: UploadImage = {
        uri: picked.uri,
        mimeType: picked.mimeType,
        name: picked.fileName,
        ...(Platform.OS === 'web' && picked.file ? { blob: picked.file } : {}),
      };
      const { jobId, sourceId } = await analyzeImage(image, mode, title.trim() || undefined);
      setPhase('queued');
      void queryClient.invalidateQueries({ queryKey: qk.sources.all });
      const job = await pollJob(jobId, { signal: controller.signal, onUpdate: (j) => setPhase(j.status) });
      if (job.status === 'failed') {
        setPhase('failed');
        setError(job.error ? `${zh.errors.ocr_failed}：${job.error}` : zh.errors.ocr_failed);
        return;
      }
      if (job.result) queryClient.setQueryData(qk.sources.detail(sourceId), job.result);
      void queryClient.invalidateQueries({ queryKey: qk.sources.all });
      router.replace(`/source/${sourceId}`);
    } catch (e) {
      if (controller.signal.aborted) return;
      setPhase('failed');
      setError(errorMessage(e));
    }
  }

  const statusText =
    phase === 'uploading' ? '上传中…' : phase === 'queued' ? `${zh.jobStatus.queued}…` : phase === 'running' ? `${zh.jobStatus.running}…` : null;

  return (
    <Screen scroll contentContainerStyle={styles.content}>
      <View style={styles.pickRow}>
        <Button title="从相册选择" icon="images-outline" variant="secondary" onPress={() => void pick(false)} disabled={busy} style={styles.flex} />
        <Button title="拍照" icon="camera-outline" variant="secondary" onPress={() => void pick(true)} disabled={busy} style={styles.flex} />
      </View>

      {picked ? (
        <Surface padded={false} style={styles.preview}>
          <Image
            source={{ uri: picked.uri }}
            style={{ width: '100%', aspectRatio: picked.width / Math.max(1, picked.height), maxHeight: 420 }}
            contentFit="contain"
            accessibilityLabel="已选择的图片"
          />
          <View style={styles.previewBar}>
            <AppText variant="caption" tone="muted">{`${picked.width} × ${picked.height}`}</AppText>
            <Button title="旋转" icon="refresh-outline" variant="ghost" size="sm" onPress={() => void rotate()} disabled={busy || preparing} />
          </View>
        </Surface>
      ) : (
        <Surface style={styles.placeholder}>
          {preparing ? (
            <ActivityIndicator color={colors.primary} />
          ) : (
            <AppText tone="muted" align="center">
              {Platform.OS === 'web' ? '选择一张包含日语文字的图片' : '选择或拍摄一张包含日语文字的图片，可以先裁剪到需要识别的部分'}
            </AppText>
          )}
        </Surface>
      )}

      <View style={styles.field}>
        <AppText variant="label" tone="secondary">
          识别模式
        </AppText>
        <SegmentedControl options={MODES} value={mode} onChange={setMode} />
        <AppText variant="caption" tone="muted">
          {mode === 'manga' ? '漫画模式会先找出对话气泡，适合竖排、手写风格的文字。' : '普通模式适合书页、截图、标识等印刷文字（横排或竖排）。'}
        </AppText>
      </View>

      <TextField label={zh.reading.title} placeholder={zh.reading.titlePlaceholder} value={title} onChangeText={setTitle} maxLength={200} />

      {statusText ? (
        <View style={styles.status}>
          <ActivityIndicator color={colors.primary} />
          <AppText tone="secondary">{statusText}</AppText>
        </View>
      ) : null}
      {error ? <AppText tone="danger">{error}</AppText> : null}

      <Button
        title={phase === 'failed' ? zh.common.retry : '开始识别'}
        icon="scan-outline"
        onPress={() => void upload()}
        loading={busy}
        disabled={!picked || preparing}
        fullWidth
        size="lg"
      />
    </Screen>
  );
}

/** Re-encodes images that are too large, in an unsupported format (e.g. HEIC) or of unknown size. */
async function prepare(p: Picked): Promise<Picked> {
  const tooBig = Math.max(p.width, p.height) > MAX_SIDE;
  const sizeOk = p.fileSize != null && p.fileSize <= ANALYZE_IMAGE_MAX_BYTES;
  if (!tooBig && sizeOk && ACCEPTED.includes(p.mimeType)) return p;
  if (Platform.OS === 'web' && !tooBig && ACCEPTED.includes(p.mimeType) && (p.file?.size ?? 0) <= ANALYZE_IMAGE_MAX_BYTES) return p;
  return reencode(p, 0);
}

async function reencode(p: Picked, rotateDegrees: number): Promise<Picked> {
  const ctx = ImageManipulator.manipulate(p.uri);
  if (rotateDegrees) ctx.rotate(rotateDegrees);
  const rotatedW = rotateDegrees % 180 ? p.height : p.width;
  const rotatedH = rotateDegrees % 180 ? p.width : p.height;
  const scale = Math.min(1, MAX_SIDE / Math.max(rotatedW, rotatedH));
  if (scale < 1) ctx.resize({ width: Math.round(rotatedW * scale), height: Math.round(rotatedH * scale) });
  const ref = await ctx.renderAsync();
  const out = await ref.saveAsync({ compress: 0.9, format: SaveFormat.JPEG });
  return { uri: out.uri, width: out.width, height: out.height, mimeType: 'image/jpeg', fileName: 'photo.jpg' };
}

const styles = StyleSheet.create({
  content: { gap: 16 },
  flex: { flex: 1 },
  pickRow: { flexDirection: 'row', gap: 10 },
  preview: { overflow: 'hidden' },
  previewBar: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', paddingHorizontal: 12, paddingVertical: 4 },
  placeholder: { minHeight: 180, alignItems: 'center', justifyContent: 'center' },
  field: { gap: 8 },
  status: { flexDirection: 'row', alignItems: 'center', gap: 10 },
});
