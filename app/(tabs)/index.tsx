import Ionicons from '@expo/vector-icons/Ionicons';
import { useInfiniteQuery } from '@tanstack/react-query';
import { router } from 'expo-router';
import { useCallback, useMemo, useState } from 'react';
import { ActivityIndicator, FlatList, Pressable, RefreshControl, StyleSheet, View } from 'react-native';

import { deleteSource, listSources } from '@/api/client';
import { errorMessage } from '@/api/errors';
import { queryClient } from '@/api/queryClient';
import { qk } from '@/api/queryKeys';
import type { SourceSort, SourceSummary, SourceType } from '@/api/types';
import { AppText, EmptyState, ErrorView, LoadingView, Screen, SegmentedControl, Surface, type IconName } from '@/components';
import { DifficultySummary } from '@/features/reading/DifficultySummary';
import { zh } from '@/i18n/zh';
import { MIN_TOUCH, useTheme } from '@/theme';
import { confirmAction, showMessage } from '@/utils/dialogs';
import { formatRelativeTime } from '@/utils/time';

const SORTS = [
  { value: 'recent' as const, label: zh.reading.sortRecent },
  { value: 'difficulty' as const, label: zh.reading.sortDifficulty },
];

const TYPE_ICON: Record<SourceType, IconName> = {
  text: 'document-text-outline',
  url: 'globe-outline',
  image: 'image-outline',
  manual: 'create-outline',
};

/** Reading tab: import entry points and my sources (recent / by difficulty). */
export default function SourcesScreen() {
  const [sort, setSort] = useState<SourceSort>('recent');
  const query = useInfiniteQuery({
    queryKey: qk.sources.list({ sort }),
    queryFn: ({ pageParam, signal: _signal }) => listSources({ sort, cursor: pageParam, limit: 20 }),
    initialPageParam: null as string | null,
    getNextPageParam: (last) => last.nextCursor,
  });
  const items = useMemo(() => query.data?.pages.flatMap((p) => p.items) ?? [], [query.data]);

  const remove = useCallback(async (source: SourceSummary) => {
    const ok = await confirmAction({
      title: `${zh.reading.deleteSource}「${source.title}」？`,
      message: zh.reading.deleteSourceConfirm,
      confirmLabel: zh.common.delete,
      destructive: true,
    });
    if (!ok) return;
    try {
      await deleteSource(source.id);
      queryClient.removeQueries({ queryKey: qk.sources.detail(source.id) });
      void queryClient.invalidateQueries({ queryKey: qk.sources.all });
    } catch (e) {
      showMessage(zh.reading.deleteSource, errorMessage(e));
    }
  }, []);

  const header = (
    <View style={styles.header}>
      <View style={styles.importRow}>
        <ImportButton icon="clipboard-outline" label={zh.reading.importText} onPress={() => router.push('/import/text')} />
        <ImportButton icon="link-outline" label={zh.reading.importUrl} onPress={() => router.push('/import/text?mode=url')} />
        <ImportButton icon="camera-outline" label={zh.reading.importImage} onPress={() => router.push('/import/image')} />
      </View>
      <View style={styles.listTitle}>
        <AppText variant="subheading">{zh.reading.sources}</AppText>
        <SegmentedControl options={SORTS} value={sort} onChange={setSort} style={styles.sort} />
      </View>
    </View>
  );

  return (
    <Screen padded={false}>
      <FlatList
        data={items}
        keyExtractor={(s) => String(s.id)}
        ListHeaderComponent={header}
        contentContainerStyle={styles.content}
        renderItem={({ item }) => <SourceRow source={item} onLongPress={() => void remove(item)} />}
        ItemSeparatorComponent={() => <View style={styles.sep} />}
        onEndReached={() => {
          if (query.hasNextPage && !query.isFetchingNextPage) void query.fetchNextPage();
        }}
        onEndReachedThreshold={0.4}
        refreshControl={<RefreshControl refreshing={query.isRefetching && !query.isFetchingNextPage} onRefresh={() => void query.refetch()} />}
        ListEmptyComponent={
          query.isPending ? (
            <LoadingView />
          ) : query.isError ? (
            <ErrorView error={query.error} onRetry={() => void query.refetch()} />
          ) : (
            <EmptyState icon="book-outline" title={zh.reading.emptySources} message={zh.reading.emptySourcesHint} />
          )
        }
        ListFooterComponent={query.isFetchingNextPage ? <ActivityIndicator style={styles.footer} /> : undefined}
      />
    </Screen>
  );
}

function ImportButton({ icon, label, onPress }: { icon: IconName; label: string; onPress: () => void }) {
  const { colors } = useTheme();
  return (
    <Pressable
      onPress={onPress}
      accessibilityRole="button"
      accessibilityLabel={label}
      style={({ pressed }) => [
        styles.importButton,
        { backgroundColor: pressed ? colors.surfacePressed : colors.surface, borderColor: colors.border },
      ]}
    >
      <Ionicons name={icon} size={24} color={colors.primary} />
      <AppText variant="label">{label}</AppText>
    </Pressable>
  );
}

function SourceRow({ source, onLongPress }: { source: SourceSummary; onLongPress: () => void }) {
  const { colors } = useTheme();
  return (
    <Surface onPress={() => router.push(`/source/${source.id}`)} onLongPress={onLongPress} accessibilityLabel={source.title}>
      <View style={styles.rowTop}>
        <Ionicons name={TYPE_ICON[source.type]} size={18} color={colors.textSecondary} />
        <AppText variant="bodyStrong" numberOfLines={2} style={styles.flex}>
          {source.title || zh.sourceType[source.type]}
        </AppText>
      </View>
      <AppText variant="caption" tone="muted" style={styles.rowMeta}>
        {[zh.sourceType[source.type], formatRelativeTime(source.createdAt), zh.common.chars(source.charCount)].join(' · ')}
      </AppText>
      {source.difficulty ? <DifficultySummary difficulty={source.difficulty} compact style={styles.rowDifficulty} /> : null}
    </Surface>
  );
}

const styles = StyleSheet.create({
  content: { padding: 16, paddingBottom: 32 },
  header: { gap: 16, marginBottom: 12 },
  importRow: { flexDirection: 'row', gap: 10 },
  importButton: {
    flex: 1,
    minHeight: MIN_TOUCH * 1.8,
    borderRadius: 12,
    borderWidth: StyleSheet.hairlineWidth,
    alignItems: 'center',
    justifyContent: 'center',
    gap: 6,
    paddingVertical: 12,
  },
  listTitle: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 12 },
  sort: { minWidth: 150 },
  sep: { height: 10 },
  rowTop: { flexDirection: 'row', alignItems: 'flex-start', gap: 8 },
  rowMeta: { marginTop: 4 },
  rowDifficulty: { marginTop: 10 },
  flex: { flex: 1 },
  footer: { paddingVertical: 16 },
});
