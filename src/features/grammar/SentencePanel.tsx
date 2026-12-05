import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { ActivityIndicator, Pressable, StyleSheet, View } from 'react-native';

import { explainSentence } from '@/api/client';
import { errorMessage } from '@/api/errors';
import { qk } from '@/api/queryKeys';
import { EXPLAIN_MAX_LENGTH, type GrammarHit, type Sentence } from '@/api/types';
import { AppText, Button, LevelBadge, Sheet, StatusChip } from '@/components';
import type { GrammarPick } from '@/features/grammar/GrammarSheet';
import { HighlightedSentence } from '@/features/grammar/GrammarText';
import { relativeSpans } from '@/features/grammar/spans';
import { gz } from '@/features/grammar/strings';
import { zh } from '@/i18n/zh';
import { useTheme } from '@/theme';

const EXPLAIN_POLL_MS = 3000;

/**
 * Sentence panel: every grammar point detected in the sentence (also the very common ones that
 * are not underlined), and an on-demand local-LLM analysis that adds a translation and points the
 * rules missed (chosen from the catalog only).
 */
export default function SentencePanel(props: { sentence: Sentence | null; onClose(): void; onPick(pick: GrammarPick): void }) {
  const { sentence, onClose, onPick } = props;
  const { colors } = useTheme();
  const [ask, setAsk] = useState(false);
  const text = sentence?.text.trim() ?? '';
  const tooLong = text.length > EXPLAIN_MAX_LENGTH;

  const [shownSentence, setShownSentence] = useState(sentence);
  if (sentence !== shownSentence) {
    setShownSentence(sentence);
    setAsk(false);
  }

  const explain = useQuery({
    queryKey: qk.grammar.explain(text),
    queryFn: () => explainSentence(text),
    enabled: ask && !!text && !tooLong,
    refetchInterval: (q) => (q.state.data?.status === 'pending' ? EXPLAIN_POLL_MS : false),
    staleTime: Infinity,
  });

  const hits = sentence?.grammar ?? [];
  const allSpans = sentence ? hits.flatMap((h) => relativeSpans(h.spans, sentence.start)) : [];
  // The sentence text may start with whitespace that `text` trimmed; AI results map back by id.
  const pickById = (grammarId: number, level: GrammarHit['level'], pattern: string): GrammarPick => {
    const detected = hits.find((h) => h.grammarId === grammarId);
    return {
      hits: [detected ?? { grammarId, level, pattern, spans: [], display: 'panel', status: 'new', userGrammarId: null }],
      sentence,
    };
  };

  const data = explain.data;
  return (
    <Sheet visible={sentence != null} onClose={onClose} accessibilityLabel={gz.reader.panelTitle}>
      {sentence ? (
        <View style={styles.root}>
          <AppText variant="label" tone="secondary">
            {gz.reader.panelTitle}
          </AppText>
          <HighlightedSentence text={sentence.text} spans={allSpans} color={colors.primary} variant="title" />

          {hits.length ? (
            <View style={styles.list}>
              {hits.map((h) => (
                <Pressable
                  key={h.grammarId}
                  onPress={() => onPick({ hits: [h], sentence })}
                  accessibilityRole="button"
                  style={({ pressed }) => [styles.row, { borderColor: colors.divider }, pressed && { backgroundColor: colors.surfaceAlt }]}
                >
                  <LevelBadge level={h.level} />
                  <AppText variant="bodyStrong" style={styles.flex}>
                    {h.pattern}
                  </AppText>
                  <StatusChip status={h.status} />
                </Pressable>
              ))}
            </View>
          ) : (
            <View style={styles.empty}>
              <AppText tone="secondary">{gz.reader.none}</AppText>
              <AppText variant="caption" tone="muted">
                {gz.reader.noneHint}
              </AppText>
            </View>
          )}

          {!ask ? (
            <Button
              title={gz.reader.aiExplain}
              icon="sparkles-outline"
              variant="secondary"
              onPress={() => setAsk(true)}
              disabled={tooLong}
            />
          ) : null}
          {tooLong ? (
            <AppText variant="caption" tone="muted">
              {gz.reader.tooLong(EXPLAIN_MAX_LENGTH)}
            </AppText>
          ) : null}

          {ask && !tooLong ? (
            explain.isPending || data?.status === 'pending' ? (
              <View style={styles.pending}>
                <ActivityIndicator color={colors.primary} />
                <AppText variant="caption" tone="muted" style={styles.flex}>
                  {gz.reader.aiExplaining}
                </AppText>
              </View>
            ) : explain.isError || data?.status === 'failed' ? (
              <View style={styles.pending}>
                <AppText tone="danger" style={styles.flex}>
                  {`${gz.reader.aiFailed}${data?.error ? `：${data.error}` : explain.error ? `：${errorMessage(explain.error)}` : ''}`}
                </AppText>
                <Button title={zh.common.retry} size="sm" variant="secondary" onPress={() => void explain.refetch()} />
              </View>
            ) : data ? (
              <View style={styles.list}>
                {data.translation ? (
                  <View style={styles.block}>
                    <AppText variant="label" tone="secondary">
                      {gz.reader.aiTranslation}
                    </AppText>
                    <AppText>{data.translation}</AppText>
                  </View>
                ) : null}
                <AppText variant="label" tone="secondary">
                  {gz.reader.aiPoints}
                </AppText>
                {data.points.length === 0 ? (
                  <AppText variant="caption" tone="muted">
                    {gz.reader.aiNoPoints}
                  </AppText>
                ) : (
                  data.points.map((p) => (
                    <Pressable
                      key={p.grammarId}
                      onPress={() => onPick(pickById(p.grammarId, p.level, p.pattern))}
                      accessibilityRole="button"
                      style={({ pressed }) => [styles.aiRow, { borderColor: colors.divider }, pressed && { backgroundColor: colors.surfaceAlt }]}
                    >
                      <View style={styles.aiHead}>
                        <LevelBadge level={p.level} />
                        <AppText variant="bodyStrong" style={styles.flex}>
                          {p.pattern}
                        </AppText>
                      </View>
                      <AppText variant="caption" tone="secondary">
                        {p.note}
                      </AppText>
                    </Pressable>
                  ))
                )}
                <AppText variant="caption" tone="muted">
                  {gz.aiTranslated}
                </AppText>
              </View>
            ) : null
          ) : null}
        </View>
      ) : null}
    </Sheet>
  );
}

const styles = StyleSheet.create({
  root: { gap: 12, paddingBottom: 8 },
  flex: { flex: 1 },
  list: { gap: 6 },
  block: { gap: 4 },
  row: { flexDirection: 'row', alignItems: 'center', gap: 8, paddingVertical: 10, paddingHorizontal: 4, borderBottomWidth: StyleSheet.hairlineWidth },
  aiRow: { gap: 4, paddingVertical: 8, paddingHorizontal: 4, borderBottomWidth: StyleSheet.hairlineWidth },
  aiHead: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  empty: { gap: 2, paddingVertical: 8 },
  pending: { flexDirection: 'row', alignItems: 'center', gap: 10, paddingVertical: 8 },
});
