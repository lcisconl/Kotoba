import Ionicons from '@expo/vector-icons/Ionicons';
import type { ComponentProps } from 'react';
import { ActivityIndicator, Pressable, StyleSheet, Text, View, type StyleProp, type ViewStyle } from 'react-native';

import { MIN_TOUCH, useTheme } from '@/theme';

export type IconName = ComponentProps<typeof Ionicons>['name'];

export type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'danger';

export type ButtonProps = {
  title: string;
  onPress: () => void;
  variant?: ButtonVariant;
  size?: 'sm' | 'md' | 'lg';
  icon?: IconName;
  loading?: boolean;
  disabled?: boolean;
  fullWidth?: boolean;
  accessibilityLabel?: string;
  style?: StyleProp<ViewStyle>;
};

export function Button({
  title,
  onPress,
  variant = 'primary',
  size = 'md',
  icon,
  loading = false,
  disabled = false,
  fullWidth = false,
  accessibilityLabel,
  style,
}: ButtonProps) {
  const { colors } = useTheme();
  const palette: Record<ButtonVariant, { bg: string; fg: string; border: string; pressed: string }> = {
    primary: { bg: colors.primary, fg: colors.onPrimary, border: colors.primary, pressed: colors.primary },
    secondary: { bg: colors.surface, fg: colors.text, border: colors.border, pressed: colors.surfacePressed },
    ghost: { bg: 'transparent', fg: colors.primary, border: 'transparent', pressed: colors.surfacePressed },
    danger: { bg: colors.danger, fg: '#FFFFFF', border: colors.danger, pressed: colors.danger },
  };
  const p = palette[variant];
  const inactive = disabled || loading;
  const height = size === 'sm' ? 36 : size === 'lg' ? 52 : MIN_TOUCH;
  const fontSize = size === 'sm' ? 14 : size === 'lg' ? 17 : 16;
  return (
    <Pressable
      onPress={onPress}
      disabled={inactive}
      accessibilityRole="button"
      accessibilityLabel={accessibilityLabel ?? title}
      accessibilityState={{ disabled: inactive, busy: loading }}
      hitSlop={size === 'sm' ? 4 : 0}
      style={({ pressed }) => [
        styles.base,
        {
          minHeight: height,
          backgroundColor: pressed ? p.pressed : p.bg,
          borderColor: p.border,
          opacity: inactive ? 0.5 : pressed && (variant === 'primary' || variant === 'danger') ? 0.85 : 1,
          paddingHorizontal: size === 'sm' ? 12 : 18,
        },
        fullWidth && styles.fullWidth,
        style,
      ]}
    >
      <View style={styles.content}>
        {loading ? (
          <ActivityIndicator size="small" color={p.fg} />
        ) : icon ? (
          <Ionicons name={icon} size={fontSize + 2} color={p.fg} />
        ) : null}
        <Text style={[styles.title, { color: p.fg, fontSize }]} numberOfLines={1}>
          {title}
        </Text>
      </View>
    </Pressable>
  );
}

export type IconButtonProps = {
  icon: IconName;
  onPress: () => void;
  /** Required: icon-only buttons need a spoken label. */
  accessibilityLabel: string;
  size?: number;
  color?: string;
  disabled?: boolean;
  /** Filled circular background. */
  filled?: boolean;
  style?: StyleProp<ViewStyle>;
};

/** Icon-only button with a 44pt touch target. */
export function IconButton({ icon, onPress, accessibilityLabel, size = 22, color, disabled = false, filled = false, style }: IconButtonProps) {
  const { colors } = useTheme();
  return (
    <Pressable
      onPress={onPress}
      disabled={disabled}
      accessibilityRole="button"
      accessibilityLabel={accessibilityLabel}
      accessibilityState={{ disabled }}
      style={({ pressed }) => [
        styles.icon,
        filled && { backgroundColor: colors.surfaceAlt },
        pressed && { backgroundColor: colors.surfacePressed },
        disabled && { opacity: 0.4 },
        style,
      ]}
    >
      <Ionicons name={icon} size={size} color={color ?? colors.text} />
    </Pressable>
  );
}

const styles = StyleSheet.create({
  base: {
    borderRadius: 10,
    borderWidth: StyleSheet.hairlineWidth,
    alignItems: 'center',
    justifyContent: 'center',
  },
  fullWidth: { alignSelf: 'stretch' },
  content: { flexDirection: 'row', alignItems: 'center', gap: 6 },
  title: { fontWeight: '600' },
  icon: {
    minWidth: MIN_TOUCH,
    minHeight: MIN_TOUCH,
    borderRadius: MIN_TOUCH / 2,
    alignItems: 'center',
    justifyContent: 'center',
  },
});
