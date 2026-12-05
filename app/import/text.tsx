import { router, useLocalSearchParams } from 'expo-router';
import { useState } from 'react';
import { KeyboardAvoidingView, Platform, StyleSheet, View } from 'react-native';

import { analyzeText, analyzeUrl } from '@/api/client';
import { errorMessage } from '@/api/errors';
import { queryClient } from '@/api/queryClient';
import { qk } from '@/api/queryKeys';
import { ANALYZE_TEXT_MAX_LENGTH, type Analysis } from '@/api/types';
import { AppText, Button, Screen, SegmentedControl, TextField } from '@/components';
import { zh } from '@/i18n/zh';

type Mode = 'text' | 'url';

const MODES = [
  { value: 'text' as const, label: zh.reading.importText },
  { value: 'url' as const, label: zh.reading.importUrl },
];

function looksLikeUrl(s: string): boolean {
  return /^https?:\/\/[^\s/$.?#].[^\s]*$/i.test(s.trim());
}

/** Import pasted Japanese text or a web page; opens the reading view of the new source. */
export default function ImportTextScreen() {
  const params = useLocalSearchParams<{ mode?: string }>();
  const [mode, setMode] = useState<Mode>(params.mode === 'url' ? 'url' : 'text');
  const [text, setText] = useState('');
  const [url, setUrl] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const trimmed = text.trim();
  const tooLong = text.length > ANALYZE_TEXT_MAX_LENGTH;
  const canSubmit = mode === 'text' ? trimmed.length > 0 && !tooLong : looksLikeUrl(url);

  async function submit() {
    if (!canSubmit || busy) return;
    setBusy(true);
    setError(null);
    try {
      const analysis: Analysis =
        mode === 'text'
          ? await analyzeText({ text: trimmed, save: true }) // the server titles it from the first line
          : await analyzeUrl({ url: url.trim() });
      void queryClient.invalidateQueries({ queryKey: qk.sources.all });
      const id = analysis.source?.id;
      if (id == null) throw new Error('server returned no source');
      queryClient.setQueryData(qk.sources.detail(id), analysis);
      router.replace(`/source/${id}`);
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  }

  return (
    <KeyboardAvoidingView style={styles.flex} behavior={Platform.OS === 'ios' ? 'padding' : undefined}>
      <Screen scroll contentContainerStyle={styles.content}>
        <SegmentedControl options={MODES} value={mode} onChange={setMode} />
        {mode === 'text' ? (
          <>
            <TextField
              placeholder={zh.reading.textPlaceholder}
              autoFocus
              value={text}
              onChangeText={setText}
              multiline
              textAlignVertical="top"
              style={styles.textArea}
              error={tooLong ? `最多 ${ANALYZE_TEXT_MAX_LENGTH.toLocaleString()} 字` : null}
              accessibilityLabel={zh.reading.importText}
            />
            <AppText variant="caption" tone="muted" align="right">
              {`${text.length.toLocaleString()} / ${ANALYZE_TEXT_MAX_LENGTH.toLocaleString()}`}
            </AppText>
          </>
        ) : (
          <>
            <TextField
              label={zh.reading.importUrl}
              placeholder={zh.reading.urlPlaceholder}
              value={url}
              onChangeText={setUrl}
              autoCapitalize="none"
              autoCorrect={false}
              keyboardType="url"
              returnKeyType="go"
              onSubmitEditing={() => void submit()}
              error={url.length > 0 && !looksLikeUrl(url) ? '请输入以 http:// 或 https:// 开头的网址' : null}
            />
            <AppText variant="caption" tone="muted">
              服务器会抓取网页并提取正文（例如 NHK NEWS WEB EASY）。
            </AppText>
          </>
        )}
        {error ? <AppText tone="danger">{error}</AppText> : null}
        <View style={styles.actions}>
          <Button
            title={busy ? zh.reading.analyzing : zh.reading.analyze}
            icon="sparkles-outline"
            onPress={() => void submit()}
            loading={busy}
            disabled={!canSubmit}
            fullWidth
            size="lg"
          />
        </View>
      </Screen>
    </KeyboardAvoidingView>
  );
}

const styles = StyleSheet.create({
  flex: { flex: 1 },
  content: { gap: 14 },
  textArea: { minHeight: 220, maxHeight: 420 },
  actions: { marginTop: 8 },
});
