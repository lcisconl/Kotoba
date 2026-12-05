import Ionicons from '@expo/vector-icons/Ionicons';
import { Pressable, StyleSheet, Text, View, type StyleProp, type ViewStyle } from 'react-native';

import type { IconName } from '@/components/Button';
import { MIN_TOUCH, useTheme } from '@/theme';

export type ChipProps = {
  label: string;
  selected?: boolean;
  onPress?: () => void;
  icon?: IconName;
  /** Small count after the label. */
  count?: number;
  /** Optional accent colour (e.g. a level colour). */
  color?: string;
  style?: StyleProp<ViewStyle>;
};

/** Filter/toggle chip with a 44pt-tall touch area. */
export function Chip({ label, selected = false, onPress, icon, count, color, style }: ChipProps) {
  const { colors } = useTheme();
  const accent = color ?? colors.primary;
  const fg = selected ? (color ? '#FFFFFF' : colors.onPrimary) : colors.text;
  return (
    <Pressable
      onPress={onPress}
      disabled={!onPress}
      accessibilityRole={onPress ? 'button' : undefined}
      accessibilityState={{ selected }}
      accessibilityLabel={count != null ? `${label} ${count}` : label}
      style={({ pressed }) => [styles.touch, { opacity: pressed ? 0.75 : 1 }, style]}
    >
      <View
        style={[
          styles.chip,
          selected ? { backgroundColor: accent, borderColor: accent } : { backgroundColor: colors.surface, borderColor: colors.border },
        ]}
      >
        {icon ? <Ionicons name={icon} size={14} color={fg} /> : null}
        <Text style={[styles.label, { color: fg }]} numberOfLines={1}>
          {label}
        </Text>
        {count != null ? <Text style={[styles.count, { color: selected ? fg : colors.textMuted }]}>{count}</Text> : null}
      </View>
    </Pressable>
  );
}

const styles = StyleSheet.create({
  touch: { minHeight: MIN_TOUCH, justifyContent: 'center' },
  chip: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 4,
    paddingHorizontal: 12,
    paddingVertical: 6,
    borderRadius: 999,
    borderWidth: 1,
  },
  label: { fontSize: 14, fontWeight: '500' },
  count: { fontSize: 12 },
});
