import { useQuery } from '@tanstack/react-query';
import { router } from 'expo-router';
import { useMemo, useState } from 'react';
import { ActivityIndicator, RefreshControl, StyleSheet, View } from 'react-native';

import { listSources } from '@/api/client';
import { qk } from '@/api/queryKeys';
import { CARD_TYPES, GRAMMAR_CARD_TYPES, JLPT_LEVELS, POS_CATEGORIES, type CardType } from '@/api/types';
import { AppText, Button, Chip, ListRow, Screen, SectionHeader, Surface } from '@/components';
import { getStore } from '@/db';
import { filterCount, toCardFilter, useReviewFilter } from '@/features/review/filter';
import { gz } from '@/features/grammar/strings';
import { rz } from '@/features/review/strings';
import { cardTypeLabel, levelLabel, zh } from '@/i18n/zh';
import { useSettings } from '@/state';
import { syncNow, useLocalReviewCounts, useSyncStatus } from '@/sync';
import { useTheme } from '@/theme';
import { formatRelativeTime, startOfLocalDay } from '@/utils/time';

/** Review tab: today's due/new counts, review scope filters, start button, sync status. */
export default function ReviewHomeScreen() {
  const { colors } = useTheme();
  const settings = useSettings();
  const [filter, setFilter] = useReviewFilter();
  const cardFilter = useMemo(() => toCardFilter(filter), [filter]);
  const counts = useLocalReviewCounts(cardFilter);
  const allCounts = useLocalReviewCounts();
  const sync = useSyncStatus();
  const [showFilters, setShowFilters] = useState(filterCount(filter) > 0);

  const today = useQuery({
    queryKey: [...qk.reviews.local, 'today'],
    queryFn: async () => (await (await getStore()).listHistorySince(startOfLocalDay())).length,
    networkMode: 'always',
  });
  const hasCards = useQuery({
    queryKey: [...qk.reviews.local, 'hasCards'],
    queryFn: async () => {
      const store = await getStore();
      const [due, fresh] = await Promise.all([
        store.countCards({ kind: 'due', dueBeforeMs: Number.MAX_SAFE_INTEGER }),
        store.countCards({ kind: 'new' }),
      ]);
      return due + fresh > 0;
    },
    networkMode: 'always',
  });

  const due = counts.data?.dueCount ?? 0;
  const fresh = counts.data?.newCount ?? 0;
  const nFilters = filterCount(filter);

  function toggleType(t: CardType) {
    const cur = filter.types ?? [];
    const next = cur.includes(t) ? cur.filter((x) => x !== t) : [...cur, t];
    setFilter({ ...filter, types: next.length ? next : undefined });
  }

  return (
    <Screen
      scroll
      contentContainerStyle={styles.content}
      refreshControl={<RefreshControl refreshing={sync.phase === 'syncing'} onRefresh={() => void syncNow()} />}
    >
      <Surface style={styles.todo}>
        <AppText variant="label" tone="secondary">
          {rz.home.todo}
          {nFilters ? `（${rz.home.filtered}）` : ''}
        </AppText>
        <View style={styles.countRow}>
          <Count label={rz.home.dueLabel} value={due} color={colors.primary} loading={counts.isPending} />
          <Count label={rz.home.newLabel} value={fresh} color={colors.warning} loading={counts.isPending} />
        </View>
        <AppText variant="caption" tone="muted">
          {[
            rz.home.newIntroduced(counts.data?.newIntroducedToday ?? 0, settings.dailyNewLimit + settings.dailyNewGrammarLimit),
            today.data ? rz.home.reviewedToday(today.data) : null,
          ]
            .filter(Boolean)
            .join(' · ')}
        </AppText>
        {due + fresh > 0 ? (
          <Button title={zh.review.start} icon="play" size="lg" fullWidth onPress={() => router.push('/review/session')} />
        ) : hasCards.data === false ? (
          <View style={styles.done}>
            <AppText variant="subheading">{rz.home.noCards}</AppText>
            <AppText tone="secondary">{rz.home.noCardsHint}</AppText>
          </View>
        ) : (
          <View style={styles.done}>
            <AppText variant="subheading">{nFilters ? rz.home.allDoneFiltered : rz.home.allDone}</AppText>
            {nFilters && (allCounts.data?.dueCount ?? 0) + (allCounts.data?.newCount ?? 0) > 0 ? (
              <Button title={rz.home.clearFilters} variant="secondary" size="sm" onPress={() => setFilter({})} />
            ) : (
              <AppText tone="secondary">{zh.review.nothingDueHint}</AppText>
            )}
          </View>
        )}
      </Surface>

      <SectionHeader
        title={`${zh.review.filters}${nFilters ? ` · ${nFilters}` : ''}`}
        actionLabel={showFilters ? rz.home.hideFilters : rz.home.showFilters}
        onAction={() => setShowFilters((v) => !v)}
      />
      {showFilters ? (
        <FilterPanel
          filter={filter}
          onChange={setFilter}
          onToggleType={toggleType}
        />
      ) : (
        <AppText variant="caption" tone="muted">
          {nFilters ? describeFilter(filter) : rz.home.noFilters}
        </AppText>
      )}

      <SectionHeader title={rz.home.syncSection} />
      <Surface style={styles.sync}>
        <View style={styles.flex}>
          <AppText variant="body">
            {sync.phase === 'syncing'
              ? zh.sync.syncing
              : sync.pendingCount > 0
                ? rz.sync.pending(sync.pendingCount)
                : rz.sync.allSynced}
          </AppText>
          <AppText variant="caption" tone={sync.phase === 'error' || sync.phase === 'offline' ? 'warning' : 'muted'}>
            {sync.phase === 'offline'
              ? zh.sync.offline
              : sync.phase === 'error'
                ? sync.lastError ?? zh.sync.failed
                : sync.lastSyncAt
                  ? zh.sync.lastSync(formatRelativeTime(sync.lastSyncAt))
                  : zh.sync.never}
          </AppText>
        </View>
        {sync.phase === 'syncing' ? (
          <ActivityIndicator color={colors.primary} />
        ) : (
          <Button title={zh.sync.syncNow} size="sm" variant="secondary" onPress={() => void syncNow()} />
        )}
      </Surface>

      <SectionHeader title={rz.home.moreSection} />
      <ListRow title={rz.home.stats} subtitle={rz.home.statsHint} chevron onPress={() => router.push('/stats')} />
      <ListRow
        title={rz.home.dailyNewLimit}
        subtitle={`${gz.library.words} ${rz.home.dailyNewLimitValue(settings.dailyNewLimit)} · ${gz.library.grammar} ${rz.home.dailyNewLimitValue(settings.dailyNewGrammarLimit)}`}
        chevron
        onPress={() => router.push('/settings')}
      />
    </Screen>
  );
}

function describeFilter(f: ReturnType<typeof useReviewFilter>[0]): string {
  return [
    f.subject === 'word' ? gz.review.words : f.subject === 'grammar' ? gz.review.grammar : null,
    f.types?.length ? f.types.map((t) => cardTypeLabel(t, true)).join('/') : null,
    f.pos ? zh.pos[f.pos] : null,
    f.level ? levelLabel(f.level) : null,
    f.tag ? `#${f.tag}` : null,
    f.sourceId != null ? rz.filters.sourceFallback(f.sourceId) : null,
  ]
    .filter(Boolean)
    .join(' · ');
}

function Count({ label, value, color, loading }: { label: string; value: number; color: string; loading: boolean }) {
  return (
    <View style={styles.count}>
      {loading ? <ActivityIndicator /> : <AppText style={[styles.countValue, { color }]}>{value}</AppText>}
      <AppText variant="caption" tone="secondary">
        {label}
      </AppText>
    </View>
  );
}

function FilterPanel({
  filter,
  onChange,
  onToggleType,
}: {
  filter: ReturnType<typeof useReviewFilter>[0];
  onChange: (f: ReturnType<typeof useReviewFilter>[0]) => void;
  onToggleType: (t: CardType) => void;
}) {
  const tags = useQuery({
    queryKey: [...qk.reviews.local, 'tags'],
    queryFn: async () => (await getStore()).listTags(),
    networkMode: 'always',
  });
  const sources = useQuery({
    queryKey: qk.sources.list({ sort: 'recent', limit: 50 }),
    queryFn: () => listSources({ sort: 'recent', limit: 50 }),
  });
  return (
    <View style={styles.filters}>
      <AppText variant="label" tone="secondary">
        {gz.review.subject}
      </AppText>
      <View style={styles.wrap}>
        <Chip label={gz.review.all} selected={!filter.subject} onPress={() => onChange({ ...filter, subject: undefined })} />
        <Chip label={gz.library.words} selected={filter.subject === 'word'} onPress={() => onChange({ ...filter, subject: 'word' })} />
        <Chip label={gz.library.grammar} selected={filter.subject === 'grammar'} onPress={() => onChange({ ...filter, subject: 'grammar' })} />
      </View>
      <AppText variant="label" tone="secondary">
        {rz.filters.cardTypes}
      </AppText>
      <View style={styles.wrap}>
        <Chip label={rz.filters.allTypes} selected={!filter.types?.length} onPress={() => onChange({ ...filter, types: undefined })} />
        {[...CARD_TYPES, ...GRAMMAR_CARD_TYPES].map((t) => (
          <Chip key={t} label={cardTypeLabel(t, true)} selected={!!filter.types?.includes(t)} onPress={() => onToggleType(t)} />
        ))}
      </View>
      <AppText variant="label" tone="secondary">
        {rz.filters.pos}
      </AppText>
      <View style={styles.wrap}>
        <Chip label={zh.common.all} selected={!filter.pos} onPress={() => onChange({ ...filter, pos: undefined })} />
        {POS_CATEGORIES.map((p) => (
          <Chip key={p} label={zh.pos[p]} selected={filter.pos === p} onPress={() => onChange({ ...filter, pos: p })} />
        ))}
      </View>
      <AppText variant="label" tone="secondary">
        {rz.filters.level}
      </AppText>
      <View style={styles.wrap}>
        <Chip label={zh.common.all} selected={!filter.level} onPress={() => onChange({ ...filter, level: undefined })} />
        {JLPT_LEVELS.map((l) => (
          <Chip key={l} label={levelLabel(l)} selected={filter.level === l} onPress={() => onChange({ ...filter, level: l })} />
        ))}
      </View>
      <AppText variant="label" tone="secondary">
        {rz.filters.tag}
      </AppText>
      <View style={styles.wrap}>
        <Chip label={zh.common.all} selected={!filter.tag} onPress={() => onChange({ ...filter, tag: undefined })} />
        {(tags.data ?? []).map((t) => (
          <Chip key={t.tag} label={`#${t.tag}`} count={t.count} selected={filter.tag === t.tag} onPress={() => onChange({ ...filter, tag: t.tag })} />
        ))}
        {tags.data?.length === 0 ? <AppText tone="muted">{rz.filters.noTags}</AppText> : null}
      </View>
      <AppText variant="label" tone="secondary">
        {rz.filters.source}
      </AppText>
      <View style={styles.wrap}>
        <Chip label={zh.common.all} selected={filter.sourceId == null} onPress={() => onChange({ ...filter, sourceId: undefined })} />
        {filter.sourceId != null && !sources.data?.items.some((s) => s.id === filter.sourceId) ? (
          <Chip label={rz.filters.sourceFallback(filter.sourceId)} selected />
        ) : null}
        {(sources.data?.items ?? []).map((s) => (
          <Chip
            key={s.id}
            label={s.title.length > 14 ? `${s.title.slice(0, 14)}…` : s.title}
            selected={filter.sourceId === s.id}
            onPress={() => onChange({ ...filter, sourceId: s.id })}
          />
        ))}
        {sources.isPending ? <AppText tone="muted">{rz.filters.sourcesLoading}</AppText> : null}
        {sources.isError ? <AppText tone="muted">{rz.filters.sourcesOffline}</AppText> : null}
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  content: { gap: 12, paddingBottom: 40 },
  flex: { flex: 1 },
  todo: { gap: 12 },
  countRow: { flexDirection: 'row', gap: 12 },
  count: { flex: 1, alignItems: 'center', gap: 2, paddingVertical: 6 },
  countValue: { fontSize: 40, lineHeight: 46, fontWeight: '700' },
  done: { gap: 6, alignItems: 'center', paddingVertical: 8 },
  filters: { gap: 8 },
  wrap: { flexDirection: 'row', flexWrap: 'wrap', gap: 8, alignItems: 'center' },
  sync: { flexDirection: 'row', alignItems: 'center', gap: 12 },
});
