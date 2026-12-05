import { useQuery } from '@tanstack/react-query';
import { router } from 'expo-router';
import { RefreshControl, StyleSheet, View } from 'react-native';

import { getLevelProgress } from '@/api/client';
import { qk } from '@/api/queryKeys';
import type { LevelProgress } from '@/api/types';
import { AppText, ErrorView, LevelBadge, LoadingView, Screen, Surface } from '@/components';
import { gz } from '@/features/grammar/strings';
import { lib } from '@/features/library/strings';
import { useSettings } from '@/state';
import { useTheme } from '@/theme';

/** JLPT N5..N1: total words vs in my library vs known; tap a level to browse its words. */
export default function LevelsScreen() {
  const query = useQuery({ queryKey: qk.levels.progress, queryFn: getLevelProgress });
  const settings = useSettings();

  if (query.isPending) return <LoadingView />;
  if (query.isError) return <ErrorView error={query.error} onRetry={() => void query.refetch()} />;

  return (
    <Screen scroll contentContainerStyle={styles.content} refreshControl={<RefreshControl refreshing={query.isRefetching} onRefresh={() => void query.refetch()} />}>
      <AppText tone="secondary">{lib.levelsIntro}</AppText>
      {query.data.map((p) => (
        <LevelCard key={p.level} progress={p} mine={settings.myLevel === p.level} />
      ))}
    </Screen>
  );
}

function LevelCard({ progress, mine }: { progress: LevelProgress; mine: boolean }) {
  const { colors } = useTheme();
  const total = Math.max(1, progress.total);
  const knownPct = (progress.known / total) * 100;
  const libraryPct = (Math.max(progress.inLibrary - progress.known, 0) / total) * 100;
  return (
    <Surface onPress={() => router.push(`/levels/${progress.level}`)} accessibilityLabel={`${progress.level} ${lib.browseLevel}`} style={styles.card}>
      <View style={styles.cardTop}>
        <LevelBadge level={progress.level} size="md" />
        {mine ? (
          <AppText variant="caption" tone="primary">
            {lib.myLevelMark}
          </AppText>
        ) : null}
        <View style={styles.flex} />
        <AppText variant="caption" tone="muted">
          {`${Math.round((progress.known / total) * 100)}%`}
        </AppText>
      </View>
      <View style={[styles.bar, { backgroundColor: colors.surfaceAlt }]}>
        <View style={{ width: `${knownPct}%`, backgroundColor: colors.success }} />
        <View style={{ width: `${libraryPct}%`, backgroundColor: colors.token.learningUnderline }} />
      </View>
      <AppText variant="caption" tone="secondary">
        {`${gz.levels.words}：${lib.levelBar(progress.inLibrary, progress.known, progress.total)}`}
      </AppText>
      {progress.grammarTotal > 0 ? (
        <>
          <View style={[styles.bar, styles.grammarBar, { backgroundColor: colors.surfaceAlt }]}>
            <View style={{ width: `${(progress.grammarKnown / progress.grammarTotal) * 100}%`, backgroundColor: colors.success }} />
            <View
              style={{
                width: `${(Math.max(progress.grammarInLibrary - progress.grammarKnown, 0) / progress.grammarTotal) * 100}%`,
                backgroundColor: colors.token.learningUnderline,
              }}
            />
          </View>
          <View style={styles.cardTop}>
            <AppText variant="caption" tone="secondary" style={styles.flex}>
              {`${gz.levels.grammar}：${gz.levels.progress(progress.grammarInLibrary, progress.grammarKnown, progress.grammarTotal)}`}
            </AppText>
            <AppText
              variant="caption"
              tone="primary"
              onPress={() => router.push({ pathname: '/levels/[level]', params: { level: progress.level, mode: 'grammar' } })}
            >
              {`${gz.levels.grammar} ›`}
            </AppText>
          </View>
        </>
      ) : null}
    </Surface>
  );
}

const styles = StyleSheet.create({
  content: { gap: 12, paddingBottom: 32 },
  flex: { flex: 1 },
  card: { gap: 8 },
  cardTop: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  bar: { height: 8, borderRadius: 4, overflow: 'hidden', flexDirection: 'row' },
  grammarBar: { height: 5 },
});
