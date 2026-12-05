import { useQuery } from '@tanstack/react-query';
import { router } from 'expo-router';
import { useState } from 'react';
import { ActivityIndicator, StyleSheet, View } from 'react-native';

import { getGrammar } from '@/api/client';
import { errorMessage } from '@/api/errors';
import { qk } from '@/api/queryKeys';
import type { GrammarHit, LibraryWordStatus, Sentence, WordStatus } from '@/api/types';
import { AppText, Button, Chip, LevelBadge, Sheet, StatusChip } from '@/components';
import { addGrammar, updateUserGrammar } from '@/features/grammar/actions';
import { GrammarTextBlock, HighlightedSentence } from '@/features/grammar/GrammarText';
import { relativeSpans } from '@/features/grammar/spans';
import { gz } from '@/features/grammar/strings';
import { zh } from '@/i18n/zh';
import { useTheme } from '@/theme';

const LIBRARY_STATUSES: readonly LibraryWordStatus[] = ['learning', 'known', 'ignored'];

export type GrammarPick = {
  /** Candidates at the tapped place (usually one). */
  hits: GrammarHit[];
  /** The sentence they were found in (null when opened from elsewhere). */
  sentence: Sentence | null;
};

/**
 * Bottom sheet for a grammar point found in the text: pattern, level, meaning (AI-translated
 * Chinese, English original on demand), formation, this sentence and published examples, and
 * adding it to the grammar library with the sentence as an example, or changing its status.
 */
export default function GrammarSheet(props: { pick: GrammarPick | null; sourceId: number | null; onClose(): void; onChanged(): void }) {
  const { pick, sourceId, onClose, onChanged } = props;
  const { colors } = useTheme();
  const [index, setIndex] = useState(0);
  const [busy, setBusy] = useState<WordStatus | 'add' | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [local, setLocal] = useState<{ status: WordStatus; userGrammarId: number | null } | null>(null);
  // Start fresh for every new pick (state adjusted during render, not in an effect).
  const [shownPick, setShownPick] = useState(pick);
  if (pick !== shownPick) {
    setShownPick(pick);
    setIndex(0);
    setBusy(null);
    setError(null);
    setLocal(null);
  }

  const hit = pick?.hits[Math.min(index, (pick?.hits.length ?? 1) - 1)] ?? null;
  const detail = useQuery({
    queryKey: qk.grammar.detail(hit?.grammarId ?? 0),
    queryFn: () => getGrammar(hit!.grammarId),
    enabled: hit != null,
    staleTime: 60_000,
    refetchInterval: (q) => (q.state.data?.point.zhPending ? 15_000 : false),
  });

  const status: WordStatus = local?.status ?? detail.data?.mine?.status ?? hit?.status ?? 'new';
  const userGrammarId = local?.userGrammarId ?? detail.data?.mine?.id ?? hit?.userGrammarId ?? null;
  const sentence = pick?.sentence ?? null;
  const sentenceSpans = sentence && hit && hit.spans.length ? relativeSpans(hit.spans, sentence.start) : [];

  async function add(target: LibraryWordStatus) {
    if (!hit) return;
    setBusy(target === 'learning' ? 'add' : target);
    setError(null);
    try {
      let row = await addGrammar(hit.grammarId, {
        ...(sentence ? { sentence: { text: sentence.text, spans: sentenceSpans, ...(sourceId != null ? { sourceId } : {}) } } : {}),
      });
      if (target !== 'learning') row = await updateUserGrammar(row.id, { status: target });
      setLocal({ status: row.status, userGrammarId: row.id });
      onChanged();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(null);
    }
  }

  async function changeStatus(next: LibraryWordStatus) {
    if (userGrammarId == null || next === status) return;
    setBusy(next);
    setError(null);
    try {
      const row = await updateUserGrammar(userGrammarId, { status: next });
      setLocal({ status: row.status, userGrammarId: row.id });
      onChanged();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(null);
    }
  }

  function openDetail() {
    if (!hit) return;
    onClose();
    router.push(`/grammar/${hit.grammarId}`);
  }

  const point = detail.data?.point;

  return (
    <Sheet visible={pick != null} onClose={onClose} accessibilityLabel={hit?.pattern ?? gz.grammar}>
      {hit ? (
        <View style={styles.root}>
          {pick && pick.hits.length > 1 ? (
            <View style={styles.wrap}>
              {pick.hits.map((h, i) => (
                <Chip key={h.grammarId} label={h.pattern} selected={i === index} onPress={() => setIndex(i)} />
              ))}
            </View>
          ) : null}

          <View style={styles.meta}>
            <AppText variant="title" style={styles.flex}>
              {hit.pattern}
            </AppText>
            <LevelBadge level={hit.level} size="md" />
          </View>
          {point?.romaji ? (
            <AppText variant="caption" tone="muted">
              {point.romaji}
            </AppText>
          ) : null}

          {status === 'new' ? (
            <View style={styles.actions}>
              <Button
                title={gz.sheet.add}
                icon="add-circle-outline"
                onPress={() => void add('learning')}
                loading={busy === 'add'}
                disabled={busy != null}
                style={styles.flex}
              />
              <Button title={zh.status.known} variant="secondary" onPress={() => void add('known')} loading={busy === 'known'} disabled={busy != null} />
              <Button title={zh.status.ignored} variant="ghost" onPress={() => void add('ignored')} loading={busy === 'ignored'} disabled={busy != null} />
            </View>
          ) : (
            <View style={styles.statusRow}>
              {LIBRARY_STATUSES.map((s) => (
                <StatusChip key={s} status={s} size="md" selected={status === s} onPress={() => void changeStatus(s)} />
              ))}
              {busy ? <ActivityIndicator size="small" color={colors.primary} /> : null}
              <View style={styles.flex} />
              <Button title={gz.sheet.detail} variant="ghost" size="sm" onPress={openDetail} />
            </View>
          )}
          {error ? (
            <AppText tone="danger" variant="caption">
              {error}
            </AppText>
          ) : null}

          {sentence && sentenceSpans.length ? (
            <View style={styles.block}>
              <AppText variant="label" tone="secondary">
                {gz.sheet.thisSentence}
              </AppText>
              <HighlightedSentence text={sentence.text} spans={sentenceSpans} level={hit.level} />
            </View>
          ) : null}

          {detail.isPending ? (
            <ActivityIndicator style={styles.loading} color={colors.primary} />
          ) : detail.isError ? (
            <View style={styles.loading}>
              <AppText tone="danger">{errorMessage(detail.error)}</AppText>
              <Button title={zh.common.retry} variant="secondary" size="sm" onPress={() => void detail.refetch()} />
            </View>
          ) : point ? (
            <>
              <GrammarTextBlock label={gz.sheet.meaning} text={point.meaning} pending={point.zhPending} />
              <GrammarTextBlock label={gz.sheet.formation} text={point.formation} pending={point.zhPending} />
              <GrammarTextBlock label={gz.sheet.explanation} text={point.explanation} pending={point.zhPending} collapsible />
              {point.examples.length ? (
                <View style={styles.block}>
                  <AppText variant="label" tone="secondary">
                    {gz.sheet.examples}
                  </AppText>
                  {point.examples.slice(0, 3).map((e, i) => (
                    <View key={i} style={styles.example}>
                      <HighlightedSentence text={e.ja} spans={e.spans} level={point.level} />
                      {e.en ? (
                        <AppText variant="caption" tone="muted">
                          {e.en}
                        </AppText>
                      ) : null}
                    </View>
                  ))}
                </View>
              ) : null}
              <AppText variant="caption" tone="muted">
                {gz.attribution}
              </AppText>
            </>
          ) : null}
        </View>
      ) : null}
    </Sheet>
  );
}

const styles = StyleSheet.create({
  root: { gap: 10, paddingBottom: 8 },
  flex: { flex: 1 },
  wrap: { flexDirection: 'row', flexWrap: 'wrap', gap: 6 },
  meta: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  actions: { flexDirection: 'row', gap: 8, alignItems: 'center' },
  statusRow: { flexDirection: 'row', alignItems: 'center', gap: 8, flexWrap: 'wrap' },
  block: { gap: 6 },
  example: { gap: 2 },
  loading: { paddingVertical: 24, alignItems: 'center', gap: 8 },
});
