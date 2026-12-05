import { router, Stack } from 'expo-router';
import { useEffect, useMemo, useRef, useState } from 'react';
import { Platform, Pressable, StyleSheet, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import type { ReviewRating } from '@/api/types';
import { AppText, Button, EmptyState, ErrorView, IconButton, LoadingView, Screen, Surface } from '@/components';
import { playAudio } from '@/features/audio/useAudio';
import { CardFace } from '@/features/review/CardFace';
import { REVIEW_AUTOPLAY_PREF, toCardFilter, useReviewFilter } from '@/features/review/filter';
import { rz } from '@/features/review/strings';
import { useReviewSession, type ReviewSession } from '@/features/review/useReviewSession';
import { RATINGS } from '@/fsrs';
import { ratingLabel, zh } from '@/i18n/zh';
import { usePref, useSettings } from '@/state';
import { syncNow, type SyncOutcome } from '@/sync';
import { MIN_TOUCH, useTheme } from '@/theme';
import { showMessage } from '@/utils/dialogs';

/** One review session: card faces, show answer, 重来/困难/良好/简单 with intervals, undo, summary. */
export default function ReviewSessionScreen() {
  const settings = useSettings();
  const [filter] = useReviewFilter();
  const cardFilter = useMemo(() => toCardFilter(filter), [filter]);
  const session = useReviewSession(cardFilter, settings.dailyNewLimit, settings.dailyNewGrammarLimit);
  const [revealed, setRevealed] = useState(false);
  const [furigana, setFurigana] = useState(false);
  const [autoplay, setAutoplay] = usePref<boolean>(REVIEW_AUTOPLAY_PREF, true);
  const { colors } = useTheme();
  const insets = useSafeAreaInsets();
  const current = session.current;

  useEffect(() => setRevealed(false), [current]);

  // Listening cards play on show; other cards play when the answer is revealed.
  useEffect(() => {
    if (!current || !autoplay || current.kind !== 'word') return;
    const shouldPlay = current.card.type === 'listening' ? !revealed : revealed;
    if (shouldPlay) {
      void playAudio({ kind: 'word', wordId: current.word.id, text: current.word.lemma, reading: current.word.reading });
    }
  }, [current, revealed, autoplay]);

  // Push the reviews when leaving the screen.
  useEffect(() => () => void syncNow(), []);

  async function onUndo() {
    const r = await session.undo();
    if (r === 'synced') showMessage(rz.session.undoFailed);
  }

  // Keyboard shortcuts on the web: space = show answer, 1–4 = rate, Z = undo, R = replay.
  const keyRef = useRef<(e: KeyboardEvent) => void>(() => undefined);
  keyRef.current = (e: KeyboardEvent) => {
    if (!current || e.metaKey || e.ctrlKey || e.altKey) return;
    const target = e.target as HTMLElement | null;
    if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA')) return;
    if (e.key === ' ' || e.key === 'Enter') {
      e.preventDefault();
      if (!revealed) setRevealed(true);
      else void session.rate(3);
    } else if (revealed && ['1', '2', '3', '4'].includes(e.key)) {
      void session.rate(Number(e.key) as ReviewRating);
    } else if (e.key === 'z' || e.key === 'Z') {
      void onUndo();
    } else if ((e.key === 'r' || e.key === 'R') && current.kind === 'word') {
      void playAudio({ kind: 'word', wordId: current.word.id, text: current.word.lemma, reading: current.word.reading });
    }
  };
  useEffect(() => {
    if (Platform.OS !== 'web' || typeof document === 'undefined') return;
    const handler = (e: KeyboardEvent) => keyRef.current(e);
    document.addEventListener('keydown', handler);
    return () => document.removeEventListener('keydown', handler);
  }, []);

  const done = session.stats.reviewed;
  const left = session.remaining.fresh + session.remaining.learning + session.remaining.review;

  const headerRight = () => (
    <View style={styles.headerButtons}>
      <IconButton
        icon={furigana ? 'text' : 'text-outline'}
        color={furigana ? colors.primary : colors.textSecondary}
        accessibilityLabel={furigana ? rz.session.furiganaOff : rz.session.furiganaOn}
        onPress={() => setFurigana((v) => !v)}
      />
      <IconButton
        icon={autoplay ? 'volume-high-outline' : 'volume-mute-outline'}
        color={autoplay ? colors.primary : colors.textSecondary}
        accessibilityLabel={autoplay ? rz.session.autoplayOn : rz.session.autoplayOff}
        onPress={() => setAutoplay(!autoplay)}
      />
      <IconButton icon="arrow-undo-outline" accessibilityLabel={rz.session.undo} disabled={!session.canUndo} onPress={() => void onUndo()} />
    </View>
  );

  if (session.status === 'loading') return <LoadingView message={rz.session.loading} />;
  if (session.status === 'error') return <ErrorView error={session.error} onRetry={() => void session.reload()} />;
  if (session.status === 'finished' || !current) {
    return (
      <>
        <Stack.Screen options={{ title: zh.screens.reviewSession, headerRight: undefined }} />
        <Summary session={session} />
      </>
    );
  }

  return (
    <Screen padded={false}>
      <Stack.Screen options={{ title: rz.session.progressLabel(done, done + left), headerRight }} />
      <View style={styles.counters}>
        <AppText variant="label" color={colors.warning}>{`${rz.session.remainingNew} ${session.remaining.fresh}`}</AppText>
        <AppText variant="label" color={colors.danger}>{`${rz.session.remainingLearning} ${session.remaining.learning}`}</AppText>
        <AppText variant="label" color={colors.primary}>{`${rz.session.remainingReview} ${session.remaining.review}`}</AppText>
      </View>
      <Screen scroll contentContainerStyle={styles.cardContent} edges={[]}>
        <CardFace item={current} revealed={revealed} showFurigana={furigana} />
      </Screen>
      <View style={[styles.bottom, { paddingBottom: Math.max(insets.bottom, 12), borderTopColor: colors.divider, backgroundColor: colors.surface }]}>
        {revealed ? (
          <View style={styles.ratings}>
            {RATINGS.map((r) => (
              <Pressable
                key={r}
                onPress={() => void session.rate(r)}
                accessibilityRole="button"
                accessibilityLabel={
                  session.previews ? rz.session.rateHint(ratingLabel(r), session.previews[r].label) : ratingLabel(r)
                }
                style={({ pressed }) => [
                  styles.rating,
                  { backgroundColor: pressed ? colors.surfacePressed : colors.surfaceAlt, borderColor: colors.rating[r] },
                ]}
              >
                <AppText variant="caption" tone="muted">
                  {session.previews ? session.previews[r].label : ' '}
                </AppText>
                <AppText variant="bodyStrong" color={colors.rating[r]}>
                  {ratingLabel(r)}
                </AppText>
              </Pressable>
            ))}
          </View>
        ) : (
          <Button title={rz.session.showAnswer} size="lg" fullWidth onPress={() => setRevealed(true)} />
        )}
        {Platform.OS === 'web' ? (
          <AppText variant="caption" tone="muted" align="center">
            {rz.session.keyboardHint}
          </AppText>
        ) : null}
      </View>
    </Screen>
  );
}

function Summary({ session }: { session: ReviewSession }) {
  const { colors } = useTheme();
  const [sync, setSync] = useState<SyncOutcome | 'running' | null>(null);
  const { stats } = session;

  useEffect(() => {
    if (stats.reviewed === 0) return;
    let cancelled = false;
    setSync('running');
    void syncNow().then((o) => {
      if (!cancelled) setSync(o);
    });
    return () => {
      cancelled = true;
    };
  }, [stats.reviewed]);

  if (stats.reviewed === 0) {
    return <EmptyState icon="checkmark-done-circle-outline" title={rz.summary.nothing} message={rz.summary.nothingHint} actionLabel={rz.summary.done} onAction={() => router.back()} />;
  }

  const accuracy = stats.reviewed ? (stats.reviewed - stats.again) / stats.reviewed : 0;
  const minutes = (Date.now() - stats.startedAt) / 60_000;
  const syncText =
    sync === 'running'
      ? rz.summary.syncing
      : sync?.status === 'ok'
        ? rz.summary.synced
        : sync?.status === 'error'
          ? sync.offline
            ? rz.summary.offline
            : rz.summary.syncFailed
          : '';

  return (
    <Screen scroll contentContainerStyle={styles.summary}>
      <AppText variant="title" align="center">
        {rz.summary.title}
      </AppText>
      <View style={styles.tiles}>
        <Tile label={rz.summary.reviewed} value={String(stats.reviewed)} />
        <Tile label={rz.summary.accuracy} value={`${Math.round(accuracy * 100)}%`} />
        <Tile label={rz.summary.newLearned} value={String(stats.newLearned)} />
        <Tile label={rz.summary.time} value={rz.summary.minutes(minutes)} />
      </View>
      <Surface style={styles.dist}>
        <AppText variant="label" tone="secondary">
          {rz.summary.ratings}
        </AppText>
        {RATINGS.map((r) => (
          <View key={r} style={styles.distRow}>
            <AppText variant="body" color={colors.rating[r]} style={styles.distLabel}>
              {ratingLabel(r)}
            </AppText>
            <View style={[styles.distBar, { backgroundColor: colors.surfaceAlt }]}>
              <View style={{ width: `${(stats.ratings[r] / stats.reviewed) * 100}%`, backgroundColor: colors.rating[r], height: '100%' }} />
            </View>
            <AppText variant="caption" tone="secondary" style={styles.distCount}>
              {stats.ratings[r]}
            </AppText>
          </View>
        ))}
      </Surface>
      {session.laterDue > 0 ? (
        <AppText tone="secondary" align="center">
          {rz.summary.laterDue(session.laterDue)}
        </AppText>
      ) : null}
      {syncText ? (
        <AppText variant="caption" tone="muted" align="center">
          {syncText}
        </AppText>
      ) : null}
      <Button title={rz.summary.done} size="lg" fullWidth onPress={() => router.back()} />
      <Button title={rz.summary.continue} variant="secondary" fullWidth onPress={() => void session.reload()} />
    </Screen>
  );
}

function Tile({ label, value }: { label: string; value: string }) {
  return (
    <Surface style={styles.tile}>
      <AppText variant="heading">{value}</AppText>
      <AppText variant="caption" tone="secondary">
        {label}
      </AppText>
    </Surface>
  );
}

const styles = StyleSheet.create({
  headerButtons: { flexDirection: 'row', alignItems: 'center' },
  counters: { flexDirection: 'row', justifyContent: 'center', gap: 16, paddingTop: 10 },
  cardContent: { paddingVertical: 24, justifyContent: 'center' },
  bottom: { paddingHorizontal: 12, paddingTop: 12, gap: 6, borderTopWidth: StyleSheet.hairlineWidth },
  ratings: { flexDirection: 'row', gap: 8 },
  rating: {
    flex: 1,
    minHeight: MIN_TOUCH + 12,
    borderRadius: 10,
    borderWidth: 1.5,
    alignItems: 'center',
    justifyContent: 'center',
    paddingVertical: 6,
  },
  summary: { gap: 16, paddingBottom: 40 },
  tiles: { flexDirection: 'row', flexWrap: 'wrap', gap: 10 },
  tile: { flexGrow: 1, flexBasis: '45%', alignItems: 'center', gap: 2 },
  dist: { gap: 8 },
  distRow: { flexDirection: 'row', alignItems: 'center', gap: 10 },
  distLabel: { width: 40 },
  distBar: { flex: 1, height: 10, borderRadius: 5, overflow: 'hidden' },
  distCount: { width: 28, textAlign: 'right' },
});
