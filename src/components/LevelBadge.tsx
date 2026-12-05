import { StyleSheet, Text, View, type StyleProp, type ViewStyle } from 'react-native';

import type { JlptLevel } from '@/api/types';
import { levelLabel } from '@/i18n/zh';
import { useTheme } from '@/theme';

export type LevelBadgeProps = {
  level: JlptLevel | null | undefined;
  /** Estimated level → "约N2" with a dashed outline. */
  estimated?: boolean;
  size?: 'sm' | 'md';
  /** Render "未分级" for a null level instead of nothing. */
  showUnknown?: boolean;
  style?: StyleProp<ViewStyle>;
};

/** JLPT level pill: "N3", "约N2", "超纲". */
export function LevelBadge({ level, estimated = false, size = 'sm', showUnknown = false, style }: LevelBadgeProps) {
  const { colors } = useTheme();
  if (!level && !showUnknown) return null;
  const color = level ? colors.level[level] : colors.textMuted;
  const label = levelLabel(level ?? null, estimated && !!level);
  const md = size === 'md';
  return (
    <View
      style={[
        styles.badge,
        md ? styles.md : styles.sm,
        estimated
          ? { borderColor: color, borderStyle: 'dashed', backgroundColor: 'transparent' }
          : { borderColor: color, backgroundColor: color },
        style,
      ]}
      accessibilityLabel={`等级 ${label}`}
    >
      <Text style={[md ? styles.textMd : styles.textSm, { color: estimated ? color : '#FFFFFF' }]} numberOfLines={1}>
        {label}
      </Text>
    </View>
  );
}

const styles = StyleSheet.create({
  badge: {
    borderWidth: 1,
    borderRadius: 6,
    alignSelf: 'flex-start',
    alignItems: 'center',
    justifyContent: 'center',
  },
  sm: { paddingHorizontal: 5, paddingVertical: 1, minWidth: 28 },
  md: { paddingHorizontal: 8, paddingVertical: 3, minWidth: 36 },
  textSm: { fontSize: 11, lineHeight: 15, fontWeight: '700' },
  textMd: { fontSize: 13, lineHeight: 18, fontWeight: '700' },
});
