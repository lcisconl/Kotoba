import Ionicons from '@expo/vector-icons/Ionicons';
import Constants from 'expo-constants';
import { router } from 'expo-router';
import { useState } from 'react';
import { Platform, StyleSheet, View } from 'react-native';

import { errorMessage } from '@/api/errors';
import { exportWords } from '@/api/files';
import { AppText, Button, ListRow, Screen, SectionHeader, Surface } from '@/components';
import { accountStrings as s } from '@/features/account/strings';
import { zh } from '@/i18n/zh';
import { useIsAdmin, useSession, useUser } from '@/state';
import { useSyncStatus } from '@/sync';
import { useTheme } from '@/theme';
import { confirmAction, showMessage } from '@/utils/dialogs';

/** Me tab: account, links to settings/stats/levels/sessions/admin/about, export, logout. */
export default function MeScreen() {
  const { colors } = useTheme();
  const user = useUser();
  const isAdmin = useIsAdmin();
  const serverUrl = useSession((st) => st.serverUrl);
  const pending = useSyncStatus((st) => st.pendingCount);
  const [exporting, setExporting] = useState<'csv' | 'anki' | null>(null);
  const [loggingOut, setLoggingOut] = useState(false);

  async function doExport(kind: 'csv' | 'anki') {
    setExporting(kind);
    try {
      await exportWords(kind);
      if (Platform.OS === 'web') showMessage(s.me.exportStartedWeb);
    } catch (e) {
      showMessage(s.me.exportFailed, errorMessage(e));
    } finally {
      setExporting(null);
    }
  }

  async function logout() {
    const ok = await confirmAction({ title: zh.auth.logout, message: zh.auth.logoutConfirm, confirmLabel: zh.auth.logout, destructive: true });
    if (!ok) return;
    setLoggingOut(true);
    try {
      await useSession.getState().logout();
    } finally {
      setLoggingOut(false);
    }
  }

  return (
    <Screen scroll contentContainerStyle={styles.content}>
      <Surface style={styles.account}>
        <View style={[styles.avatar, { backgroundColor: colors.primaryMuted }]}>
          <Ionicons name="person" size={28} color={colors.primary} />
        </View>
        <View style={styles.flex}>
          <AppText variant="heading">{user?.username ?? ''}</AppText>
          <AppText variant="caption" tone="secondary">
            {user ? zh.me.role[user.role] : ''}
          </AppText>
          <AppText variant="caption" tone="muted" numberOfLines={1}>
            {`${zh.me.server}：${serverUrl ?? ''}`}
          </AppText>
        </View>
      </Surface>
      <AppText variant="caption" tone="muted">
        {pending > 0 ? s.me.syncPending(pending) : s.me.syncUpToDate}
      </AppText>

      <SectionHeader title={s.me.learning} />
      <ListRow title={zh.me.settings} subtitle={s.me.settingsHint} chevron onPress={() => router.push('/settings')} />
      <ListRow title={s.me.stats} chevron onPress={() => router.push('/stats')} />
      <ListRow title={s.me.levels} chevron onPress={() => router.push('/levels')} />

      <SectionHeader title={s.me.data} />
      <ListRow
        title={exporting === 'csv' ? zh.me.exporting : zh.me.exportCsv}
        subtitle={s.me.exportCsvHint}
        onPress={exporting ? undefined : () => void doExport('csv')}
        disabled={exporting != null}
      />
      <ListRow
        title={exporting === 'anki' ? zh.me.exporting : zh.me.exportAnki}
        subtitle={s.me.exportAnkiHint}
        onPress={exporting ? undefined : () => void doExport('anki')}
        disabled={exporting != null}
      />

      <SectionHeader title={s.me.account} />
      <ListRow title={zh.me.sessions} subtitle={s.me.sessionsHint} chevron onPress={() => router.push('/sessions')} />
      {isAdmin ? <ListRow title={zh.me.admin} subtitle={s.me.adminHint} chevron onPress={() => router.push('/admin')} /> : null}

      <SectionHeader title={s.me.other} />
      <ListRow title={zh.me.about} subtitle={s.me.aboutHint} chevron onPress={() => router.push('/about')} />

      <Button title={zh.auth.logout} variant="danger" icon="log-out-outline" onPress={() => void logout()} loading={loggingOut} style={styles.logout} />
      <AppText variant="caption" tone="muted" align="center">
        {zh.me.version(Constants.expoConfig?.version ?? '1.0.0')}
      </AppText>
    </Screen>
  );
}

const styles = StyleSheet.create({
  content: { gap: 8, paddingBottom: 40 },
  flex: { flex: 1 },
  account: { flexDirection: 'row', alignItems: 'center', gap: 14 },
  avatar: { width: 52, height: 52, borderRadius: 26, alignItems: 'center', justifyContent: 'center' },
  logout: { marginTop: 24 },
});
