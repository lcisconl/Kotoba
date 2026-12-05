import Ionicons from '@expo/vector-icons/Ionicons';
import { useInfiniteQuery } from '@tanstack/react-query';
import { router } from 'expo-router';
import { useEffect, useMemo, useState, type ReactElement } from 'react';
import { ActivityIndicator, FlatList, RefreshControl, ScrollView, StyleSheet, View } from 'react-native';

import { listGrammar } from '@/api/client';
import { qk } from '@/api/queryKeys';
import { JLPT_LIST_LEVELS, type GrammarListItem, type GrammarQuery, type GrammarStatusFilter, type JlptListLevel } from '@/api/types';
import { AppText, Chip, EmptyState, ErrorView, ListRow, LoadingView, TextField } from '@/components';
import { GrammarRow } from '@/features/grammar/GrammarRow';
import { gz } from '@/features/grammar/strings';
import { lib } from '@/features/library/strings';
import { levelLabel } from '@/i18n/zh';
import { usePref } from '@/state';
import { useTheme } from '@/theme';

type Filters = { level?: JlptListLevel; status: GrammarStatusFilter };

const STATUS_FILTERS: { value: GrammarStatusFilter; label: string }[] = [
  { value: 'mine', label: '我的' },
  { value: 'learning', label: gz.status.learning },
  { value: 'known', label: gz.status.known },
  { value: 'ignored', label: gz.status.ignored },
  { value: 'all', label: gz.library.filterAll },
];

function useDebounced<T>(value: T, ms: number): T {
  const [v, setV] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setV(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return v;
}

/** Library tab, grammar mode: my grammar (or the whole catalog) with search, level and status filters. */
export function GrammarLibrary({ switcher }: { switcher: ReactElement }) {
  const { colors } = useTheme();
  const [search, setSearch] = useState('');
  const q = useDebounced(search.trim(), 300);
  const [filters, setFilters] = usePref<Filters>('library.grammarFilters', { status: 'mine' });

  const query: GrammarQuery = useMemo(() => ({ level: filters.level, status: filters.status, q: q || undefined }), [filters, q]);
  const list = useInfiniteQuery({
    queryKey: qk.grammar.list(query),
    queryFn: ({ pageParam }) => listGrammar({ ...query, cursor: pageParam, limit: 50 }),
    initialPageParam: null as string | null,
    getNextPageParam: (last) => last.nextCursor,
  });
  const items: GrammarListItem[] = useMemo(() => list.data?.pages.flatMap((p) => p.items) ?? [], [list.data]);

  const header = (
    <View style={styles.header}>
      {switcher}
      <TextField
        placeholder={gz.library.searchPlaceholder}
        value={search}
        onChangeText={setSearch}
        autoCapitalize="none"
        autoCorrect={false}
        returnKeyType="search"
        accessibilityLabel={gz.library.searchPlaceholder}
      />
      <ScrollView horizontal showsHorizontalScrollIndicator={false} contentContainerStyle={styles.chips}>
        {STATUS_FILTERS.map((f) => (
          <Chip key={f.value} label={f.label} selected={filters.status === f.value} onPress={() => setFilters({ ...filters, status: f.value })} />
        ))}
      </ScrollView>
      <ScrollView horizontal showsHorizontalScrollIndicator={false} contentContainerStyle={styles.chips}>
        <Chip label={lib.anyLevel} selected={!filters.level} onPress={() => setFilters({ ...filters, level: undefined })} />
        {JLPT_LIST_LEVELS.map((l) => (
          <Chip key={l} label={levelLabel(l)} color={colors.level[l]} selected={filters.level === l} onPress={() => setFilters({ ...filters, level: l })} />
        ))}
      </ScrollView>
      <ListRow
        title={gz.library.browseAll}
        subtitle={gz.library.browseAllHint}
        chevron
        onPress={() => router.push('/levels')}
        left={<Ionicons name="podium-outline" size={22} color={colors.primary} />}
      />
    </View>
  );

  let empty;
  if (list.isPending) empty = <LoadingView />;
  else if (list.isError) empty = <ErrorView error={list.error} onRetry={() => void list.refetch()} />;
  else if (filters.status === 'mine' && !q && !filters.level) empty = <EmptyState icon="school-outline" title={gz.library.empty} message={gz.library.emptyHint} />;
  else empty = <EmptyState icon="search-outline" title={gz.library.noMatch} />;

  return (
    <FlatList
      data={items}
      keyExtractor={(g) => String(g.id)}
      renderItem={({ item }) => <GrammarRow item={item} onPress={(g) => router.push(`/grammar/${g.id}`)} />}
      ItemSeparatorComponent={() => <View style={styles.sep} />}
      ListHeaderComponent={header}
      ListEmptyComponent={empty}
      contentContainerStyle={styles.content}
      keyboardShouldPersistTaps="handled"
      keyboardDismissMode="on-drag"
      onEndReached={() => {
        if (list.hasNextPage && !list.isFetchingNextPage) void list.fetchNextPage();
      }}
      onEndReachedThreshold={0.5}
      refreshControl={<RefreshControl refreshing={list.isRefetching && !list.isFetchingNextPage} onRefresh={() => void list.refetch()} />}
      ListFooterComponent={
        list.isFetchingNextPage ? (
          <ActivityIndicator style={styles.footer} />
        ) : items.length > 0 ? (
          <AppText variant="caption" tone="muted" align="center" style={styles.footer}>
            {gz.attribution}
          </AppText>
        ) : undefined
      }
    />
  );
}

const styles = StyleSheet.create({
  content: { padding: 16, paddingBottom: 32 },
  header: { gap: 10, marginBottom: 12 },
  chips: { gap: 8, paddingVertical: 2 },
  sep: { height: 8 },
  footer: { paddingVertical: 16 },
});
