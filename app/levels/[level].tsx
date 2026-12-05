import { useInfiniteQuery, type InfiniteData } from '@tanstack/react-query';
import { router, Stack, useLocalSearchParams } from 'expo-router';
import { useMemo, useState, type ReactElement } from 'react';
import { ActivityIndicator, FlatList, StyleSheet, View } from 'react-native';

import { getLevelWords, lookup, markLevelKnown } from '@/api/client';
import { errorMessage } from '@/api/errors';
import { queryClient } from '@/api/queryClient';
import { qk } from '@/api/queryKeys';
import { JLPT_LIST_LEVELS, type JlptListLevel, type LevelWord, type LevelWordsStatusFilter, type Paged } from '@/api/types';
import { AppText, Button, EmptyState, ErrorView, LoadingView, RubyWord, Screen, SegmentedControl, Surface } from '@/components';
import { GrammarLevelList } from '@/features/grammar/GrammarLevelList';
import { gz } from '@/features/grammar/strings';
import { lib } from '@/features/library/strings';
import { usePref } from '@/state';
import { addWord, invalidateWordQueries, posFromEntry } from '@/features/words/actions';
import { zh } from '@/i18n/zh';
import { confirmAction, showMessage } from '@/utils/dialogs';

const FILTERS = [
  { value: 'unlearned' as const, label: lib.unlearned },
  { value: 'all' as const, label: lib.allWords },
];

type Mode = 'words' | 'grammar';
const MODES = [
  { value: 'words' as const, label: gz.levels.words },
  { value: 'grammar' as const, label: gz.levels.grammar },
];

/** One JLPT level: its words or its grammar points (「单词 | 语法」). */
export default function LevelScreen() {
  const params = useLocalSearchParams<{ level: string; mode?: string }>();
  const level = (JLPT_LIST_LEVELS as readonly string[]).includes(params.level ?? '') ? (params.level as JlptListLevel) : null;
  const [savedMode, setMode] = usePref<Mode>('levels.mode', 'words');
  const mode: Mode = params.mode === 'grammar' || params.mode === 'words' ? (params.mode as Mode) : savedMode;
  if (!level) return <EmptyState icon="alert-circle-outline" title={lib.invalidLevel} />;
  const switcher = (
    <SegmentedControl
      options={MODES}
      value={mode}
      onChange={(m) => {
        setMode(m);
        router.setParams({ mode: m });
      }}
    />
  );
  return (
    <Screen padded={false}>
      <Stack.Screen options={{ title: mode === 'grammar' ? `${level} ${gz.grammar}` : zh.screens.levelWords(level) }} />
      {mode === 'grammar' ? <GrammarLevelList level={level} switcher={switcher} /> : <LevelWords level={level} switcher={switcher} />}
    </Screen>
  );
}

/** Words of one JLPT level; add unlearned ones to the library or mark the whole level known. */
function LevelWords({ level: levelProp, switcher }: { level: JlptListLevel; switcher: ReactElement }) {
  const level: JlptListLevel | null = levelProp;
  const [status, setStatus] = useState<LevelWordsStatusFilter>('unlearned');
  const [adding, setAdding] = useState<ReadonlySet<number>>(new Set());
  const [marking, setMarking] = useState(false);

  const key = qk.levels.words(level ?? 'N5', { status });
  const query = useInfiniteQuery({
    queryKey: key,
    queryFn: ({ pageParam }) => getLevelWords(level ?? 'N5', { status, cursor: pageParam, limit: 50 }),
    initialPageParam: null as string | null,
    getNextPageParam: (last) => last.nextCursor,
    enabled: level != null,
  });
  const items = useMemo(() => query.data?.pages.flatMap((p) => p.items) ?? [], [query.data]);

  if (!level) return <EmptyState icon="alert-circle-outline" title={lib.invalidLevel} />;

  function markInLibrary(jmdictId: number) {
    queryClient.setQueryData<InfiniteData<Paged<LevelWord>, string | null>>(key, (prev) =>
      prev
        ? { ...prev, pages: prev.pages.map((p) => ({ ...p, items: p.items.map((w) => (w.jmdictId === jmdictId ? { ...w, inLibrary: true } : w)) })) }
        : prev,
    );
  }

  async function add(w: LevelWord) {
    setAdding((s) => new Set(s).add(w.jmdictId));
    try {
      const lemma = w.kanji ?? w.kana;
      const res = await lookup({ lemma, reading: w.kana });
      const entry = res.entries.find((e) => e.jmdictId === w.jmdictId) ?? res.entries[0];
      const info = entry ? posFromEntry(entry) : { pos: 'other' as const, verbClass: null, suru: false };
      await addWord({ lemma, reading: w.kana, pos: info.pos, verbClass: info.verbClass, suru: info.suru, jmdictId: w.jmdictId });
      markInLibrary(w.jmdictId);
    } catch (e) {
      showMessage(lib.addFailed, errorMessage(e));
    } finally {
      setAdding((s) => {
        const next = new Set(s);
        next.delete(w.jmdictId);
        return next;
      });
    }
  }

  async function markAll() {
    if (!level) return;
    const ok = await confirmAction({
      title: lib.markLevelKnownTitle(level),
      message: zh.library.markLevelKnownConfirm(level),
      confirmLabel: zh.library.markLevelKnown,
    });
    if (!ok) return;
    setMarking(true);
    try {
      const r = await markLevelKnown(level);
      invalidateWordQueries();
      showMessage(lib.markLevelKnownDoneTitle, zh.library.markLevelKnownDone(r.created, r.updated));
    } catch (e) {
      showMessage(zh.library.markLevelKnown, errorMessage(e));
    } finally {
      setMarking(false);
    }
  }

  const header = (
    <View style={styles.header}>
      {switcher}
      <SegmentedControl options={FILTERS} value={status} onChange={setStatus} />
      <Button title={zh.library.markLevelKnown} icon="checkmark-done-outline" variant="secondary" onPress={() => void markAll()} loading={marking} />
    </View>
  );

  return (
    <>
      <FlatList
        data={items}
        keyExtractor={(w) => String(w.jmdictId)}
        ListHeaderComponent={header}
        contentContainerStyle={styles.content}
        ItemSeparatorComponent={() => <View style={styles.sep} />}
        renderItem={({ item }) => <LevelWordRow word={item} adding={adding.has(item.jmdictId)} onAdd={() => void add(item)} />}
        onEndReached={() => {
          if (query.hasNextPage && !query.isFetchingNextPage) void query.fetchNextPage();
        }}
        onEndReachedThreshold={0.5}
        ListEmptyComponent={
          query.isPending ? (
            <LoadingView />
          ) : query.isError ? (
            <ErrorView error={query.error} onRetry={() => void query.refetch()} />
          ) : (
            <EmptyState icon="checkmark-circle-outline" title={status === 'unlearned' ? lib.levelEmptyUnlearned : lib.levelEmpty} />
          )
        }
        ListFooterComponent={query.isFetchingNextPage ? <ActivityIndicator style={styles.footer} /> : undefined}
      />
    </>
  );
}

function LevelWordRow({ word, adding, onAdd }: { word: LevelWord; adding: boolean; onAdd: () => void }) {
  return (
    <Surface style={styles.row}>
      <View style={styles.flex}>
        <RubyWord text={word.kanji ?? word.kana} reading={word.kanji ? word.kana : null} fontSize={20} />
        <AppText variant="caption" tone={word.zh.length ? 'secondary' : 'muted'} numberOfLines={2}>
          {word.zh.length ? word.zh.slice(0, 3).join('；') : zh.token.noMeaning}
        </AppText>
        {word.freqRank != null ? (
          <AppText variant="caption" tone="muted">
            {lib.freqRank(word.freqRank)}
          </AppText>
        ) : null}
      </View>
      {word.inLibrary ? (
        <AppText variant="caption" tone="success">
          {lib.inLibrary}
        </AppText>
      ) : (
        <Button title={adding ? lib.adding : lib.addWord} size="sm" variant="secondary" icon="add" onPress={onAdd} loading={adding} />
      )}
    </Surface>
  );
}

const styles = StyleSheet.create({
  flex: { flex: 1, gap: 2 },
  content: { padding: 16, paddingBottom: 32 },
  header: { gap: 10, marginBottom: 12 },
  sep: { height: 8 },
  row: { flexDirection: 'row', alignItems: 'center', gap: 12 },
  footer: { paddingVertical: 16 },
});
