import { Pressable, StyleSheet, Text, View, type StyleProp, type ViewStyle } from 'react-native';

import type { WordStatus } from '@/api/types';
import { statusLabel } from '@/i18n/zh';
import { MIN_TOUCH, useTheme } from '@/theme';

export type StatusChipProps = {
  status: WordStatus;
  /** Highlighted (e.g. the current status in a status picker). */
  selected?: boolean;
  onPress?: () => void;
  size?: 'sm' | 'md';
  style?: StyleProp<ViewStyle>;
};

/** Word status pill (未学 / 学习中 / 已掌握 / 已忽略). Pressable when `onPress` is given. */
export function StatusChip({ status, selected = false, onPress, size = 'sm', style }: StatusChipProps) {
  const { colors } = useTheme();
  const color = colors.status[status];
  const md = size === 'md';
  const content = (
    <View
      style={[
        styles.chip,
        md ? styles.md : styles.sm,
        { borderColor: color, backgroundColor: selected ? color : 'transparent' },
        style,
      ]}
    >
      <View style={[styles.dot, { backgroundColor: selected ? colors.surface : color }]} />
      <Text style={[md ? styles.textMd : styles.textSm, { color: selected ? colors.surface : color }]}>{statusLabel(status)}</Text>
    </View>
  );
  if (!onPress) return content;
  return (
    <Pressable
      onPress={onPress}
      accessibilityRole="button"
      accessibilityState={{ selected }}
      accessibilityLabel={statusLabel(status)}
      hitSlop={md ? 4 : 10}
      style={({ pressed }) => [{ minHeight: md ? MIN_TOUCH : undefined, justifyContent: 'center', opacity: pressed ? 0.7 : 1 }]}
    >
      {content}
    </Pressable>
  );
}

const styles = StyleSheet.create({
  chip: {
    flexDirection: 'row',
    alignItems: 'center',
    alignSelf: 'flex-start',
    borderWidth: 1,
    borderRadius: 999,
    gap: 5,
  },
  sm: { paddingHorizontal: 8, paddingVertical: 2 },
  md: { paddingHorizontal: 12, paddingVertical: 6 },
  dot: { width: 6, height: 6, borderRadius: 3 },
  textSm: { fontSize: 12, lineHeight: 16, fontWeight: '600' },
  textMd: { fontSize: 14, lineHeight: 19, fontWeight: '600' },
});
