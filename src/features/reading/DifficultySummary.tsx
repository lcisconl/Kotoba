import { StyleSheet, View, type StyleProp, type ViewStyle } from 'react-native';

import type { ArticleDifficulty } from '@/api/types';
import { AppText, LevelBadge, LevelDistributionBar } from '@/components';
import { gz } from '@/features/grammar/strings';
import { zh } from '@/i18n/zh';
import { useTheme } from '@/theme';

/**
 * Coverage, suggested level and level distribution of an article. The suggested level is the
 * harder of the vocabulary and grammar levels, shown split as 「词汇 N4 · 语法 N3」.
 */
export function DifficultySummary({
  difficulty,
  compact = false,
  style,
}: {
  difficulty: ArticleDifficulty;
  compact?: boolean;
  style?: StyleProp<ViewStyle>;
}) {
  const { colors } = useTheme();
  const pct = Math.round(difficulty.coverage * 100);
  // Snapshots stored before grammar detection have no grammar fields.
  const overall = difficulty.overallLevel ?? difficulty.suggestedLevel;
  const grammarLevel = difficulty.grammarSuggestedLevel ?? null;
  const grammarCount = difficulty.grammarCount ?? 0;
  return (
    <View style={[styles.root, style]}>
      <View style={styles.row}>
        <View style={styles.coverage}>
          <View style={[styles.meter, { backgroundColor: colors.surfaceAlt }]}>
            <View style={[styles.meterFill, { width: `${pct}%`, backgroundColor: colors.success }]} />
          </View>
          <AppText variant="caption" tone="secondary">
            {zh.reading.coverageValue(difficulty.coverage)}
          </AppText>
        </View>
        {overall ? (
          <View style={styles.suggested}>
            {!compact ? (
              <AppText variant="caption" tone="muted">
                {zh.reading.suggestedLevel}
              </AppText>
            ) : null}
            <LevelBadge level={overall} />
          </View>
        ) : null}
        {!compact ? (
          <AppText variant="caption" tone="muted">
            {zh.reading.tokenCount(difficulty.tokenCount)}
          </AppText>
        ) : null}
      </View>
      {difficulty.suggestedLevel || grammarLevel ? (
        <View style={styles.split}>
          <AppText variant="caption" tone="muted">
            {gz.difficulty.words}
          </AppText>
          <LevelBadge level={difficulty.suggestedLevel} showUnknown />
          <AppText variant="caption" tone="muted">
            {`· ${gz.difficulty.grammar}`}
          </AppText>
          {grammarLevel ? (
            <LevelBadge level={grammarLevel} />
          ) : (
            <AppText variant="caption" tone="muted">
              —
            </AppText>
          )}
          {!compact && grammarCount > 0 ? (
            <AppText variant="caption" tone="muted">
              {gz.difficulty.grammarCount(grammarCount)}
            </AppText>
          ) : null}
        </View>
      ) : null}
      {difficulty.tokenCount > 0 ? <LevelDistributionBar distribution={difficulty.distribution} showLegend={!compact} /> : null}
    </View>
  );
}

const styles = StyleSheet.create({
  root: { gap: 8 },
  row: { flexDirection: 'row', alignItems: 'center', gap: 12 },
  coverage: { flex: 1, gap: 4 },
  meter: { height: 6, borderRadius: 3, overflow: 'hidden' },
  meterFill: { height: 6, borderRadius: 3 },
  suggested: { flexDirection: 'row', alignItems: 'center', gap: 6 },
  split: { flexDirection: 'row', alignItems: 'center', gap: 6, flexWrap: 'wrap' },
});
