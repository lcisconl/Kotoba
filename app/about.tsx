import Constants from 'expo-constants';
import * as WebBrowser from 'expo-web-browser';
import { StyleSheet, View } from 'react-native';

import { AppText, Button, Screen, SectionHeader, Surface } from '@/components';
import { accountStrings as s } from '@/features/account/strings';
import { useVoices } from '@/features/audio/useAudio';
import { zh } from '@/i18n/zh';
import { useSession } from '@/state';

/** Version, data credits/licenses (required attribution) and VOICEVOX character credits. */
export default function AboutScreen() {
  const serverUrl = useSession((st) => st.serverUrl);
  const voices = useVoices();
  const speakers = [...new Set((voices.data ?? []).map((v) => v.speaker))];

  return (
    <Screen scroll contentContainerStyle={styles.content}>
      <View style={styles.head}>
        <AppText variant="title">{zh.appName}</AppText>
        <AppText tone="secondary">{s.about.tagline}</AppText>
        <AppText variant="caption" tone="muted">
          {zh.me.version(Constants.expoConfig?.version ?? '1.0.0')}
          {serverUrl ? ` · ${s.about.server} ${serverUrl}` : ''}
        </AppText>
      </View>

      <SectionHeader title={zh.about.dataCredits} />
      {zh.about.credits.map((c) => (
        <Surface key={c.name} style={styles.credit}>
          <AppText variant="bodyStrong">{c.name}</AppText>
          <AppText variant="caption" tone="secondary">
            {c.holder}
          </AppText>
          <AppText variant="caption">{`${s.about.license}：${c.license}`}</AppText>
          <AppText variant="caption" tone="muted">{`${s.about.usage}：${c.use}`}</AppText>
          {c.url ? (
            <Button title={s.about.openLink} variant="ghost" size="sm" onPress={() => void WebBrowser.openBrowserAsync(c.url as string)} style={styles.link} />
          ) : null}
        </Surface>
      ))}
      <AppText variant="caption" tone="muted">
        {s.about.shareAlike}
      </AppText>

      <SectionHeader title={zh.about.voiceCredits} />
      <AppText tone="secondary">{zh.about.voiceCreditsHint}</AppText>
      <Surface style={styles.credit}>
        <AppText variant="label" tone="secondary">
          {s.about.voiceCharacters}
        </AppText>
        <AppText>{speakers.length ? speakers.map((n) => zh.audio.credit(n)).join('、') : s.about.voiceCharactersEmpty}</AppText>
      </Surface>
    </Screen>
  );
}

const styles = StyleSheet.create({
  content: { gap: 10, paddingBottom: 40 },
  head: { gap: 4, alignItems: 'center', paddingVertical: 16 },
  credit: { gap: 2 },
  link: { alignSelf: 'flex-start', marginTop: 2 },
});
