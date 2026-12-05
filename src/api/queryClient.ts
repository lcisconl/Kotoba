import { focusManager, onlineManager, QueryClient } from '@tanstack/react-query';
import * as Network from 'expo-network';
import { AppState, Platform, type AppStateStatus } from 'react-native';

import { ApiError } from '@/api/errors';

/** Shared QueryClient (provided in app/_layout.tsx). */
export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 30_000,
      gcTime: 10 * 60_000,
      retry: (failureCount, error) => {
        // Do not retry client errors (4xx); retry network/5xx up to twice.
        if (error instanceof ApiError && error.status >= 400 && error.status < 500) return false;
        return failureCount < 2;
      },
      refetchOnWindowFocus: true,
    },
    mutations: {
      retry: false,
    },
  },
});

let wired = false;

/**
 * Connects TanStack Query to React Native app focus and network state (web uses the browser's
 * own focus/online events). Safe to call more than once.
 */
export function wireQueryClientToPlatform(): () => void {
  if (wired || Platform.OS === 'web') return () => undefined;
  wired = true;
  const appStateSub = AppState.addEventListener('change', (status: AppStateStatus) => {
    focusManager.setFocused(status === 'active');
  });
  const netSub = Network.addNetworkStateListener((state) => {
    // Only "connected" matters: the server usually lives on the LAN, so a network without
    // internet access (isInternetReachable = false) can still reach it.
    onlineManager.setOnline(state.isConnected !== false);
  });
  return () => {
    appStateSub.remove();
    netSub.remove();
    wired = false;
  };
}
