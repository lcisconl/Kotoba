import { Text, type TextProps, type TextStyle } from 'react-native';

import { useTheme } from '@/theme';

export type TextVariant = 'title' | 'heading' | 'subheading' | 'body' | 'bodyStrong' | 'caption' | 'label';
export type TextTone = 'default' | 'secondary' | 'muted' | 'primary' | 'danger' | 'success' | 'warning' | 'onPrimary';

export type AppTextProps = TextProps & {
  variant?: TextVariant;
  tone?: TextTone;
  /** Overrides `tone`. */
  color?: string;
  align?: TextStyle['textAlign'];
};

const VARIANTS: Record<TextVariant, TextStyle> = {
  title: { fontSize: 28, lineHeight: 34, fontWeight: '700' },
  heading: { fontSize: 20, lineHeight: 26, fontWeight: '700' },
  subheading: { fontSize: 17, lineHeight: 23, fontWeight: '600' },
  body: { fontSize: 16, lineHeight: 23 },
  bodyStrong: { fontSize: 16, lineHeight: 23, fontWeight: '600' },
  caption: { fontSize: 13, lineHeight: 18 },
  label: { fontSize: 14, lineHeight: 19, fontWeight: '600' },
};

/** Themed text with a small set of typographic variants. */
export function AppText({ variant = 'body', tone = 'default', color, align, style, ...rest }: AppTextProps) {
  const { colors } = useTheme();
  const toneColor: Record<TextTone, string> = {
    default: colors.text,
    secondary: colors.textSecondary,
    muted: colors.textMuted,
    primary: colors.primary,
    danger: colors.danger,
    success: colors.success,
    warning: colors.warning,
    onPrimary: colors.onPrimary,
  };
  return <Text style={[VARIANTS[variant], { color: color ?? toneColor[tone], textAlign: align }, style]} {...rest} />;
}
