import { useQuery } from '@tanstack/react-query';
import { router } from 'expo-router';
import { useEffect, useState } from 'react';
import { ActivityIndicator, StyleSheet, View } from 'react-native';

import { lookup } from '@/api/client';
import { errorMessage } from '@/api/errors';
import { qk } from '@/api/queryKeys';
import { AI_GLOSS_POLL_INTERVAL_MS, type AnalyzedToken, type GrammarHit, type LibraryWordStatus, type Sentence, type WordStatus } from '@/api/types';
import { AppText, Button, Chip, LevelBadge, RubyWord, Sheet, StatusChip } from '@/components';
import { hitsAt } from '@/features/grammar/marks';
import { gz } from '@/features/grammar/strings';
import { AudioButton } from '@/features/audio/AudioButton';
import { exampleFromToken } from '@/features/reading/look';
import { addWord, updateWord } from '@/features/words/actions';
import { DictionaryInfo } from '@/features/words/DictionaryInfo';
import { posLabel, verbClassLabel, zh } from '@/i18n/zh';
import { useTheme } from '@/theme';
import { toHiragana } from '@/utils/kana';

const LIBRARY_STATUSES: readonly LibraryWordStatus[] = ['learning', 'known', 'ignored'];

/**
 * Bottom sheet for a tapped chunk: lemma with reading, POS, level, dictionary meanings (polls
 * while an AI gloss is being generated), kanji, Tatoeba examples, pronunciation, and adding the
 * word (with the sentence as its example) or changing its status.
 */
export default function TokenSheet(props: {
  token: AnalyzedToken | null;
  sentence: Sentence | null;
  sourceId: number | null;
  onClose(): void;
  onChanged(): void;
  /** Open a grammar point the tapped chunk is part of. */
  onGrammar?(hits: GrammarHit[]): void;
  /** Open the sentence's grammar panel. */
  onSentence?(): void;
}) {
  const { token, sentence, sourceId, onClose, onChanged, onGrammar, onSentence } = props;
  const grammarHere = token && sentence ? hitsAt(sentence, token.start, token.end) : [];
  const { colors } = useTheme();
  const lemma = token?.lemma ?? token?.text ?? '';
  const reading = token?.reading ?? (token ? toHiragana(token.text) : null);
  const [generate, setGenerate] = useState(false);
  const [busy, setBusy] = useState<WordStatus | 'add' | null>(null);
  const [error, setError] = useState<string | null>(null);
  // Status after a change made in this sheet (the parent refetches the analysis in the background).
  const [local, setLocal] = useState<{ status: WordStatus; wordId: number | null } | null>(null);

  useEffect(() => {
    setGenerate(false);
    setBusy(null);
    setError(null);
    setLocal(null);
  }, [token]);

  const query = { lemma, reading, generate };
  const result = useQuery({
    queryKey: qk.dict.lookup(query),
    queryFn: ({ signal }) => lookup(query, signal),
    enabled: !!token && !!lemma,
    staleTime: 60_000,
    refetchInterval: (q) => (q.state.data?.aiGlossPending ? AI_GLOSS_POLL_INTERVAL_MS : false),
  });

  const status: WordStatus = local?.status ?? token?.status ?? 'new';
  const wordId = local?.wordId ?? token?.wordId ?? null;

  async function add(target: WordStatus) {
    if (!token) return;
    setBusy(target === 'learning' ? 'add' : target);
    setError(null);
    try {
      const entry = result.data?.entries[0];
      const word = await addWord({
        lemma,
        reading: reading ?? lemma,
        pos: token.pos ?? 'other',
        verbClass: token.verbClass,
        suru: token.suru,
        jmdictId: token.jmdictId ?? entry?.jmdictId ?? null,
        ...(sentence ? { sentence: exampleFromToken(token, sentence, sourceId) } : {}),
      });
      let finalStatus: LibraryWordStatus = word.status;
      if (target !== 'learning' && target !== 'new' && word.status !== target) {
        finalStatus = (await updateWord(word.id, { status: target })).status;
      }
      setLocal({ status: finalStatus, wordId: word.id });
      onChanged();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(null);
    }
  }

  async function changeStatus(next: LibraryWordStatus) {
    if (wordId == null || next === status) return;
    setBusy(next);
    setError(null);
    try {
      const word = await updateWord(wordId, { status: next });
      setLocal({ status: word.status, wordId: word.id });
      onChanged();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(null);
    }
  }

  function openDetail() {
    if (wordId == null) return;
    onClose();
    router.push(`/word/${wordId}`);
  }

  const data = result.data;
  const noChinese =
    !!data &&
    !data.aiGloss &&
    !data.aiGlossPending &&
    !data.entries.some((e) => e.senses.some((s) => s.zh.length) || e.wiktionaryZh.length);

  return (
    <Sheet visible={token != null} onClose={onClose} accessibilityLabel={lemma}>
      {token ? (
        <View style={styles.root}>
          <View style={styles.header}>
            <View style={styles.flex}>
              <RubyWord text={lemma} reading={reading} fontSize={30} fontWeight="600" />
              {token.text !== lemma ? (
                <AppText variant="caption" tone="muted">
                  {token.text}
                </AppText>
              ) : null}
            </View>
            <AudioButton
              target={wordId != null ? { kind: 'word', wordId, text: lemma, reading } : { kind: 'text', text: lemma, reading }}
            />
          </View>

          <View style={styles.meta}>
            <AppText variant="label" tone="secondary">
              {[posLabel(token.pos), verbClassLabel(token.verbClass), token.suru ? '可接する' : null, token.proper ? '专有名词' : null]
                .filter(Boolean)
                .join(' · ')}
            </AppText>
            <LevelBadge level={token.level} estimated={token.levelEstimated} showUnknown />
            <StatusChip status={status} />
          </View>

          {status === 'new' ? (
            <View style={styles.actions}>
              <Button
                title={zh.token.addToLibrary}
                icon="add-circle-outline"
                onPress={() => void add('learning')}
                loading={busy === 'add'}
                disabled={busy != null}
                style={styles.flex}
              />
              <Button
                title={zh.status.known}
                variant="secondary"
                onPress={() => void add('known')}
                loading={busy === 'known'}
                disabled={busy != null}
              />
              <Button
                title={zh.status.ignored}
                variant="ghost"
                onPress={() => void add('ignored')}
                loading={busy === 'ignored'}
                disabled={busy != null}
              />
            </View>
          ) : (
            <View style={styles.statusRow}>
              {LIBRARY_STATUSES.map((s) => (
                <StatusChip key={s} status={s} size="md" selected={status === s} onPress={() => void changeStatus(s)} />
              ))}
              {busy ? <ActivityIndicator size="small" color={colors.primary} /> : null}
              <View style={styles.flex} />
              <Button title={zh.token.openDetail} variant="ghost" size="sm" onPress={openDetail} />
            </View>
          )}

          {error ? (
            <AppText tone="danger" variant="caption">
              {error}
            </AppText>
          ) : null}

          {sentence && (onGrammar || onSentence) ? (
            <View style={styles.grammarRow}>
              <AppText variant="label" tone="secondary">
                {gz.grammar}
              </AppText>
              {onGrammar
                ? grammarHere.map((h) => <Chip key={h.grammarId} label={h.pattern} color={colors.level[h.level]} onPress={() => onGrammar([h])} />)
                : null}
              {onSentence ? (
                <Button title={gz.reader.panelTitle} icon="list-outline" variant="ghost" size="sm" onPress={onSentence} />
              ) : null}
            </View>
          ) : null}

          {result.isPending ? (
            <ActivityIndicator style={styles.loading} color={colors.primary} />
          ) : result.isError ? (
            <View style={styles.loading}>
              <AppText tone="danger">{errorMessage(result.error)}</AppText>
              <Button title={zh.common.retry} variant="secondary" size="sm" onPress={() => void result.refetch()} />
            </View>
          ) : data ? (
            <>
              <DictionaryInfo lookup={data} />
              {noChinese && token.proper && !generate ? (
                <Button title={zh.token.generateAi} variant="secondary" size="sm" onPress={() => setGenerate(true)} />
              ) : null}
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
  header: { flexDirection: 'row', alignItems: 'flex-end', gap: 12 },
  meta: { flexDirection: 'row', alignItems: 'center', flexWrap: 'wrap', gap: 8 },
  actions: { flexDirection: 'row', gap: 8, alignItems: 'center' },
  statusRow: { flexDirection: 'row', alignItems: 'center', gap: 8, flexWrap: 'wrap' },
  loading: { paddingVertical: 24, alignItems: 'center', gap: 8 },
  grammarRow: { flexDirection: 'row', alignItems: 'center', gap: 6, flexWrap: 'wrap' },
});
