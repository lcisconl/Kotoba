import { useMutation, useQuery } from '@tanstack/react-query';
import * as Clipboard from 'expo-clipboard';
import { useState } from 'react';
import { RefreshControl, StyleSheet, View } from 'react-native';

import {
  createInvite,
  deleteInvite,
  getAdminStats,
  getHealth,
  listInvites,
  listJobs,
  listUsers,
  updateUser,
} from '@/api/client';
import { errorMessage } from '@/api/errors';
import { queryClient } from '@/api/queryClient';
import { qk } from '@/api/queryKeys';
import type { AdminUser, AdminUserPatch, Invite, JobStatus } from '@/api/types';
import { AppText, Button, Chip, EmptyState, ErrorView, LoadingView, Screen, SegmentedControl, Sheet, Surface, TextField } from '@/components';
import { accountStrings as s, adminJobStatusLabel, jobTypeLabel } from '@/features/account/strings';
import { zh } from '@/i18n/zh';
import { useIsAdmin, useUser } from '@/state';
import { useTheme } from '@/theme';
import { confirmAction, showMessage } from '@/utils/dialogs';
import { formatDateTime, formatRelativeTime } from '@/utils/time';

type Tab = 'overview' | 'invites' | 'users' | 'jobs';
const TABS = [
  { value: 'overview' as const, label: s.admin.overview },
  { value: 'invites' as const, label: zh.admin.invites },
  { value: 'users' as const, label: zh.admin.users },
  { value: 'jobs' as const, label: zh.admin.jobs },
];

/** Admin: server overview, invite codes, users (role/disable/quota) and the job queue. */
export default function AdminScreen() {
  const isAdmin = useIsAdmin();
  const [tab, setTab] = useState<Tab>('overview');
  if (!isAdmin) return <EmptyState icon="lock-closed-outline" title={s.admin.forbidden} message={s.admin.forbiddenHint} />;
  return (
    <Screen padded={false}>
      <View style={styles.tabs}>
        <SegmentedControl options={TABS} value={tab} onChange={setTab} />
      </View>
      {tab === 'overview' ? <Overview /> : tab === 'invites' ? <Invites /> : tab === 'users' ? <Users /> : <Jobs />}
    </Screen>
  );
}

function Overview() {
  const { colors } = useTheme();
  const stats = useQuery({ queryKey: qk.admin.stats, queryFn: getAdminStats });
  const health = useQuery({ queryKey: qk.health, queryFn: getHealth });
  if (stats.isPending) return <LoadingView />;
  if (stats.isError) return <ErrorView error={stats.error} onRetry={() => void stats.refetch()} />;
  const queue = Object.entries(stats.data.queue);
  return (
    <Screen
      scroll
      edges={[]}
      contentContainerStyle={styles.content}
      refreshControl={<RefreshControl refreshing={stats.isRefetching} onRefresh={() => void Promise.all([stats.refetch(), health.refetch()])} />}
    >
      <View style={styles.tiles}>
        <Tile label={s.admin.users} value={stats.data.users} />
        <Tile label={s.admin.words} value={stats.data.words} />
        <Tile label={s.admin.sources} value={stats.data.sources} />
        <Tile label={s.admin.disk} value={s.admin.diskValue(stats.data.diskMb)} />
      </View>
      <Surface style={styles.block}>
        <AppText variant="label" tone="secondary">
          {zh.admin.queue}
        </AppText>
        {queue.length === 0 ? (
          <AppText tone="muted">{s.admin.queueEmpty}</AppText>
        ) : (
          queue.map(([name, n]) => (
            <View key={name} style={styles.kv}>
              <AppText>{name}</AppText>
              <AppText tone="secondary">{n}</AppText>
            </View>
          ))
        )}
      </Surface>
      <Surface style={styles.block}>
        <AppText variant="label" tone="secondary">
          {s.admin.services}
        </AppText>
        {health.data
          ? (['db', 'ocr', 'voicevox', 'llm'] as const).map((k) => (
              <View key={k} style={styles.kv}>
                <AppText>{s.health[k]}</AppText>
                <AppText color={health.data[k] ? colors.success : colors.warning}>{health.data[k] ? s.health.ok : s.health.down}</AppText>
              </View>
            ))
          : health.isError
            ? <AppText tone="danger">{errorMessage(health.error)}</AppText>
            : <AppText tone="muted">{zh.common.loading}</AppText>}
      </Surface>
    </Screen>
  );
}

function Invites() {
  const invites = useQuery({ queryKey: qk.admin.invites, queryFn: listInvites });
  const [days, setDays] = useState('7');
  const [uses, setUses] = useState('1');
  const create = useMutation({
    mutationFn: () => createInvite({ expiresInDays: Math.max(1, Number(days) || 7), maxUses: Math.max(1, Number(uses) || 1) }),
    onSuccess: async (inv) => {
      void queryClient.invalidateQueries({ queryKey: qk.admin.invites });
      try {
        await Clipboard.setStringAsync(inv.code);
        showMessage(s.admin.inviteCreated, inv.code);
      } catch {
        showMessage(s.admin.inviteCreatedNoCopy, inv.code);
      }
    },
    onError: (e) => showMessage(zh.admin.createInvite, errorMessage(e)),
  });

  async function copy(code: string) {
    try {
      await Clipboard.setStringAsync(code);
      showMessage(zh.common.copied, code);
    } catch {
      showMessage(s.admin.copyFailed, code);
    }
  }

  async function remove(inv: Invite) {
    const ok = await confirmAction({ title: zh.common.delete, message: s.admin.inviteDeleteConfirm(inv.code), confirmLabel: zh.common.delete, destructive: true });
    if (!ok) return;
    try {
      await deleteInvite(inv.code);
      void queryClient.invalidateQueries({ queryKey: qk.admin.invites });
    } catch (e) {
      showMessage(zh.common.delete, errorMessage(e));
    }
  }

  return (
    <Screen scroll edges={[]} contentContainerStyle={styles.content} refreshControl={<RefreshControl refreshing={invites.isRefetching} onRefresh={() => void invites.refetch()} />}>
      <Surface style={styles.block}>
        <View style={styles.row}>
          <TextField label={zh.admin.expiresInDays} value={days} onChangeText={setDays} keyboardType="number-pad" containerStyle={styles.flex} />
          <TextField label={zh.admin.maxUses} value={uses} onChangeText={setUses} keyboardType="number-pad" containerStyle={styles.flex} />
        </View>
        <Button title={zh.admin.createInvite} icon="add" onPress={() => create.mutate()} loading={create.isPending} />
      </Surface>
      {invites.isPending ? (
        <LoadingView />
      ) : invites.isError ? (
        <ErrorView error={invites.error} onRetry={() => void invites.refetch()} />
      ) : invites.data.length === 0 ? (
        <AppText tone="muted">{s.admin.invitesEmpty}</AppText>
      ) : (
        invites.data.map((inv) => {
          const expired = Date.parse(inv.expiresAt) < Date.now();
          const usedUp = inv.uses >= inv.maxUses;
          return (
            <Surface key={inv.code} style={styles.rowCard}>
              <View style={styles.flex}>
                <AppText variant="bodyStrong" selectable style={styles.mono}>
                  {inv.code}
                </AppText>
                <AppText variant="caption" tone="secondary">
                  {`${zh.admin.uses(inv.uses, inv.maxUses)} · ${zh.admin.expiresAt(formatDateTime(inv.expiresAt))}`}
                </AppText>
                {expired || usedUp ? (
                  <AppText variant="caption" tone="warning">
                    {expired ? s.admin.inviteExpired : s.admin.inviteUsedUp}
                  </AppText>
                ) : null}
              </View>
              <Button title={zh.common.copy} size="sm" variant="ghost" onPress={() => void copy(inv.code)} />
              <Button title={zh.common.delete} size="sm" variant="ghost" onPress={() => void remove(inv)} />
            </Surface>
          );
        })
      )}
    </Screen>
  );
}

function Users() {
  const me = useUser();
  const users = useQuery({ queryKey: qk.admin.users, queryFn: listUsers });
  const [editing, setEditing] = useState<AdminUser | null>(null);

  async function patch(u: AdminUser, body: AdminUserPatch, confirmText: string) {
    if (u.id === me?.id && (body.role || body.disabled != null)) {
      showMessage(s.admin.selfLocked);
      return;
    }
    const ok = await confirmAction({ title: u.username, message: confirmText });
    if (!ok) return;
    try {
      await updateUser(u.id, body);
      void queryClient.invalidateQueries({ queryKey: qk.admin.users });
    } catch (e) {
      showMessage(u.username, errorMessage(e));
    }
  }

  if (users.isPending) return <LoadingView />;
  if (users.isError) return <ErrorView error={users.error} onRetry={() => void users.refetch()} />;
  return (
    <Screen scroll edges={[]} contentContainerStyle={styles.content} refreshControl={<RefreshControl refreshing={users.isRefetching} onRefresh={() => void users.refetch()} />}>
      {users.data.length === 0 ? <AppText tone="muted">{s.admin.usersEmpty}</AppText> : null}
      {users.data.map((u) => (
        <Surface key={u.id} style={styles.block}>
          <View style={styles.row}>
            <AppText variant="bodyStrong" style={styles.flex}>
              {u.username}
              {u.id === me?.id ? <AppText variant="caption" tone="primary">{`  ${s.admin.you}`}</AppText> : null}
            </AppText>
            <Chip label={zh.me.role[u.role]} selected={u.role === 'admin'} />
            {u.disabled ? <Chip label={zh.admin.disabled} /> : null}
          </View>
          <AppText variant="caption" tone="secondary">
            {[zh.admin.wordCount(u.wordCount), s.admin.ocrQuota(u.ocrToday, u.quota.ocrPerDay), s.admin.storageQuota(u.quota.storageMb), s.admin.createdAt(formatDateTime(u.createdAt))].join(' · ')}
          </AppText>
          <View style={styles.actions}>
            <Button
              title={u.disabled ? zh.admin.enable : zh.admin.disable}
              size="sm"
              variant="secondary"
              onPress={() => void patch(u, { disabled: !u.disabled }, u.disabled ? s.admin.enableConfirm(u.username) : s.admin.disableConfirm(u.username))}
            />
            <Button
              title={u.role === 'admin' ? zh.admin.makeUser : zh.admin.makeAdmin}
              size="sm"
              variant="secondary"
              onPress={() =>
                void patch(u, { role: u.role === 'admin' ? 'user' : 'admin' }, u.role === 'admin' ? s.admin.makeUserConfirm(u.username) : s.admin.makeAdminConfirm(u.username))
              }
            />
            <Button title={s.admin.editQuota} size="sm" variant="ghost" onPress={() => setEditing(u)} />
          </View>
        </Surface>
      ))}
      <QuotaSheet user={editing} onClose={() => setEditing(null)} />
    </Screen>
  );
}

function QuotaSheet({ user, onClose }: { user: AdminUser | null; onClose: () => void }) {
  const [ocr, setOcr] = useState('');
  const [storage, setStorage] = useState('');
  const [busy, setBusy] = useState(false);
  const [lastId, setLastId] = useState<number | null>(null);
  if (user && user.id !== lastId) {
    setLastId(user.id);
    setOcr(String(user.quota.ocrPerDay));
    setStorage(String(user.quota.storageMb));
  }
  const valid = /^\d+$/.test(ocr) && /^\d+$/.test(storage);

  async function save() {
    if (!user || !valid) return;
    setBusy(true);
    try {
      await updateUser(user.id, { quota: { ocrPerDay: Number(ocr), storageMb: Number(storage) } });
      void queryClient.invalidateQueries({ queryKey: qk.admin.users });
      onClose();
    } catch (e) {
      showMessage(s.admin.editQuota, errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Sheet visible={user != null} onClose={onClose} accessibilityLabel={s.admin.editQuota}>
      <View style={styles.sheet}>
        <AppText variant="heading">{`${s.admin.editQuota} · ${user?.username ?? ''}`}</AppText>
        <TextField label={zh.admin.ocrPerDay} value={ocr} onChangeText={setOcr} keyboardType="number-pad" />
        <TextField label={zh.admin.storageMb} value={storage} onChangeText={setStorage} keyboardType="number-pad" error={valid ? null : s.admin.quotaInvalid} />
        <Button title={zh.common.save} onPress={() => void save()} loading={busy} disabled={!valid} />
      </View>
    </Sheet>
  );
}

const JOB_FILTERS: (JobStatus | undefined)[] = [undefined, 'queued', 'running', 'failed', 'done'];

function Jobs() {
  const [status, setStatus] = useState<JobStatus | undefined>(undefined);
  const jobs = useQuery({ queryKey: qk.admin.jobs(status), queryFn: () => listJobs(status), refetchInterval: 5000 });
  return (
    <Screen scroll edges={[]} contentContainerStyle={styles.content} refreshControl={<RefreshControl refreshing={jobs.isRefetching} onRefresh={() => void jobs.refetch()} />}>
      <View style={styles.wrap}>
        {JOB_FILTERS.map((f) => (
          <Chip key={f ?? 'all'} label={f ? adminJobStatusLabel[f] : zh.common.all} selected={status === f} onPress={() => setStatus(f)} />
        ))}
      </View>
      {jobs.isPending ? (
        <LoadingView />
      ) : jobs.isError ? (
        <ErrorView error={jobs.error} onRetry={() => void jobs.refetch()} />
      ) : jobs.data.length === 0 ? (
        <AppText tone="muted">{s.admin.jobsEmpty}</AppText>
      ) : (
        jobs.data.map((j) => (
          <Surface key={j.id} style={styles.block}>
            <View style={styles.row}>
              <AppText variant="bodyStrong" style={styles.flex}>
                {`${s.admin.jobId(j.id)} ${jobTypeLabel[j.type] ?? j.type}`}
              </AppText>
              <AppText variant="label" tone={j.status === 'failed' ? 'danger' : j.status === 'done' ? 'success' : 'warning'}>
                {adminJobStatusLabel[j.status]}
              </AppText>
            </View>
            <AppText variant="caption" tone="muted">
              {s.admin.jobUpdated(formatRelativeTime(j.updatedAt))}
            </AppText>
            {j.error ? (
              <AppText variant="caption" tone="danger" selectable>
                {j.error}
              </AppText>
            ) : null}
          </Surface>
        ))
      )}
    </Screen>
  );
}

function Tile({ label, value }: { label: string; value: number | string }) {
  return (
    <Surface style={styles.tile}>
      <AppText variant="heading">{typeof value === 'number' ? value.toLocaleString() : value}</AppText>
      <AppText variant="caption" tone="secondary">
        {label}
      </AppText>
    </Surface>
  );
}

const styles = StyleSheet.create({
  tabs: { paddingHorizontal: 16, paddingTop: 12, paddingBottom: 4 },
  content: { gap: 10, paddingBottom: 40 },
  flex: { flex: 1 },
  tiles: { flexDirection: 'row', flexWrap: 'wrap', gap: 10 },
  tile: { flexGrow: 1, flexBasis: '45%', gap: 2 },
  block: { gap: 8 },
  kv: { flexDirection: 'row', justifyContent: 'space-between' },
  row: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  rowCard: { flexDirection: 'row', alignItems: 'center', gap: 4 },
  actions: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  wrap: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  mono: { fontFamily: 'monospace', letterSpacing: 1 },
  sheet: { gap: 12, paddingBottom: 12 },
});
