import { QueryClientProvider } from '@tanstack/react-query';
import { Stack, ThemeProvider } from 'expo-router';
import * as SplashScreen from 'expo-splash-screen';
import { StatusBar } from 'expo-status-bar';
import { useEffect } from 'react';
import { StyleSheet } from 'react-native';
import { GestureHandlerRootView } from 'react-native-gesture-handler';
import { SafeAreaProvider } from 'react-native-safe-area-context';

import { queryClient, wireQueryClientToPlatform } from '@/api/queryClient';
import { zh } from '@/i18n/zh';
import { useSession } from '@/state/session';
import { startAutoSync } from '@/sync';
import { useNavigationTheme, useTheme } from '@/theme';

void SplashScreen.preventAutoHideAsync().catch(() => undefined);

/**
 * Root: providers (gesture handler, safe area, TanStack Query, navigation theme),
 * session bootstrap, the auth gate (Stack.Protected → /login when signed out) and auto-sync.
 */
export default function RootLayout() {
  const status = useSession((s) => s.status);
  const navTheme = useNavigationTheme();
  const { colors } = useTheme();

  useEffect(() => {
    void useSession.getState().bootstrap();
    return wireQueryClientToPlatform();
  }, []);

  useEffect(() => {
    if (status !== 'loading') void SplashScreen.hideAsync().catch(() => undefined);
    if (status === 'signedIn') return startAutoSync();
    return undefined;
  }, [status]);

  if (status === 'loading') return null;

  const signedIn = status === 'signedIn';

  return (
    <GestureHandlerRootView style={styles.root}>
      <SafeAreaProvider>
        <QueryClientProvider client={queryClient}>
          <ThemeProvider value={navTheme}>
            <Stack
              screenOptions={{
                headerBackButtonDisplayMode: 'minimal',
                headerTintColor: colors.primary,
                headerTitleStyle: { color: colors.text },
                headerStyle: { backgroundColor: colors.surface },
                contentStyle: { backgroundColor: colors.background },
              }}
            >
              <Stack.Protected guard={signedIn}>
                <Stack.Screen name="(tabs)" options={{ headerShown: false }} />
                <Stack.Screen name="import/text" options={{ title: zh.screens.importText }} />
                <Stack.Screen name="import/image" options={{ title: zh.screens.importImage }} />
                <Stack.Screen name="source/[id]" options={{ title: zh.screens.source }} />
                <Stack.Screen name="word/[id]" options={{ title: zh.screens.word }} />
                <Stack.Screen name="grammar/[id]" options={{ title: zh.screens.grammar }} />
                <Stack.Screen name="levels/index" options={{ title: zh.screens.levels }} />
                <Stack.Screen name="levels/[level]" options={{ title: zh.screens.levels }} />
                <Stack.Screen name="review/session" options={{ title: zh.screens.reviewSession, gestureEnabled: false }} />
                <Stack.Screen name="stats" options={{ title: zh.screens.stats }} />
                <Stack.Screen name="settings" options={{ title: zh.screens.settings }} />
                <Stack.Screen name="sessions" options={{ title: zh.screens.sessions }} />
                <Stack.Screen name="admin/index" options={{ title: zh.screens.admin }} />
                <Stack.Screen name="about" options={{ title: zh.screens.about }} />
              </Stack.Protected>
              <Stack.Protected guard={!signedIn}>
                <Stack.Screen name="login" options={{ headerShown: false }} />
              </Stack.Protected>
            </Stack>
            <StatusBar style="auto" />
          </ThemeProvider>
        </QueryClientProvider>
      </SafeAreaProvider>
    </GestureHandlerRootView>
  );
}

const styles = StyleSheet.create({
  root: { flex: 1 },
});
