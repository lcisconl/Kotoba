import { useInfiniteQuery, type InfiniteData } from '@tanstack/react-query';
import { router } from 'expo-router';
import { useMemo, useState, type ReactElement } from 'react';
import { ActivityIndicator, FlatList, StyleSheet, View } from 'react-native';

import { listGrammar } from '@/api/client';
import { errorMessage } from '@/api/errors';
import { queryClient } from '@/api/queryClient';
import { qk } from '@/api/queryKeys';
import type { GrammarListItem, GrammarQuery, JlptListLevel, Paged } from '@/api/types';
import { AppText, Button, EmptyState, ErrorView, LoadingView, SegmentedControl } from '@/components';
import { addGrammar, markGrammarLevelKnown } from '@/features/grammar/actions';
import { GrammarRow } from '@/features/grammar/GrammarRow';
import { gz } from '@/features/grammar/strings';
import { lib } from '@/features/library/strings';
import { confirmAction, showMessage } from '@/utils/dialogs';

type Filter = 'unlearned' | 'all';
const FILTERS = [
  { value: 'unlearned' as const, label: lib.unlearned },
  { value: 'all' as const, label: gz.library.filterAll },
];

/** Grammar points of one JLPT level: add them to the library, or mark the whole level known. */
export function GrammarLevelList({ level, switcher }: { level: JlptListLevel; switcher: ReactElement }) {
  const [filter, setFilter] = useState<Filter>('unlearned');
  const [adding, setAdding] = useState<ReadonlySet<number>>(new Set());
  const [marking, setMarking] = useState(false);
  const query: GrammarQuery = { level, status: filter === 'unlearned' ? 'new' : 'all' };
  const key = qk.grammar.list(query);
  const list = useInfiniteQuery({
    queryKey: key,
    queryFn: ({ pageParam }) => listGrammar({ ...query, cursor: pageParam, limit: 50 }),
    initialPageParam: null as string | null,
    getNextPageParam: (last) => last.nextCursor,
  });
  const items = useMemo(() => list.data?.pages.flatMap((p) => p.items) ?? [], [list.data]);

  async function add(item: GrammarListItem) {
    setAdding((s) => new Set(s).add(item.id));
    try {
      const row = await addGrammar(item.id);
      queryClient.setQueryData<InfiniteData<Paged<GrammarListItem>, string | null>>(key, (prev) =>
        prev
          ? {
              ...prev,
              pages: prev.pages.map((p) => ({ ...p, items: p.items.map((g) => (g.id === item.id ? { ...g, status: row.status, userGrammarId: row.id } : g)) })),
            }
          : prev,
      );
    } catch (e) {
      showMessage(lib.addFailed, errorMessage(e));
    } finally {
      setAdding((s) => {
        const next = new Set(s);
        next.delete(item.id);
        return next;
      });
    }
  }

  async function markAll() {
    const ok = await confirmAction({ title: gz.levels.markAllKnown, message: gz.levels.markAllConfirm(level), confirmLabel: gz.levels.markAllKnown });
    if (!ok) return;
    setMarking(true);
    try {
      const r = await markGrammarLevelKnown(level);
      showMessage(gz.levels.markAllKnown, gz.levels.markedKnown(r.created + r.updated));
    } catch (e) {
      showMessage(gz.levels.markAllKnown, errorMessage(e));
    } finally {
      setMarking(false);
    }
  }

  const header = (
    <View style={styles.header}>
      {switcher}
      <SegmentedControl options={FILTERS} value={filter} onChange={setFilter} />
      <Button title={gz.levels.markAllKnown} icon="checkmark-done-outline" variant="secondary" onPress={() => void markAll()} loading={marking} />
    </View>
  );

  return (
    <FlatList
      data={items}
      keyExtractor={(g) => String(g.id)}
      ListHeaderComponent={header}
      contentContainerStyle={styles.content}
      ItemSeparatorComponent={() => <View style={styles.sep} />}
      renderItem={({ item }) => (
        <GrammarRow item={item} onPress={(g) => router.push(`/grammar/${g.id}`)} onAdd={(g) => void add(g)} adding={adding.has(item.id)} />
      )}
      onEndReached={() => {
        if (list.hasNextPage && !list.isFetchingNextPage) void list.fetchNextPage();
      }}
      onEndReachedThreshold={0.5}
      ListEmptyComponent={
        list.isPending ? (
          <LoadingView />
        ) : list.isError ? (
          <ErrorView error={list.error} onRetry={() => void list.refetch()} />
        ) : (
          <EmptyState icon="checkmark-circle-outline" title={filter === 'unlearned' ? lib.levelEmptyUnlearned : lib.levelEmpty} />
        )
      }
      ListFooterComponent={
        list.isFetchingNextPage ? (
          <ActivityIndicator style={styles.footer} />
        ) : (
          <AppText variant="caption" tone="muted" align="center" style={styles.footer}>
            {gz.attribution}
          </AppText>
        )
      }
    />
  );
}

const styles = StyleSheet.create({
  content: { padding: 16, paddingBottom: 32 },
  header: { gap: 10, marginBottom: 12 },
  sep: { height: 8 },
  footer: { paddingVertical: 16 },
});
