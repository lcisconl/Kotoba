import { useEffect, useRef, useState, type ReactNode } from 'react';
import {
  Animated,
  KeyboardAvoidingView,
  Modal,
  PanResponder,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  View,
  useWindowDimensions,
  type DimensionValue,
  type StyleProp,
  type ViewStyle,
} from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { useTheme } from '@/theme';

export type SheetProps = {
  /** Controlled visibility. */
  visible: boolean;
  /**
   * Called when the user dismisses the sheet (backdrop tap, drag down, Android back button);
   * set `visible` to false in response. The exit animation runs when `visible` turns false.
   */
  onClose: () => void;
  children: ReactNode;
  /** Fixed sheet height (e.g. '60%' or 420). Default: fit the content, at most `maxHeight`. */
  height?: DimensionValue;
  /** Maximum height as a share of the window (default 0.9). */
  maxHeightRatio?: number;
  /** Wrap children in a ScrollView (default true). Pass false when children scroll themselves. */
  scrollable?: boolean;
  /** Spoken name of the sheet for screen readers. */
  accessibilityLabel?: string;
  contentContainerStyle?: StyleProp<ViewStyle>;
};

const ANIMATION_MS = 220;
const DISMISS_DISTANCE = 90;
const DISMISS_VELOCITY = 0.9;
const useNativeDriver = Platform.OS !== 'web';

/**
 * Themed bottom sheet built on RN Modal + Animated (works the same on iOS, Android and web).
 * Slides up over a dimmed backdrop; drag the handle down, tap the backdrop or press back to close.
 *
 *   <Sheet visible={token != null} onClose={() => setToken(null)}>…</Sheet>
 */
export function Sheet({
  visible,
  onClose,
  children,
  height,
  maxHeightRatio = 0.9,
  scrollable = true,
  accessibilityLabel,
  contentContainerStyle,
}: SheetProps) {
  const { colors } = useTheme();
  const insets = useSafeAreaInsets();
  const { height: windowHeight } = useWindowDimensions();
  const [mounted, setMounted] = useState(visible);
  const progress = useRef(new Animated.Value(0)).current;
  const drag = useRef(new Animated.Value(0)).current;
  const onCloseRef = useRef(onClose);

  useEffect(() => {
    onCloseRef.current = onClose;
  }, [onClose]);

  useEffect(() => {
    if (visible) {
      setMounted(true);
      drag.setValue(0);
      Animated.timing(progress, { toValue: 1, duration: ANIMATION_MS, useNativeDriver }).start();
    } else {
      Animated.timing(progress, { toValue: 0, duration: ANIMATION_MS, useNativeDriver }).start(({ finished }) => {
        if (finished) setMounted(false);
      });
    }
  }, [visible, progress, drag]);

  const panResponder = useRef(
    PanResponder.create({
      onMoveShouldSetPanResponder: (_e, g) => g.dy > 4 && Math.abs(g.dy) > Math.abs(g.dx),
      onPanResponderMove: (_e, g) => drag.setValue(Math.max(0, g.dy)),
      onPanResponderRelease: (_e, g) => {
        if (g.dy > DISMISS_DISTANCE || g.vy > DISMISS_VELOCITY) {
          onCloseRef.current();
        } else {
          Animated.spring(drag, { toValue: 0, useNativeDriver, bounciness: 4 }).start();
        }
      },
      onPanResponderTerminate: () => {
        Animated.spring(drag, { toValue: 0, useNativeDriver, bounciness: 4 }).start();
      },
    }),
  ).current;

  if (!mounted) return null;

  const maxHeight = Math.round(windowHeight * maxHeightRatio);
  const translateY = Animated.add(
    progress.interpolate({ inputRange: [0, 1], outputRange: [Math.min(windowHeight, maxHeight + 40), 0] }),
    drag,
  );

  return (
    <Modal transparent visible animationType="none" statusBarTranslucent navigationBarTranslucent onRequestClose={() => onCloseRef.current()}>
      <View style={styles.root}>
        <Animated.View style={[StyleSheet.absoluteFill, { backgroundColor: colors.overlay, opacity: progress }]}>
          <Pressable style={StyleSheet.absoluteFill} onPress={() => onCloseRef.current()} accessibilityRole="button" accessibilityLabel="关闭" />
        </Animated.View>
        <KeyboardAvoidingView behavior={Platform.OS === 'ios' ? 'padding' : undefined} style={styles.avoider} pointerEvents="box-none">
          <Animated.View
            accessibilityViewIsModal
            accessibilityLabel={accessibilityLabel}
            style={[
              styles.panel,
              {
                backgroundColor: colors.surface,
                maxHeight,
                height,
                paddingBottom: insets.bottom,
                shadowColor: colors.shadow,
                transform: [{ translateY }],
              },
            ]}
          >
            <View {...panResponder.panHandlers} style={styles.handleArea}>
              <View style={[styles.handle, { backgroundColor: colors.border }]} />
            </View>
            {scrollable ? (
              <ScrollView
                style={styles.scroll}
                contentContainerStyle={[styles.content, contentContainerStyle]}
                keyboardShouldPersistTaps="handled"
              >
                {children}
              </ScrollView>
            ) : (
              <View style={[styles.content, styles.fill, contentContainerStyle]}>{children}</View>
            )}
          </Animated.View>
        </KeyboardAvoidingView>
      </View>
    </Modal>
  );
}

const styles = StyleSheet.create({
  root: { flex: 1, justifyContent: 'flex-end' },
  avoider: { flex: 1, justifyContent: 'flex-end' },
  panel: {
    width: '100%',
    maxWidth: 720,
    alignSelf: 'center',
    borderTopLeftRadius: 18,
    borderTopRightRadius: 18,
    overflow: 'hidden',
    shadowOpacity: 0.18,
    shadowRadius: 12,
    shadowOffset: { width: 0, height: -2 },
    elevation: 12,
  },
  handleArea: { alignItems: 'center', justifyContent: 'center', height: 28 },
  handle: { width: 40, height: 5, borderRadius: 3 },
  scroll: { flexGrow: 0, flexShrink: 1 },
  content: { paddingHorizontal: 16, paddingBottom: 16 },
  fill: { flexShrink: 1 },
});
