import { StyleSheet, Text, View, type StyleProp, type ViewStyle } from 'react-native';

import { JLPT_LEVELS, type JlptLevel } from '@/api/types';
import { levelLabel } from '@/i18n/zh';
import { useTheme } from '@/theme';

export type LevelDistributionBarProps = {
  /** Token counts per level (ArticleDifficulty.distribution). */
  distribution: Partial<Record<JlptLevel, number>>;
  height?: number;
  /** Show a legend with percentages under the bar. */
  showLegend?: boolean;
  style?: StyleProp<ViewStyle>;
};

/** Stacked horizontal bar N5 → N1 → 超纲. */
export function LevelDistributionBar({ distribution, height = 8, showLegend = false, style }: LevelDistributionBarProps) {
  const { colors } = useTheme();
  const total = JLPT_LEVELS.reduce((sum, l) => sum + (distribution[l] ?? 0), 0);
  const parts = JLPT_LEVELS.map((l) => ({ level: l, count: distribution[l] ?? 0 })).filter((p) => p.count > 0);
  const summary = parts.map((p) => `${levelLabel(p.level)} ${Math.round((p.count / Math.max(1, total)) * 100)}%`).join('，');
  return (
    <View style={style} accessible accessibilityLabel={`等级分布：${summary || '无'}`}>
      <View style={[styles.bar, { height, borderRadius: height / 2, backgroundColor: colors.surfaceAlt }]}>
        {total > 0
          ? parts.map((p) => <View key={p.level} style={{ flex: p.count, backgroundColor: colors.level[p.level] }} />)
          : null}
      </View>
      {showLegend && total > 0 ? (
        <View style={styles.legend}>
          {parts.map((p) => (
            <View key={p.level} style={styles.legendItem}>
              <View style={[styles.swatch, { backgroundColor: colors.level[p.level] }]} />
              <Text style={[styles.legendText, { color: colors.textSecondary }]}>
                {levelLabel(p.level)} {Math.round((p.count / total) * 100)}%
              </Text>
            </View>
          ))}
        </View>
      ) : null}
    </View>
  );
}

const styles = StyleSheet.create({
  bar: { flexDirection: 'row', overflow: 'hidden', width: '100%' },
  legend: { flexDirection: 'row', flexWrap: 'wrap', gap: 10, marginTop: 6 },
  legendItem: { flexDirection: 'row', alignItems: 'center', gap: 4 },
  swatch: { width: 8, height: 8, borderRadius: 2 },
  legendText: { fontSize: 12 },
});
