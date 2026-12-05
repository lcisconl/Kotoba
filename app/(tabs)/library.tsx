import Ionicons from '@expo/vector-icons/Ionicons';
import { useInfiniteQuery, useQuery } from '@tanstack/react-query';
import { router } from 'expo-router';
import { useCallback, useEffect, useMemo, useState, type ReactElement } from 'react';
import { ActivityIndicator, FlatList, RefreshControl, ScrollView, StyleSheet, View } from 'react-native';

import { listSources, listWords } from '@/api/client';
import { isNetworkError } from '@/api/errors';
import { qk } from '@/api/queryKeys';
import {
  JLPT_LEVELS,
  POS_CATEGORIES,
  type JlptLevel,
  type LibraryWordStatus,
  type PosCategory,
  type Word,
  type WordSort,
  type WordsQuery,
} from '@/api/types';
import {
  AppText,
  Button,
  Chip,
  EmptyState,
  ErrorView,
  IconButton,
  ListRow,
  LoadingView,
  Screen,
  SegmentedControl,
  Sheet,
  StatusChip,
  TextField,
} from '@/components';
import { getStore } from '@/db';
import { GrammarLibrary } from '@/features/grammar/GrammarLibrary';
import { gz } from '@/features/grammar/strings';
import { lib } from '@/features/library/strings';
import { WordRow } from '@/features/library/WordRow';
import { levelLabel, zh } from '@/i18n/zh';
import { usePref } from '@/state';
import { useTheme } from '@/theme';

type Filters = { level?: JlptLevel; status?: LibraryWordStatus; tag?: string; sourceId?: number; sort: WordSort };

const SORTS = [
  { value: 'recent' as const, label: zh.library.sortRecent },
  { value: 'difficulty' as const, label: zh.library.sortDifficulty },
  { value: 'kana' as const, label: zh.library.sortKana },
];
const STATUSES: readonly LibraryWordStatus[] = ['learning', 'known', 'ignored'];

function useDebounced<T>(value: T, ms: number): T {
  const [v, setV] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setV(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return v;
}

type Mode = 'words' | 'grammar';
const MODES = [
  { value: 'words' as const, label: gz.library.words },
  { value: 'grammar' as const, label: gz.library.grammar },
];

/** Library tab: words or grammar (「单词 | 语法」). */
export default function LibraryScreen() {
  const [mode, setMode] = usePref<Mode>('library.mode', 'words');
  const switcher = <SegmentedControl options={MODES} value={mode} onChange={setMode} />;
  return <Screen padded={false}>{mode === 'grammar' ? <GrammarLibrary switcher={switcher} /> : <WordLibrary switcher={switcher} />}</Screen>;
}

/** Words: POS tabs, search, filters (level/status/tag/source), sort, infinite list. */
function WordLibrary({ switcher }: { switcher: ReactElement }) {
  const { colors } = useTheme();
  const [pos, setPos] = useState<PosCategory | null>(null);
  const [search, setSearch] = useState('');
  const q = useDebounced(search.trim(), 300);
  const [filters, setFilters] = usePref<Filters>('library.filters', { sort: 'recent' });
  const [sheetOpen, setSheetOpen] = useState(false);

  const query: WordsQuery = useMemo(
    () => ({
      pos: pos ?? undefined,
      level: filters.level,
      status: filters.status,
      tag: filters.tag,
      sourceId: filters.sourceId,
      q: q || undefined,
      sort: filters.sort,
    }),
    [pos, filters, q],
  );

  const words = useInfiniteQuery({
    queryKey: qk.words.list(query),
    queryFn: ({ pageParam }) => listWords({ ...query, cursor: pageParam, limit: 30 }),
    initialPageParam: null as string | null,
    getNextPageParam: (last) => last.nextCursor,
  });
  const offline = words.isError && isNetworkError(words.error);
  const local = useQuery({
    queryKey: [...qk.reviews.local, 'library', query],
    queryFn: async () => (await getStore()).listWords({ ...query, limit: 500 }),
    enabled: offline,
    networkMode: 'always',
  });

  const items: Word[] = useMemo(
    () => (offline ? local.data ?? [] : words.data?.pages.flatMap((p) => p.items) ?? []),
    [offline, local.data, words.data],
  );
  const activeFilters = [filters.level, filters.status, filters.tag, filters.sourceId].filter((v) => v != null).length;
  const openWord = useCallback((w: Word) => router.push(`/word/${w.id}`), []);

  const header = (
    <View style={styles.header}>
      {switcher}
      <View style={styles.searchRow}>
        <TextField
          placeholder={zh.library.searchPlaceholder}
          value={search}
          onChangeText={setSearch}
          autoCapitalize="none"
          autoCorrect={false}
          returnKeyType="search"
          containerStyle={styles.flex}
          accessibilityLabel={zh.common.search}
        />
        <IconButton
          icon={activeFilters ? 'funnel' : 'funnel-outline'}
          color={activeFilters ? colors.primary : undefined}
          accessibilityLabel={lib.filters}
          onPress={() => setSheetOpen(true)}
        />
      </View>
      <ScrollView horizontal showsHorizontalScrollIndicator={false} contentContainerStyle={styles.posRow}>
        <Chip label={lib.allPos} selected={pos == null} onPress={() => setPos(null)} />
        {POS_CATEGORIES.map((p) => (
          <Chip key={p} label={zh.pos[p]} selected={pos === p} onPress={() => setPos(pos === p ? null : p)} />
        ))}
      </ScrollView>
      {activeFilters ? (
        <View style={styles.activeRow}>
          {filters.level ? <Chip label={levelLabel(filters.level)} selected onPress={() => setFilters({ ...filters, level: undefined })} icon="close" /> : null}
          {filters.status ? <Chip label={zh.status[filters.status]} selected onPress={() => setFilters({ ...filters, status: undefined })} icon="close" /> : null}
          {filters.tag ? <Chip label={`#${filters.tag}`} selected onPress={() => setFilters({ ...filters, tag: undefined })} icon="close" /> : null}
          {filters.sourceId != null ? (
            <Chip label={`${zh.library.filterSource} #${filters.sourceId}`} selected onPress={() => setFilters({ ...filters, sourceId: undefined })} icon="close" />
          ) : null}
        </View>
      ) : null}
      <ListRow
        title={lib.levelProgressEntry}
        subtitle={lib.levelProgressHint}
        chevron
        onPress={() => router.push('/levels')}
        left={<Ionicons name="podium-outline" size={22} color={colors.primary} />}
      />
      {offline ? (
        <AppText variant="caption" tone="warning">
          {lib.offlineList}
        </AppText>
      ) : null}
    </View>
  );

  let empty;
  if ((!offline && words.isPending) || (offline && local.isPending)) empty = <LoadingView />;
  else if (words.isError && !offline) empty = <ErrorView error={words.error} onRetry={() => void words.refetch()} />;
  else if (activeFilters || q || pos) empty = <EmptyState icon="search-outline" title={lib.noResults} message={lib.noResultsHint} />;
  else empty = <EmptyState icon="albums-outline" title={zh.library.empty} message={zh.library.emptyHint} />;

  return (
    <>
      <FlatList
        data={items}
        keyExtractor={(w) => String(w.id)}
        renderItem={({ item }) => <WordRow word={item} onPress={openWord} />}
        ItemSeparatorComponent={() => <View style={styles.sep} />}
        ListHeaderComponent={header}
        ListEmptyComponent={empty}
        contentContainerStyle={styles.content}
        keyboardShouldPersistTaps="handled"
        keyboardDismissMode="on-drag"
        onEndReached={() => {
          if (!offline && words.hasNextPage && !words.isFetchingNextPage) void words.fetchNextPage();
        }}
        onEndReachedThreshold={0.5}
        refreshControl={<RefreshControl refreshing={words.isRefetching && !words.isFetchingNextPage} onRefresh={() => void words.refetch()} />}
        ListFooterComponent={words.isFetchingNextPage ? <ActivityIndicator style={styles.footer} /> : undefined}
      />
      <FilterSheet visible={sheetOpen} onClose={() => setSheetOpen(false)} filters={filters} onChange={setFilters} />
    </>
  );
}

function FilterSheet({
  visible,
  onClose,
  filters,
  onChange,
}: {
  visible: boolean;
  onClose: () => void;
  filters: Filters;
  onChange: (f: Filters) => void;
}) {
  const tags = useQuery({
    queryKey: [...qk.reviews.local, 'tags'],
    queryFn: async () => (await getStore()).listTags(),
    enabled: visible,
    networkMode: 'always',
  });
  const sources = useQuery({
    queryKey: qk.sources.list({ sort: 'recent', limit: 50 }),
    queryFn: () => listSources({ sort: 'recent', limit: 50 }),
    enabled: visible,
  });

  return (
    <Sheet visible={visible} onClose={onClose} accessibilityLabel={lib.filters}>
      <View style={styles.sheet}>
        <AppText variant="heading">{lib.filters}</AppText>

        <AppText variant="label" tone="secondary">
          {lib.sortBy}
        </AppText>
        <SegmentedControl options={SORTS} value={filters.sort} onChange={(sort) => onChange({ ...filters, sort })} />

        <AppText variant="label" tone="secondary">
          {zh.library.filterLevel}
        </AppText>
        <View style={styles.wrap}>
          <Chip label={lib.anyLevel} selected={!filters.level} onPress={() => onChange({ ...filters, level: undefined })} />
          {JLPT_LEVELS.map((l) => (
            <Chip key={l} label={levelLabel(l)} selected={filters.level === l} onPress={() => onChange({ ...filters, level: l })} />
          ))}
        </View>

        <AppText variant="label" tone="secondary">
          {zh.library.filterStatus}
        </AppText>
        <View style={styles.wrap}>
          <Chip label={lib.anyStatus} selected={!filters.status} onPress={() => onChange({ ...filters, status: undefined })} />
          {STATUSES.map((s) => (
            <StatusChip key={s} status={s} size="md" selected={filters.status === s} onPress={() => onChange({ ...filters, status: s })} />
          ))}
        </View>

        <AppText variant="label" tone="secondary">
          {zh.library.filterTag}
        </AppText>
        <View style={styles.wrap}>
          <Chip label={lib.anyTag} selected={!filters.tag} onPress={() => onChange({ ...filters, tag: undefined })} />
          {(tags.data ?? []).map((t) => (
            <Chip key={t.tag} label={`#${t.tag}`} count={t.count} selected={filters.tag === t.tag} onPress={() => onChange({ ...filters, tag: t.tag })} />
          ))}
          {tags.data && tags.data.length === 0 ? <AppText tone="muted">{lib.noTags}</AppText> : null}
        </View>

        <AppText variant="label" tone="secondary">
          {zh.library.filterSource}
        </AppText>
        <View style={styles.wrap}>
          <Chip label={lib.anySource} selected={filters.sourceId == null} onPress={() => onChange({ ...filters, sourceId: undefined })} />
          {(sources.data?.items ?? []).map((s) => (
            <Chip key={s.id} label={s.title.length > 16 ? `${s.title.slice(0, 16)}…` : s.title} selected={filters.sourceId === s.id} onPress={() => onChange({ ...filters, sourceId: s.id })} />
          ))}
          {sources.isError ? <AppText tone="muted">{lib.sourceLoadFailed}</AppText> : null}
        </View>

        <View style={styles.sheetActions}>
          <Button title={lib.clearFilters} variant="secondary" onPress={() => onChange({ sort: filters.sort })} style={styles.flex} />
          <Button title={lib.apply} onPress={onClose} style={styles.flex} />
        </View>
      </View>
    </Sheet>
  );
}

const styles = StyleSheet.create({
  flex: { flex: 1 },
  content: { padding: 16, paddingBottom: 32 },
  header: { gap: 10, marginBottom: 12 },
  searchRow: { flexDirection: 'row', alignItems: 'center', gap: 6 },
  posRow: { gap: 8, paddingVertical: 2 },
  activeRow: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  sep: { height: 8 },
  footer: { paddingVertical: 16 },
  sheet: { gap: 10, paddingBottom: 8 },
  wrap: { flexDirection: 'row', flexWrap: 'wrap', gap: 8, alignItems: 'center' },
  sheetActions: { flexDirection: 'row', gap: 10, marginTop: 8 },
});
