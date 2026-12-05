import Ionicons from '@expo/vector-icons/Ionicons';
import { ActivityIndicator, StyleSheet, View, type StyleProp, type ViewStyle } from 'react-native';

import { errorMessage, isNetworkError } from '@/api/errors';
import { AppText } from '@/components/AppText';
import { Button, type IconName } from '@/components/Button';
import { zh } from '@/i18n/zh';
import { useTheme } from '@/theme';

export type EmptyStateProps = {
  icon?: IconName;
  title: string;
  message?: string;
  actionLabel?: string;
  onAction?: () => void;
  style?: StyleProp<ViewStyle>;
};

/** Centered placeholder for empty lists ("还没有文章" + a call to action). */
export function EmptyState({ icon = 'file-tray-outline', title, message, actionLabel, onAction, style }: EmptyStateProps) {
  const { colors } = useTheme();
  return (
    <View style={[styles.container, style]}>
      <Ionicons name={icon} size={44} color={colors.textMuted} />
      <AppText variant="subheading" align="center">
        {title}
      </AppText>
      {message ? (
        <AppText tone="secondary" align="center">
          {message}
        </AppText>
      ) : null}
      {actionLabel && onAction ? <Button title={actionLabel} onPress={onAction} style={styles.action} /> : null}
    </View>
  );
}

/** Full-area spinner. */
export function LoadingView({ message, style }: { message?: string; style?: StyleProp<ViewStyle> }) {
  const { colors } = useTheme();
  return (
    <View style={[styles.container, style]} accessibilityRole="progressbar" accessibilityLabel={message ?? zh.common.loading}>
      <ActivityIndicator size="large" color={colors.primary} />
      {message ? <AppText tone="secondary">{message}</AppText> : null}
    </View>
  );
}

/** Error placeholder with the Chinese message for any thrown value and an optional retry. */
export function ErrorView({ error, onRetry, style }: { error: unknown; onRetry?: () => void; style?: StyleProp<ViewStyle> }) {
  return (
    <EmptyState
      icon={isNetworkError(error) ? 'cloud-offline-outline' : 'alert-circle-outline'}
      title={errorMessage(error)}
      actionLabel={onRetry ? zh.common.retry : undefined}
      onAction={onRetry}
      style={style}
    />
  );
}

const styles = StyleSheet.create({
  container: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    paddingHorizontal: 32,
    paddingVertical: 48,
    gap: 10,
  },
  action: { marginTop: 8 },
});
