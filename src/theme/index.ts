import { DarkTheme, DefaultTheme, type Theme as NavigationTheme } from 'expo-router';
import { useMemo } from 'react';
import { useColorScheme } from 'react-native';

import { darkPalette, lightPalette, type Palette, type TokenPalette } from '@/theme/colors';

export { darkPalette, lightPalette, type Palette, type TokenPalette };

export const spacing = {
  xxs: 2,
  xs: 4,
  sm: 8,
  md: 12,
  lg: 16,
  xl: 24,
  xxl: 32,
} as const;

export const radius = {
  sm: 6,
  md: 10,
  lg: 16,
  pill: 999,
} as const;

export const fontSize = {
  xs: 12,
  sm: 14,
  md: 16,
  lg: 18,
  xl: 22,
  xxl: 28,
  /** Japanese body text in the reading view. */
  reading: 20,
  /** Big word on review cards. */
  display: 40,
} as const;

/** Minimum touch target (iOS HIG 44pt / Material 48dp). */
export const MIN_TOUCH = 44;

/** Sides of the screen content (phone gutter). */
export const SCREEN_PADDING = spacing.lg;

export type Theme = {
  dark: boolean;
  colors: Palette;
  spacing: typeof spacing;
  radius: typeof radius;
  fontSize: typeof fontSize;
};

export function getTheme(dark: boolean): Theme {
  return { dark, colors: dark ? darkPalette : lightPalette, spacing, radius, fontSize };
}

const lightTheme = getTheme(false);
const darkTheme = getTheme(true);

/** Current theme (follows the system light/dark setting). */
export function useTheme(): Theme {
  const scheme = useColorScheme();
  return scheme === 'dark' ? darkTheme : lightTheme;
}

/** React Navigation theme matching our palette (headers, tab bar, backgrounds). */
export function useNavigationTheme(): NavigationTheme {
  const theme = useTheme();
  return useMemo(() => {
    const base = theme.dark ? DarkTheme : DefaultTheme;
    const c = theme.colors;
    return {
      ...base,
      colors: {
        ...base.colors,
        primary: c.primary,
        background: c.background,
        card: c.surface,
        text: c.text,
        border: c.divider,
        notification: c.danger,
      },
    };
  }, [theme]);
}
