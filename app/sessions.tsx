import { useMutation, useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { RefreshControl, StyleSheet, View } from 'react-native';

import { changePassword, listSessions, revokeSession } from '@/api/client';
import { errorMessage, hasErrorCode } from '@/api/errors';
import { queryClient } from '@/api/queryClient';
import { qk } from '@/api/queryKeys';
import { PASSWORD_MAX_LENGTH, PASSWORD_MIN_LENGTH, type DeviceSession } from '@/api/types';
import { AppText, Button, ErrorView, LoadingView, Screen, SectionHeader, Surface, TextField } from '@/components';
import { accountStrings as s } from '@/features/account/strings';
import { zh } from '@/i18n/zh';
import { confirmAction, showMessage } from '@/utils/dialogs';
import { formatDateTime, formatRelativeTime } from '@/utils/time';

/** Signed-in devices (revoke) and password change. */
export default function SessionsScreen() {
  const sessions = useQuery({ queryKey: qk.sessions, queryFn: listSessions });
  const revoke = useMutation({
    mutationFn: (id: number) => revokeSession(id),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: qk.sessions }),
    onError: (e) => showMessage(zh.auth.revokeSession, errorMessage(e)),
  });

  async function confirmRevoke(d: DeviceSession) {
    const ok = await confirmAction({ title: `${zh.auth.revokeSession}「${d.deviceName}」？`, message: zh.auth.revokeSessionConfirm, confirmLabel: zh.auth.revokeSession, destructive: true });
    if (ok) revoke.mutate(d.id);
  }

  async function revokeOthers(others: DeviceSession[]) {
    const ok = await confirmAction({ title: s.sessions.revokeOthers, message: s.sessions.revokeOthersConfirm(others.length), confirmLabel: zh.auth.revokeSession, destructive: true });
    if (!ok) return;
    for (const d of others) {
      try {
        await revokeSession(d.id);
      } catch (e) {
        showMessage(zh.auth.revokeSession, errorMessage(e));
        break;
      }
    }
    void queryClient.invalidateQueries({ queryKey: qk.sessions });
  }

  const others = (sessions.data ?? []).filter((d) => !d.current);

  return (
    <Screen scroll contentContainerStyle={styles.content} refreshControl={<RefreshControl refreshing={sessions.isRefetching} onRefresh={() => void sessions.refetch()} />}>
      <SectionHeader title={zh.screens.sessions} />
      {sessions.isPending ? (
        <LoadingView />
      ) : sessions.isError ? (
        <ErrorView error={sessions.error} onRetry={() => void sessions.refetch()} />
      ) : sessions.data.length === 0 ? (
        <AppText tone="muted">{s.sessions.empty}</AppText>
      ) : (
        sessions.data.map((d) => (
          <Surface key={d.id} style={styles.device}>
            <View style={styles.flex}>
              <AppText variant="bodyStrong">
                {d.deviceName}
                {d.current ? <AppText variant="caption" tone="primary">{`  ${zh.auth.currentDevice}`}</AppText> : null}
              </AppText>
              <AppText variant="caption" tone="secondary">
                {zh.auth.lastSeen(formatRelativeTime(d.lastSeenAt))}
              </AppText>
              <AppText variant="caption" tone="muted">
                {s.sessions.createdAt(formatDateTime(d.createdAt))}
              </AppText>
            </View>
            {d.current ? (
              <AppText variant="caption" tone="muted" style={styles.currentHint}>
                {s.sessions.revokeCurrentHint}
              </AppText>
            ) : (
              <Button title={zh.auth.revokeSession} size="sm" variant="secondary" onPress={() => void confirmRevoke(d)} loading={revoke.isPending && revoke.variables === d.id} />
            )}
          </Surface>
        ))
      )}
      {others.length > 1 ? <Button title={s.sessions.revokeOthers} variant="ghost" onPress={() => void revokeOthers(others)} /> : null}

      <SectionHeader title={s.password.title} />
      <PasswordForm />
    </Screen>
  );
}

function PasswordForm() {
  const [oldPassword, setOld] = useState('');
  const [newPassword, setNew] = useState('');
  const [confirm, setConfirm] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const newError =
    newPassword && (newPassword.length < PASSWORD_MIN_LENGTH || newPassword.length > PASSWORD_MAX_LENGTH)
      ? zh.auth.passwordHint
      : newPassword && newPassword === oldPassword
        ? s.password.sameAsOld
        : null;
  const confirmError = confirm && confirm !== newPassword ? zh.auth.passwordMismatch : null;
  const can = !!oldPassword && !!newPassword && !newError && newPassword === confirm;

  async function submit() {
    if (!can) return;
    setBusy(true);
    setError(null);
    try {
      await changePassword({ oldPassword, newPassword });
      setOld('');
      setNew('');
      setConfirm('');
      showMessage(zh.auth.passwordChanged);
      void queryClient.invalidateQueries({ queryKey: qk.sessions });
    } catch (e) {
      setError(hasErrorCode(e, 'invalid_credentials') ? s.password.wrongOld : errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Surface style={styles.form}>
      <TextField label={zh.auth.oldPassword} value={oldPassword} onChangeText={setOld} secureTextEntry autoComplete="current-password" autoCapitalize="none" />
      <TextField label={zh.auth.newPassword} hint={zh.auth.passwordHint} value={newPassword} onChangeText={setNew} secureTextEntry autoComplete="new-password" autoCapitalize="none" error={newError} />
      <TextField label={zh.auth.passwordConfirm} value={confirm} onChangeText={setConfirm} secureTextEntry autoComplete="new-password" autoCapitalize="none" error={confirmError} onSubmitEditing={() => void submit()} />
      {error ? <AppText tone="danger">{error}</AppText> : null}
      <AppText variant="caption" tone="muted">
        {s.me.changePasswordHint}
      </AppText>
      <Button title={zh.auth.changePassword} onPress={() => void submit()} loading={busy} disabled={!can} />
    </Surface>
  );
}

const styles = StyleSheet.create({
  content: { gap: 10, paddingBottom: 40 },
  flex: { flex: 1, gap: 2 },
  device: { flexDirection: 'row', alignItems: 'center', gap: 12 },
  currentHint: { maxWidth: 130, textAlign: 'right' },
  form: { gap: 12 },
});
