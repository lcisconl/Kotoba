import Ionicons from '@expo/vector-icons/Ionicons';
import { Tabs } from 'expo-router/js-tabs';
import type { ComponentProps } from 'react';
import type { ColorValue } from 'react-native';

import { zh } from '@/i18n/zh';
import { useLocalReviewCounts } from '@/sync';
import { useTheme } from '@/theme';

type IconName = ComponentProps<typeof Ionicons>['name'];

function tabIcon(active: IconName, inactive: IconName) {
  function TabIcon({ color, size, focused }: { color: ColorValue; size: number; focused: boolean }) {
    return <Ionicons name={focused ? active : inactive} size={size} color={typeof color === 'number' || color == null ? undefined : color} />;
  }
  return TabIcon;
}

/** Bottom tabs: 阅读 / 词库 / 复习 / 我的. */
export default function TabsLayout() {
  const { colors } = useTheme();
  const counts = useLocalReviewCounts();
  const todo = (counts.data?.dueCount ?? 0) + (counts.data?.newCount ?? 0);

  return (
    <Tabs
      screenOptions={{
        tabBarActiveTintColor: colors.primary,
        tabBarInactiveTintColor: colors.textMuted,
        tabBarStyle: { backgroundColor: colors.tabBar, borderTopColor: colors.divider },
        headerStyle: { backgroundColor: colors.surface },
        headerTitleStyle: { color: colors.text },
        headerShadowVisible: false,
      }}
    >
      <Tabs.Screen name="index" options={{ title: zh.tabs.reading, tabBarIcon: tabIcon('book', 'book-outline') }} />
      <Tabs.Screen name="library" options={{ title: zh.tabs.library, tabBarIcon: tabIcon('albums', 'albums-outline') }} />
      <Tabs.Screen
        name="review"
        options={{
          title: zh.tabs.review,
          tabBarIcon: tabIcon('layers', 'layers-outline'),
          tabBarBadge: todo > 0 ? (todo > 99 ? '99+' : todo) : undefined,
          tabBarBadgeStyle: { backgroundColor: colors.danger },
        }}
      />
      <Tabs.Screen name="me" options={{ title: zh.tabs.me, tabBarIcon: tabIcon('person-circle', 'person-circle-outline') }} />
    </Tabs>
  );
}
