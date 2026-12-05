import { useState } from 'react';
import { KeyboardAvoidingView, Platform, StyleSheet, View } from 'react-native';

import { checkServer } from '@/api/client';
import { errorMessage } from '@/api/errors';
import { PASSWORD_MAX_LENGTH, PASSWORD_MIN_LENGTH, USERNAME_PATTERN, type Health } from '@/api/types';
import { AppText, Button, Screen, SegmentedControl, TextField } from '@/components';
import { accountStrings as s } from '@/features/account/strings';
import { zh } from '@/i18n/zh';
import { useSession } from '@/state';
import { useTheme } from '@/theme';

type Mode = 'login' | 'register';

const MODES = [
  { value: 'login' as const, label: zh.auth.login },
  { value: 'register' as const, label: zh.auth.register },
];

/** Sign in / register with an invite code against the user's own Kotoba server. */
export default function LoginScreen() {
  const { colors } = useTheme();
  const savedUrl = useSession((st) => st.serverUrl);
  const expired = useSession((st) => st.sessionExpired);
  const [mode, setMode] = useState<Mode>('login');
  const [serverUrl, setServerUrl] = useState(savedUrl ?? '');
  const [inviteCode, setInviteCode] = useState('');
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [password2, setPassword2] = useState('');
  const [showPassword, setShowPassword] = useState(false);
  const [busy, setBusy] = useState(false);
  const [checking, setChecking] = useState(false);
  const [health, setHealth] = useState<Health | null>(null);
  const [error, setError] = useState<string | null>(expired ? zh.auth.sessionExpired : null);

  const register = mode === 'register';
  const usernameError = username && !USERNAME_PATTERN.test(username.trim()) ? s.login.usernameInvalid : null;
  const passwordError =
    register && password
      ? password.length < PASSWORD_MIN_LENGTH
        ? s.login.passwordTooShort
        : password.length > PASSWORD_MAX_LENGTH
          ? s.login.passwordTooLong
          : null
      : null;
  const confirmError = register && password2 && password2 !== password ? zh.auth.passwordMismatch : null;
  const canSubmit =
    !!serverUrl.trim() &&
    !!username.trim() &&
    !!password &&
    !usernameError &&
    (!register || (!!inviteCode.trim() && !passwordError && password === password2));

  async function testConnection() {
    setChecking(true);
    setError(null);
    setHealth(null);
    try {
      setHealth(await checkServer(serverUrl));
    } catch (e) {
      setError(`${zh.auth.serverUnreachable}（${errorMessage(e)}）`);
    } finally {
      setChecking(false);
    }
  }

  async function submit() {
    if (!canSubmit || busy) return;
    setBusy(true);
    setError(null);
    try {
      const session = useSession.getState();
      if (register) await session.register({ serverUrl, inviteCode: inviteCode.trim(), username: username.trim(), password });
      else await session.login({ serverUrl, username: username.trim(), password });
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <KeyboardAvoidingView style={styles.flex} behavior={Platform.OS === 'ios' ? 'padding' : undefined}>
      <Screen scroll edges={['top', 'bottom', 'left', 'right']} maxWidth={440}>
        <View style={styles.form}>
          <View style={styles.brand}>
            <AppText variant="title">{zh.appName}</AppText>
            <AppText tone="secondary">{s.login.subtitle}</AppText>
          </View>
          <SegmentedControl options={MODES} value={mode} onChange={setMode} />

          <View style={styles.serverRow}>
            <TextField
              label={zh.auth.serverUrl}
              placeholder={zh.auth.serverUrlPlaceholder}
              hint={zh.auth.serverUrlHint}
              value={serverUrl}
              onChangeText={(v) => {
                setServerUrl(v);
                setHealth(null);
              }}
              autoCapitalize="none"
              autoCorrect={false}
              keyboardType="url"
              containerStyle={styles.flex}
            />
          </View>
          <View style={styles.healthRow}>
            <Button title={checking ? s.login.checking : zh.auth.testConnection} size="sm" variant="secondary" onPress={() => void testConnection()} loading={checking} disabled={!serverUrl.trim()} />
            {health ? (
              <View style={styles.services}>
                <AppText variant="caption" tone="success">
                  {zh.auth.connectionOk}
                </AppText>
                {(['db', 'ocr', 'voicevox', 'llm'] as const).map((k) => (
                  <AppText key={k} variant="caption" color={health[k] ? colors.success : colors.warning}>
                    {`${s.health[k]} ${health[k] ? s.health.ok : s.health.down}`}
                  </AppText>
                ))}
              </View>
            ) : null}
          </View>

          {register ? (
            <TextField
              label={zh.auth.inviteCode}
              hint={s.login.inviteHint}
              value={inviteCode}
              onChangeText={setInviteCode}
              autoCapitalize="none"
              autoCorrect={false}
            />
          ) : null}
          <TextField
            label={zh.auth.username}
            hint={register ? zh.auth.usernameHint : undefined}
            value={username}
            onChangeText={setUsername}
            autoCapitalize="none"
            autoCorrect={false}
            autoComplete="username"
            error={usernameError}
          />
          <TextField
            label={zh.auth.password}
            hint={register ? zh.auth.passwordHint : undefined}
            value={password}
            onChangeText={setPassword}
            secureTextEntry={!showPassword}
            autoCapitalize="none"
            autoComplete={register ? 'new-password' : 'current-password'}
            onSubmitEditing={() => (register ? undefined : void submit())}
            error={passwordError}
          />
          {register ? (
            <TextField
              label={zh.auth.passwordConfirm}
              value={password2}
              onChangeText={setPassword2}
              secureTextEntry={!showPassword}
              autoCapitalize="none"
              autoComplete="new-password"
              onSubmitEditing={() => void submit()}
              error={confirmError}
            />
          ) : null}
          <Button title={showPassword ? '隐藏密码' : s.login.showPassword} variant="ghost" size="sm" onPress={() => setShowPassword((v) => !v)} style={styles.left} />

          {error ? <AppText tone="danger">{error}</AppText> : null}
          <Button title={register ? zh.auth.register : zh.auth.login} onPress={() => void submit()} loading={busy} disabled={!canSubmit} fullWidth size="lg" />
          <Button
            title={register ? zh.auth.toLogin : zh.auth.toRegister}
            variant="ghost"
            onPress={() => setMode(register ? 'login' : 'register')}
          />
        </View>
      </Screen>
    </KeyboardAvoidingView>
  );
}

const styles = StyleSheet.create({
  flex: { flex: 1 },
  form: { gap: 14, paddingTop: 40, paddingBottom: 24 },
  brand: { gap: 4, marginBottom: 8 },
  serverRow: { flexDirection: 'row', alignItems: 'flex-end', gap: 8 },
  healthRow: { flexDirection: 'row', alignItems: 'center', gap: 12, flexWrap: 'wrap' },
  services: { flexDirection: 'row', flexWrap: 'wrap', gap: 8, flex: 1 },
  left: { alignSelf: 'flex-start' },
});
