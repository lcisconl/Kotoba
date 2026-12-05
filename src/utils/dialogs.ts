import { Alert, Platform } from 'react-native';

import { zh } from '@/i18n/zh';

/**
 * Cross-platform dialogs. React Native Web implements Alert.alert as a no-op, so the web build
 * uses the browser's confirm/alert instead.
 */

export type ConfirmOptions = {
  title: string;
  message?: string;
  confirmLabel?: string;
  destructive?: boolean;
};

export function confirmAction({ title, message, confirmLabel, destructive = false }: ConfirmOptions): Promise<boolean> {
  if (Platform.OS === 'web') {
    const text = message ? `${title}\n\n${message}` : title;
    if (typeof window === 'undefined' || typeof window.confirm !== 'function') return Promise.resolve(true);
    return Promise.resolve(window.confirm(text));
  }
  return new Promise<boolean>((resolve) => {
    let settled = false;
    const done = (value: boolean) => {
      if (settled) return;
      settled = true;
      resolve(value);
    };
    Alert.alert(
      title,
      message,
      [
        { text: zh.common.cancel, style: 'cancel', onPress: () => done(false) },
        { text: confirmLabel ?? zh.common.confirm, style: destructive ? 'destructive' : 'default', onPress: () => done(true) },
      ],
      { cancelable: true, onDismiss: () => done(false) },
    );
  });
}

export function showMessage(title: string, message?: string): void {
  if (Platform.OS === 'web') {
    if (typeof window !== 'undefined' && typeof window.alert === 'function') {
      window.alert(message ? `${title}\n\n${message}` : title);
    }
    return;
  }
  Alert.alert(title, message);
}
