import { useQuery } from '@tanstack/react-query';
import { router, Stack, useLocalSearchParams } from 'expo-router';
import { useState } from 'react';
import { ActivityIndicator, StyleSheet, View } from 'react-native';

import { deleteGrammarExample, getGrammar } from '@/api/client';
import { errorMessage } from '@/api/errors';
import { qk } from '@/api/queryKeys';
import type { LibraryWordStatus } from '@/api/types';
import { AppText, Button, EmptyState, ErrorView, IconButton, LevelBadge, LoadingView, Screen, SectionHeader, StatusChip, Surface, TextField } from '@/components';
import { addGrammar, invalidateGrammarQueries, removeUserGrammar, updateUserGrammar } from '@/features/grammar/actions';
import { GrammarTextBlock, HighlightedSentence } from '@/features/grammar/GrammarText';
import { gz } from '@/features/grammar/strings';
import { cardTypeLabel, zh } from '@/i18n/zh';
import { useTheme } from '@/theme';
import { confirmAction, showMessage } from '@/utils/dialogs';
import { formatRelativeTime } from '@/utils/time';

const LIBRARY_STATUSES: readonly LibraryWordStatus[] = ['learning', 'known', 'ignored'];

/** One grammar point: explanation, published examples, and — when in my library — my sentences, note, cards. */
export default function GrammarDetailScreen() {
  const params = useLocalSearchParams<{ id: string }>();
  const id = Number(params.id);
  const valid = Number.isInteger(id) && id > 0;
  const { colors } = useTheme();
  const [busy, setBusy] = useState<string | null>(null);
  const [note, setNote] = useState('');

  const query = useQuery({
    queryKey: qk.grammar.detail(id),
    queryFn: () => getGrammar(id),
    enabled: valid,
    refetchInterval: (q) => (q.state.data?.point.zhPending || q.state.data?.examples.some((e) => e.translationPending) ? 15_000 : false),
  });
  const data = query.data;
  const mine = data?.mine ?? null;

  // Reload the editor when the saved note changes (adjusted during render, not in an effect).
  const savedNote = mine ? `${mine.id}:${mine.note ?? ''}` : null;
  const [shownNote, setShownNote] = useState(savedNote);
  if (savedNote !== shownNote) {
    setShownNote(savedNote);
    setNote(mine?.note ?? '');
  }

  async function run(key: string, fn: () => Promise<unknown>) {
    setBusy(key);
    try {
      await fn();
      await query.refetch();
    } catch (e) {
      showMessage(gz.detail.title, errorMessage(e));
    } finally {
      setBusy(null);
    }
  }

  async function remove() {
    if (!mine) return;
    const ok = await confirmAction({ title: gz.detail.remove, message: gz.detail.removeConfirm, confirmLabel: zh.common.delete, destructive: true });
    if (!ok) return;
    await run('remove', () => removeUserGrammar(mine.id));
  }

  if (!valid) return <EmptyState icon="alert-circle-outline" title={gz.detail.notFound} />;
  if (query.isPending) return <LoadingView />;
  if (query.isError || !data) return <ErrorView error={query.error} onRetry={() => void query.refetch()} />;

  const { point } = data;
  return (
    <Screen scroll contentContainerStyle={styles.content}>
      <Stack.Screen options={{ title: point.pattern }} />

      <View style={styles.titleRow}>
        <AppText variant="title" style={styles.flex}>
          {point.pattern}
        </AppText>
        <LevelBadge level={point.level} size="md" />
      </View>
      {point.romaji ? (
        <AppText variant="caption" tone="muted">
          {point.romaji}
        </AppText>
      ) : null}

      {mine ? (
        <View style={styles.statusRow}>
          {LIBRARY_STATUSES.map((s) => (
            <StatusChip
              key={s}
              status={s}
              size="md"
              selected={mine.status === s}
              onPress={() => (s === mine.status ? undefined : void run(s, () => updateUserGrammar(mine.id, { status: s })))}
            />
          ))}
          {busy && busy !== 'remove' && busy !== 'note' ? <ActivityIndicator size="small" color={colors.primary} /> : null}
        </View>
      ) : (
        <View style={styles.actions}>
          <Button title={gz.sheet.add} icon="add-circle-outline" onPress={() => void run('add', () => addGrammar(point.id))} loading={busy === 'add'} style={styles.flex} />
          <Button
            title={zh.status.known}
            variant="secondary"
            loading={busy === 'known'}
            onPress={() => void run('known', async () => updateUserGrammar((await addGrammar(point.id)).id, { status: 'known' }))}
          />
        </View>
      )}

      {!point.detectable ? (
        <AppText variant="caption" tone="muted">
          {gz.notDetectable}
        </AppText>
      ) : null}

      <Surface style={styles.card}>
        <GrammarTextBlock label={gz.sheet.meaning} text={point.meaning} pending={point.zhPending} />
        <GrammarTextBlock label={gz.sheet.formation} text={point.formation} pending={point.zhPending} />
        <GrammarTextBlock label={gz.sheet.explanation} text={point.explanation} pending={point.zhPending} />
      </Surface>

      {mine ? (
        <>
          <SectionHeader title={gz.detail.myExamples} />
          {data.examples.length === 0 ? (
            <AppText variant="caption" tone="muted">
              {gz.card.noSentence}
            </AppText>
          ) : (
            data.examples.map((e) => (
              <Surface key={e.id} style={styles.example}>
                <HighlightedSentence text={e.text} spans={e.spans} level={point.level} />
                {e.translation ? (
                  <AppText variant="caption" tone="secondary">
                    {e.translation}
                  </AppText>
                ) : e.translationPending ? (
                  <AppText variant="caption" tone="muted">
                    {gz.translating}
                  </AppText>
                ) : null}
                <View style={styles.exampleActions}>
                  {e.sourceId != null ? (
                    <Button title={gz.detail.openSource} variant="ghost" size="sm" onPress={() => router.push(`/source/${e.sourceId}`)} />
                  ) : null}
                  <View style={styles.flex} />
                  <IconButton
                    icon="trash-outline"
                    accessibilityLabel={zh.common.delete}
                    onPress={() =>
                      void run(`ex${e.id}`, async () => {
                        await deleteGrammarExample(e.id);
                        invalidateGrammarQueries();
                      })
                    }
                  />
                </View>
              </Surface>
            ))
          )}
        </>
      ) : null}

      <SectionHeader title={gz.detail.publishedExamples} />
      {point.examples.map((e, i) => (
        <Surface key={i} style={styles.example}>
          <HighlightedSentence text={e.ja} spans={e.spans} level={point.level} />
          {e.en ? (
            <AppText variant="caption" tone="muted">
              {e.en}
            </AppText>
          ) : null}
        </Surface>
      ))}

      {mine ? (
        <>
          <SectionHeader title={gz.detail.note} />
          <TextField value={note} onChangeText={setNote} placeholder={gz.detail.notePlaceholder} multiline textAlignVertical="top" style={styles.note} />
          <Button
            title={gz.detail.saveNote}
            variant="secondary"
            size="sm"
            disabled={note.trim() === (mine.note ?? '')}
            loading={busy === 'note'}
            onPress={() => void run('note', () => updateUserGrammar(mine.id, { note: note.trim() || null }))}
            style={styles.left}
          />

          <SectionHeader title={gz.detail.cards} />
          {data.cards.length === 0 ? (
            <AppText variant="caption" tone="muted">
              {gz.detail.noCards}
            </AppText>
          ) : (
            data.cards.map((c) => (
              <View key={c.id} style={styles.cardRow}>
                <AppText style={styles.flex}>{cardTypeLabel(c.type)}</AppText>
                <AppText variant="caption" tone="muted">
                  {c.state === 0 ? zh.status.new : formatRelativeTime(c.dueAt)}
                </AppText>
              </View>
            ))
          )}

          <Button title={gz.detail.remove} variant="ghost" icon="trash-outline" onPress={() => void remove()} loading={busy === 'remove'} style={styles.left} />
        </>
      ) : null}

      <AppText variant="caption" tone="muted">
        {gz.attribution}
      </AppText>
    </Screen>
  );
}

const styles = StyleSheet.create({
  content: { gap: 12, paddingBottom: 40 },
  flex: { flex: 1 },
  titleRow: { flexDirection: 'row', alignItems: 'center', gap: 10 },
  statusRow: { flexDirection: 'row', alignItems: 'center', gap: 8, flexWrap: 'wrap' },
  actions: { flexDirection: 'row', gap: 8, alignItems: 'center' },
  card: { gap: 12 },
  example: { gap: 4 },
  exampleActions: { flexDirection: 'row', alignItems: 'center' },
  note: { minHeight: 80 },
  left: { alignSelf: 'flex-start' },
  cardRow: { flexDirection: 'row', alignItems: 'center', gap: 8, paddingVertical: 4 },
});
