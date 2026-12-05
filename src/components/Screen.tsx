import type { ReactElement, ReactNode } from 'react';
import { ScrollView, StyleSheet, View, type RefreshControlProps, type StyleProp, type ViewStyle } from 'react-native';
import { SafeAreaView, type Edge } from 'react-native-safe-area-context';

import { SCREEN_PADDING, useTheme } from '@/theme';

export type ScreenProps = {
  children: ReactNode;
  /** Wrap content in a ScrollView (default false — use FlatList yourself for long lists). */
  scroll?: boolean;
  /** Horizontal 16pt gutter (default true). */
  padded?: boolean;
  /** Safe-area edges to pad (default left/right; headers and tab bars handle top/bottom). */
  edges?: Edge[];
  refreshControl?: ReactElement<RefreshControlProps>;
  style?: StyleProp<ViewStyle>;
  contentContainerStyle?: StyleProp<ViewStyle>;
  /** Max content width on tablets/web (default 760). */
  maxWidth?: number;
};

/** Themed screen container. */
export function Screen({
  children,
  scroll = false,
  padded = true,
  edges = ['left', 'right'],
  refreshControl,
  style,
  contentContainerStyle,
  maxWidth = 760,
}: ScreenProps) {
  const { colors } = useTheme();
  const inner = [styles.inner, { maxWidth }, padded && styles.padded, contentContainerStyle];
  return (
    <SafeAreaView edges={edges} style={[styles.root, { backgroundColor: colors.background }, style]}>
      {scroll ? (
        <ScrollView
          contentContainerStyle={[styles.scrollContent, inner]}
          refreshControl={refreshControl}
          keyboardShouldPersistTaps="handled"
          keyboardDismissMode="on-drag"
        >
          {children}
        </ScrollView>
      ) : (
        <View style={[styles.fill, inner]}>{children}</View>
      )}
    </SafeAreaView>
  );
}

const styles = StyleSheet.create({
  root: { flex: 1 },
  fill: { flex: 1 },
  inner: { width: '100%', alignSelf: 'center' },
  padded: { paddingHorizontal: SCREEN_PADDING },
  scrollContent: { flexGrow: 1, paddingVertical: SCREEN_PADDING },
});
