import { useQuery } from '@tanstack/react-query';
import { router, Stack, useLocalSearchParams } from 'expo-router';
import { useEffect, useMemo, useState } from 'react';
import { StyleSheet, View } from 'react-native';

import { addExample, getWord, updateExample } from '@/api/client';
import { errorMessage, isNetworkError } from '@/api/errors';
import { queryClient } from '@/api/queryClient';
import { qk } from '@/api/queryKeys';
import type { Card, Example, LibraryWordStatus, Word, WordDetail } from '@/api/types';
import {
  AppText,
  Button,
  Chip,
  EmptyState,
  ErrorView,
  LevelBadge,
  LoadingView,
  RubyWord,
  Screen,
  SectionHeader,
  StatusChip,
  Surface,
  TextField,
} from '@/components';
import { getStore } from '@/db';
import { AudioButton } from '@/features/audio/AudioButton';
import { ExampleItem } from '@/features/library/ExampleItem';
import { lib } from '@/features/library/strings';
import { deleteWord, updateWord } from '@/features/words/actions';
import { DictionaryInfo } from '@/features/words/DictionaryInfo';
import { cardTypeLabel, posLabel, verbClassLabel, zh } from '@/i18n/zh';
import { useTheme } from '@/theme';
import { confirmAction, showMessage } from '@/utils/dialogs';
import { isKana, toHiragana } from '@/utils/kana';
import { formatDateTime } from '@/utils/time';

const STATUSES: readonly LibraryWordStatus[] = ['learning', 'known', 'ignored'];
const POLL_MS = 3000;

type Draft = { reading: string; customMeaning: string; mnemonic: string; tags: string[] };

function draftOf(word: Word): Draft {
  return { reading: word.reading, customMeaning: word.customMeaning ?? '', mnemonic: word.mnemonic ?? '', tags: [...word.tags] };
}

/** Word detail: edit reading/meaning/mnemonic/tags/status, examples, cards, dictionary info. */
export default function WordScreen() {
  const params = useLocalSearchParams<{ id: string }>();
  const id = Number(params.id);
  const valid = Number.isInteger(id) && id > 0;

  const detail = useQuery({
    queryKey: qk.words.detail(id),
    queryFn: () => getWord(id),
    enabled: valid,
    refetchInterval: (q) => {
      const d = q.state.data;
      if (!d) return false;
      const pending = d.word.meaning.pending || d.lookup.aiGlossPending || d.examples.some((e) => e.translationPending);
      return pending ? POLL_MS : false;
    },
  });
  const offline = detail.isError && isNetworkError(detail.error);
  const local = useQuery({
    queryKey: [...qk.reviews.local, 'word', id],
    queryFn: async () => {
      const store = await getStore();
      const [word, examples, cards] = await Promise.all([store.getWord(id), store.getExamplesForWords([id]), store.getCardsForWord(id)]);
      return word ? { word, examples: examples.get(id) ?? [], cards } : null;
    },
    enabled: valid && offline,
    networkMode: 'always',
  });

  if (!valid) return <EmptyState icon="alert-circle-outline" title={lib.invalidWordId} />;
  if (detail.isPending) return <LoadingView />;
  if (offline) {
    if (local.isPending) return <LoadingView />;
    if (!local.data) return <ErrorView error={detail.error} onRetry={() => void detail.refetch()} />;
    return <WordBody word={local.data.word} examples={local.data.examples} cards={local.data.cards} lookup={null} readOnly />;
  }
  if (detail.isError) return <ErrorView error={detail.error} onRetry={() => void detail.refetch()} />;
  return <WordBody word={detail.data.word} examples={detail.data.examples} cards={detail.data.cards} lookup={detail.data.lookup} readOnly={false} />;
}

function WordBody({
  word,
  examples,
  cards,
  lookup,
  readOnly,
}: {
  word: Word;
  examples: Example[];
  cards: Card[];
  lookup: WordDetail['lookup'] | null;
  readOnly: boolean;
}) {
  const { colors } = useTheme();
  const [draft, setDraft] = useState<Draft>(() => draftOf(word));
  const [tagInput, setTagInput] = useState('');
  const [saving, setSaving] = useState(false);
  const [statusBusy, setStatusBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => setDraft(draftOf(word)), [word]);

  const dirty = useMemo(() => {
    const base = draftOf(word);
    return (
      base.reading !== draft.reading.trim() ||
      base.customMeaning !== draft.customMeaning.trim() ||
      base.mnemonic !== draft.mnemonic.trim() ||
      base.tags.join('\u0000') !== draft.tags.join('\u0000')
    );
  }, [word, draft]);

  const readingError = !draft.reading.trim()
    ? lib.readingRequired
    : [...draft.reading.trim()].every((ch) => isKana(ch) || ch === 'ー')
      ? null
      : lib.readingInvalid;

  function patchDetail(fn: (d: WordDetail) => WordDetail) {
    queryClient.setQueryData<WordDetail>(qk.words.detail(word.id), (prev) => (prev ? fn(prev) : prev));
  }

  async function save() {
    if (readingError) return;
    setSaving(true);
    setError(null);
    try {
      await updateWord(word.id, {
        reading: toHiragana(draft.reading.trim()),
        customMeaning: draft.customMeaning.trim() || null,
        mnemonic: draft.mnemonic.trim() || null,
        tags: draft.tags,
      });
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setSaving(false);
    }
  }

  async function setStatus(status: LibraryWordStatus) {
    if (status === word.status) return;
    setStatusBusy(true);
    setError(null);
    try {
      await updateWord(word.id, { status });
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setStatusBusy(false);
    }
  }

  async function remove() {
    const ok = await confirmAction({
      title: `${zh.library.deleteWord}「${word.lemma}」？`,
      message: zh.library.deleteWordConfirm,
      confirmLabel: zh.common.delete,
      destructive: true,
    });
    if (!ok) return;
    try {
      await deleteWord(word.id);
      router.back();
    } catch (e) {
      showMessage(zh.library.deleteWord, errorMessage(e));
    }
  }

  function addTag() {
    const tag = tagInput.trim().replace(/^#/, '');
    if (!tag || draft.tags.includes(tag)) {
      setTagInput('');
      return;
    }
    setDraft({ ...draft, tags: [...draft.tags, tag] });
    setTagInput('');
  }

  function onExampleChanged(prev: Example, next: Example | null) {
    patchDetail((d) => ({
      ...d,
      examples: next ? d.examples.map((e) => (e.id === prev.id ? next : e)) : d.examples.filter((e) => e.id !== prev.id),
    }));
    void getStore()
      .then((s) => (next ? s.upsertExamples([next]) : s.removeExample(prev.id)))
      .catch(() => undefined);
  }

  async function addTatoebaExample(ja: string, zhText: string) {
    try {
      let start = ja.indexOf(word.lemma);
      let surface = word.lemma;
      if (start < 0) {
        start = ja.indexOf(word.reading);
        surface = word.reading;
      }
      if (start < 0) {
        start = 0;
        surface = '';
      }
      let ex = await addExample(word.id, { text: ja, surface, start, end: start + surface.length });
      if (zhText) ex = await updateExample(ex.id, { translation: zhText });
      patchDetail((d) => ({ ...d, examples: [...d.examples.filter((e) => e.id !== ex.id), ex] }));
      void getStore().then((s) => s.upsertExamples([ex])).catch(() => undefined);
      showMessage(lib.addedAsExample);
    } catch (e) {
      showMessage(lib.addAsExample, errorMessage(e));
    }
  }

  const pitch = word.pitch?.length ? word.pitch.map((p) => `[${p}]`).join(' ') : null;

  return (
    <Screen scroll contentContainerStyle={styles.content}>
      <Stack.Screen options={{ title: word.lemma }} />
      {readOnly ? (
        <AppText variant="caption" tone="warning">
          {lib.offlineDetail}
        </AppText>
      ) : null}

      <View style={styles.head}>
        <View style={styles.flex}>
          <RubyWord text={word.lemma} reading={word.reading} fontSize={34} fontWeight="600" />
          <AppText variant="label" tone="secondary" style={styles.meta}>
            {[posLabel(word.pos), verbClassLabel(word.verbClass), word.suru ? lib.suruNoun : null, pitch ? `${lib.pitch} ${pitch}` : null]
              .filter(Boolean)
              .join(' · ')}
          </AppText>
        </View>
        <View style={styles.headSide}>
          <LevelBadge level={word.level} estimated={word.levelEstimated} size="md" showUnknown />
          <AudioButton target={{ kind: 'word', wordId: word.id, text: word.lemma, reading: word.reading }} />
        </View>
      </View>

      <Surface style={styles.meaningBox}>
        <View style={styles.rowBetween}>
          <AppText variant="label" tone="secondary">
            {lib.meaning}
          </AppText>
          <AppText variant="caption" tone="muted">
            {word.customMeaning ? zh.meaningSource.custom : zh.meaningSource[word.meaning.source]}
          </AppText>
        </View>
        <AppText variant="subheading">
          {word.customMeaning || word.meaning.zh.join('；') || (word.meaning.pending ? lib.meaningPending : zh.token.noMeaning)}
        </AppText>
      </Surface>

      <SectionHeader title={lib.status} />
      <View style={styles.wrap}>
        {STATUSES.map((s) => (
          <StatusChip key={s} status={s} size="md" selected={word.status === s} onPress={readOnly || statusBusy ? undefined : () => void setStatus(s)} />
        ))}
      </View>

      <SectionHeader title={lib.edit} />
      <TextField
        label={zh.library.reading}
        value={draft.reading}
        onChangeText={(reading) => setDraft({ ...draft, reading })}
        editable={!readOnly}
        autoCapitalize="none"
        error={draft.reading !== word.reading ? readingError : null}
      />
      <TextField
        label={zh.library.customMeaning}
        placeholder={lib.customMeaningPlaceholder}
        value={draft.customMeaning}
        onChangeText={(customMeaning) => setDraft({ ...draft, customMeaning })}
        editable={!readOnly}
        multiline
      />
      <TextField
        label={zh.library.mnemonic}
        placeholder={lib.mnemonicPlaceholder}
        value={draft.mnemonic}
        onChangeText={(mnemonic) => setDraft({ ...draft, mnemonic })}
        editable={!readOnly}
        multiline
      />
      <AppText variant="label" tone="secondary">
        {zh.library.tags}
      </AppText>
      <View style={styles.wrap}>
        {draft.tags.map((t) => (
          <Chip key={t} label={`#${t}`} icon={readOnly ? undefined : 'close'} onPress={readOnly ? undefined : () => setDraft({ ...draft, tags: draft.tags.filter((x) => x !== t) })} />
        ))}
      </View>
      {!readOnly ? (
        <TextField
          placeholder={zh.library.tagPlaceholder}
          value={tagInput}
          onChangeText={setTagInput}
          onSubmitEditing={addTag}
          returnKeyType="done"
          blurOnSubmit={false}
          autoCapitalize="none"
        />
      ) : null}
      {error ? <AppText tone="danger">{error}</AppText> : null}
      {!readOnly && dirty ? (
        <View style={styles.row}>
          <Button title={lib.discardChanges} variant="secondary" onPress={() => setDraft(draftOf(word))} style={styles.flex} />
          <Button title={lib.saveChanges} onPress={() => void save()} loading={saving} disabled={!!readingError} style={styles.flex} />
        </View>
      ) : null}

      <SectionHeader title={zh.library.examples} />
      {examples.length === 0 ? (
        <AppText tone="muted">{lib.noExamplesHint}</AppText>
      ) : (
        examples.map((ex) => <ExampleItem key={ex.id} example={ex} readOnly={readOnly} onChanged={(next) => onExampleChanged(ex, next)} />)
      )}

      <SectionHeader title={zh.library.cards} />
      {cards.filter((c) => !c.deletedAt).length === 0 ? (
        <AppText tone="muted">{lib.noCards}</AppText>
      ) : (
        cards
          .filter((c) => !c.deletedAt)
          .map((c) => (
            <View key={c.id} style={[styles.card, { borderColor: colors.divider }]}>
              <AppText variant="bodyStrong" style={styles.flex}>
                {cardTypeLabel(c.type)}
              </AppText>
              <View style={styles.cardSide}>
                <AppText variant="caption" tone="secondary">
                  {c.suspended ? lib.cardSuspended : lib.cardState[c.state]}
                </AppText>
                <AppText variant="caption" tone="muted">
                  {c.state === 0 ? '' : Date.parse(c.dueAt) <= Date.now() ? lib.cardDueNow : lib.cardDue(formatDateTime(c.dueAt))}
                </AppText>
                <AppText variant="caption" tone="muted">
                  {lib.cardReps(c.reps, c.lapses)}
                </AppText>
              </View>
            </View>
          ))
      )}

      {lookup ? (
        <>
          <SectionHeader title={lib.dictionary} />
          <DictionaryInfo lookup={lookup} onUseExample={readOnly ? undefined : (ja, zhText) => void addTatoebaExample(ja, zhText)} />
        </>
      ) : null}

      {!readOnly ? (
        <Button title={zh.library.deleteWord} variant="danger" icon="trash-outline" onPress={() => void remove()} style={styles.delete} />
      ) : null}
    </Screen>
  );
}

const styles = StyleSheet.create({
  content: { gap: 12, paddingBottom: 48 },
  flex: { flex: 1 },
  head: { flexDirection: 'row', alignItems: 'flex-end', gap: 12 },
  headSide: { alignItems: 'flex-end', gap: 8 },
  meta: { marginTop: 4 },
  meaningBox: { gap: 6 },
  rowBetween: { flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center' },
  wrap: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  row: { flexDirection: 'row', gap: 10 },
  card: { flexDirection: 'row', alignItems: 'center', paddingVertical: 8, borderBottomWidth: StyleSheet.hairlineWidth },
  cardSide: { alignItems: 'flex-end', gap: 2 },
  delete: { marginTop: 24 },
});
