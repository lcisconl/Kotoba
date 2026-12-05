import { router } from 'expo-router';
import { useState } from 'react';
import { StyleSheet, View } from 'react-native';

import { deleteExample, retranslateExample, updateExample } from '@/api/client';
import { errorMessage } from '@/api/errors';
import type { Example } from '@/api/types';
import { AppText, Button, Surface, TextField } from '@/components';
import { AudioButton } from '@/features/audio/AudioButton';
import { lib } from '@/features/library/strings';
import { zh } from '@/i18n/zh';
import { useTheme } from '@/theme';
import { confirmAction } from '@/utils/dialogs';

/** Example sentence of a word: highlighted surface, translation (edit / re-translate), audio. */
export function ExampleItem({
  example,
  readOnly,
  onChanged,
}: {
  example: Example;
  readOnly: boolean;
  onChanged: (next: Example | null) => void;
}) {
  const { colors } = useTheme();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(example.translation ?? '');
  const [busy, setBusy] = useState<'save' | 'retranslate' | 'delete' | null>(null);
  const [error, setError] = useState<string | null>(null);

  const valid = example.end > example.start && example.text.slice(example.start, example.end) === example.surface;
  const before = valid ? example.text.slice(0, example.start) : example.text;
  const middle = valid ? example.surface : '';
  const after = valid ? example.text.slice(example.end) : '';

  async function run(kind: 'save' | 'retranslate' | 'delete') {
    setBusy(kind);
    setError(null);
    try {
      if (kind === 'save') {
        onChanged(await updateExample(example.id, { translation: draft.trim() }));
        setEditing(false);
      } else if (kind === 'retranslate') {
        onChanged(await retranslateExample(example.id));
      } else {
        const ok = await confirmAction({ title: zh.library.deleteExample, message: lib.deleteExampleConfirm, confirmLabel: zh.common.delete, destructive: true });
        if (!ok) return;
        await deleteExample(example.id);
        onChanged(null);
      }
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(null);
    }
  }

  return (
    <Surface style={styles.root}>
      <View style={styles.top}>
        <AppText variant="body" style={styles.flex}>
          {before}
          {middle ? (
            <AppText variant="bodyStrong" color={colors.token.newText} style={{ backgroundColor: colors.token.newFaintBg }}>
              {middle}
            </AppText>
          ) : null}
          {after}
        </AppText>
        <AudioButton target={{ kind: 'example', exampleId: example.id, text: example.text }} showCredit={false} size={18} />
      </View>

      {editing ? (
        <View style={styles.edit}>
          <TextField value={draft} onChangeText={setDraft} placeholder={lib.translationPlaceholder} multiline autoFocus />
          <View style={styles.row}>
            <Button title={zh.common.cancel} variant="ghost" size="sm" onPress={() => setEditing(false)} />
            <Button title={zh.common.save} size="sm" onPress={() => void run('save')} loading={busy === 'save'} disabled={!draft.trim()} />
          </View>
        </View>
      ) : example.translationPending ? (
        <AppText variant="caption" tone="warning">
          {zh.library.translationPending}
        </AppText>
      ) : example.translation ? (
        <View style={styles.translation}>
          <AppText variant="body" tone="secondary">
            {example.translation}
          </AppText>
          <AppText variant="caption" tone="muted">
            {example.translationSource === 'custom' ? lib.translationCustom : example.translationSource === 'ai' ? lib.translationAi : ''}
          </AppText>
        </View>
      ) : (
        <AppText variant="caption" tone="muted">
          {lib.translationNone}
        </AppText>
      )}

      {error ? (
        <AppText variant="caption" tone="danger">
          {error}
        </AppText>
      ) : null}

      {!readOnly && !editing ? (
        <View style={styles.row}>
          <Button
            title={zh.library.editTranslation}
            variant="ghost"
            size="sm"
            onPress={() => {
              setDraft(example.translation ?? '');
              setEditing(true);
            }}
          />
          <Button
            title={zh.library.retranslate}
            variant="ghost"
            size="sm"
            onPress={() => void run('retranslate')}
            loading={busy === 'retranslate'}
            disabled={example.translationPending}
          />
          {example.sourceId != null ? (
            <Button title={lib.fromSource} variant="ghost" size="sm" onPress={() => router.push(`/source/${example.sourceId}`)} />
          ) : null}
          <View style={styles.flex} />
          <Button title={zh.common.delete} variant="ghost" size="sm" onPress={() => void run('delete')} loading={busy === 'delete'} />
        </View>
      ) : null}
    </Surface>
  );
}

const styles = StyleSheet.create({
  root: { gap: 8 },
  flex: { flex: 1 },
  top: { flexDirection: 'row', alignItems: 'flex-start', gap: 8 },
  translation: { gap: 2 },
  edit: { gap: 8 },
  row: { flexDirection: 'row', alignItems: 'center', flexWrap: 'wrap', gap: 4 },
});
