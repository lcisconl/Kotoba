import { useEffect, useMemo, useState } from 'react';
import { Platform, StyleSheet, Switch, View } from 'react-native';

import { errorMessage } from '@/api/errors';
import { CARD_TYPES, JLPT_LEVELS, type JlptLevel, type UserSettings, type WordCardType } from '@/api/types';
import { AppText, Chip, IconButton, Screen, SectionHeader, Sheet, Surface, TextField, Button } from '@/components';
import { gz } from '@/features/grammar/strings';
import { accountStrings as s } from '@/features/account/strings';
import { audioCacheSize, clearAudioCache, findVoice, useAudio, useVoices } from '@/features/audio/useAudio';
import { cardTypeLabel, levelLabel, zh } from '@/i18n/zh';
import { useSession, useSettings } from '@/state';
import { useTheme } from '@/theme';
import { showMessage } from '@/utils/dialogs';

function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}

/** User settings (PATCH /me/settings, applied optimistically) and local audio cache. */
export default function SettingsScreen() {
  const settings = useSettings();
  const { colors } = useTheme();
  const [voiceSheet, setVoiceSheet] = useState(false);
  const voices = useVoices();
  const voice = findVoice(voices.data, settings.voiceId);
  const [cacheSize, setCacheSize] = useState(() => audioCacheSize());
  const [limitDraft, setLimitDraft] = useState(String(settings.dailyNewLimit));

  useEffect(() => setLimitDraft(String(settings.dailyNewLimit)), [settings.dailyNewLimit]);

  async function save(patch: Partial<UserSettings>) {
    try {
      await useSession.getState().updateSettings(patch);
    } catch (e) {
      showMessage(s.settings.saveFailed, errorMessage(e));
    }
  }

  function setLimit(n: number) {
    const v = Math.max(0, Math.min(500, Math.round(n)));
    setLimitDraft(String(v));
    if (v !== settings.dailyNewLimit) void save({ dailyNewLimit: v });
  }

  function setGrammarLimit(n: number) {
    const v = Math.max(0, Math.min(100, Math.round(n)));
    if (v !== settings.dailyNewGrammarLimit) void save({ dailyNewGrammarLimit: v });
  }

  function toggleCardType(t: WordCardType) {
    const cur = settings.defaultCardTypes;
    const next = cur.includes(t) ? cur.filter((x) => x !== t) : CARD_TYPES.filter((x) => cur.includes(x) || x === t);
    if (next.length === 0) {
      showMessage(s.settings.cardTypesAtLeastOne);
      return;
    }
    void save({ defaultCardTypes: next });
  }

  return (
    <Screen scroll contentContainerStyle={styles.content}>
      <SectionHeader title={s.settings.reading} />
      <Surface style={styles.block}>
        <AppText variant="bodyStrong">{zh.settings.myLevel}</AppText>
        <View style={styles.wrap}>
          <Chip label={s.settings.myLevelUnset} selected={settings.myLevel == null} onPress={() => void save({ myLevel: null })} />
          {JLPT_LEVELS.filter((l) => l !== 'beyond').map((l: JlptLevel) => (
            <Chip key={l} label={levelLabel(l)} selected={settings.myLevel === l} onPress={() => void save({ myLevel: l })} />
          ))}
        </View>
        <AppText variant="caption" tone="muted">
          {settings.myLevel ? s.settings.myLevelCurrent(settings.myLevel) : s.settings.myLevelUnsetHint}
        </AppText>
      </Surface>
      <Surface style={styles.rowBlock}>
        <View style={styles.flex}>
          <AppText variant="bodyStrong">{zh.settings.furiganaDefault}</AppText>
          <AppText variant="caption" tone="muted">
            {s.settings.furiganaHint}
          </AppText>
        </View>
        <Switch
          value={settings.furiganaDefault}
          onValueChange={(v) => void save({ furiganaDefault: v })}
          trackColor={{ true: colors.primary, false: colors.border }}
          accessibilityLabel={zh.settings.furiganaDefault}
        />
      </Surface>
      <Surface style={styles.rowBlock}>
        <View style={styles.flex}>
          <AppText variant="bodyStrong">{gz.settings.underline}</AppText>
        </View>
        <Switch
          value={settings.grammarUnderline}
          onValueChange={(v) => void save({ grammarUnderline: v })}
          trackColor={{ true: colors.primary, false: colors.border }}
          accessibilityLabel={gz.settings.underline}
        />
      </Surface>

      <SectionHeader title={s.settings.review} />
      <Surface style={styles.block}>
        <AppText variant="bodyStrong">{zh.settings.dailyNewLimit}</AppText>
        <View style={styles.stepper}>
          <IconButton icon="remove" accessibilityLabel={s.settings.decrease} onPress={() => setLimit(settings.dailyNewLimit - 5)} filled />
          <TextField
            value={limitDraft}
            onChangeText={setLimitDraft}
            onEndEditing={() => setLimit(Number(limitDraft) || 0)}
            onSubmitEditing={() => setLimit(Number(limitDraft) || 0)}
            keyboardType="number-pad"
            containerStyle={styles.stepperField}
            style={styles.center}
            accessibilityLabel={zh.settings.dailyNewLimit}
          />
          <IconButton icon="add" accessibilityLabel={s.settings.increase} onPress={() => setLimit(settings.dailyNewLimit + 5)} filled />
        </View>
        <AppText variant="caption" tone="muted">
          {s.settings.dailyNewLimitHint}
        </AppText>
      </Surface>
      <Surface style={styles.block}>
        <AppText variant="bodyStrong">{gz.settings.dailyNewGrammar}</AppText>
        <View style={styles.stepper}>
          <IconButton icon="remove" accessibilityLabel={s.settings.decrease} onPress={() => setGrammarLimit(settings.dailyNewGrammarLimit - 1)} filled />
          <AppText variant="heading" style={styles.stepperValue}>
            {settings.dailyNewGrammarLimit}
          </AppText>
          <IconButton icon="add" accessibilityLabel={s.settings.increase} onPress={() => setGrammarLimit(settings.dailyNewGrammarLimit + 1)} filled />
        </View>
        <AppText variant="caption" tone="muted">
          {gz.settings.dailyNewGrammarHint}
        </AppText>
      </Surface>
      <Surface style={styles.block}>
        <AppText variant="bodyStrong">{zh.settings.defaultCardTypes}</AppText>
        <View style={styles.wrap}>
          {CARD_TYPES.map((t) => (
            <Chip key={t} label={cardTypeLabel(t)} selected={settings.defaultCardTypes.includes(t)} onPress={() => toggleCardType(t)} />
          ))}
        </View>
        <AppText variant="caption" tone="muted">
          {zh.settings.defaultCardTypesHint}
        </AppText>
      </Surface>

      <SectionHeader title={s.settings.audio} />
      <Surface style={styles.rowBlock} onPress={() => setVoiceSheet(true)} accessibilityLabel={s.settings.voiceChoose}>
        <View style={styles.flex}>
          <AppText variant="bodyStrong">{zh.settings.voice}</AppText>
          <AppText variant="caption" tone="secondary">
            {voice ? `${voice.speaker}（${voice.style}）` : voices.isError ? s.settings.voiceNotLoaded : `#${settings.voiceId}`}
          </AppText>
        </View>
        <AppText tone="primary" variant="label">
          {s.settings.voiceChoose}
        </AppText>
      </Surface>

      <SectionHeader title={s.settings.storage} />
      <Surface style={styles.rowBlock}>
        <View style={styles.flex}>
          <AppText variant="bodyStrong">{s.settings.audioCache}</AppText>
          <AppText variant="caption" tone="muted">
            {Platform.OS === 'web' ? s.settings.audioCacheWeb : s.settings.audioCacheSize(formatBytes(cacheSize))}
          </AppText>
        </View>
        <Button
          title={zh.settings.clearAudioCache}
          size="sm"
          variant="secondary"
          onPress={() =>
            void clearAudioCache().then(() => {
              setCacheSize(audioCacheSize());
              showMessage(zh.settings.audioCacheCleared);
            })
          }
        />
      </Surface>

      <VoiceSheet visible={voiceSheet} onClose={() => setVoiceSheet(false)} selected={settings.voiceId} onSelect={(id) => void save({ voiceId: id })} />
    </Screen>
  );
}

function VoiceSheet({ visible, onClose, selected, onSelect }: { visible: boolean; onClose: () => void; selected: number; onSelect: (id: number) => void }) {
  const voices = useVoices();
  const audio = useAudio();
  const { colors } = useTheme();
  const [q, setQ] = useState('');
  const list = useMemo(() => {
    const all = voices.data ?? [];
    const needle = q.trim();
    return needle ? all.filter((v) => v.speaker.includes(needle) || v.style.includes(needle)) : all;
  }, [voices.data, q]);

  return (
    <Sheet visible={visible} onClose={onClose} accessibilityLabel={s.settings.voiceChoose} height="80%">
      <View style={styles.sheet}>
        <AppText variant="heading">{s.settings.voiceChoose}</AppText>
        <TextField placeholder={s.settings.voiceSearchPlaceholder} value={q} onChangeText={setQ} autoCorrect={false} />
        {voices.isError ? <AppText tone="danger">{errorMessage(voices.error)}</AppText> : null}
        {list.map((v) => {
          const target = { kind: 'text' as const, text: s.settings.voiceSample, voiceId: v.id };
          return (
            <Surface key={v.id} onPress={() => onSelect(v.id)} style={[styles.voiceRow, v.id === selected && { borderColor: colors.primary, borderWidth: 1.5 }]}>
              <View style={styles.flex}>
                <AppText variant="bodyStrong">{v.speaker}</AppText>
                <AppText variant="caption" tone="secondary">
                  {v.style}
                </AppText>
              </View>
              {v.id === selected ? (
                <AppText variant="caption" tone="primary">
                  {s.settings.voiceSelected}
                </AppText>
              ) : null}
              <IconButton
                icon={audio.isPlaying(target) ? 'stop' : 'play'}
                accessibilityLabel={s.settings.voicePreviewOf(v.speaker)}
                onPress={() => (audio.isPlaying(target) ? audio.stop() : void audio.play(target))}
              />
            </Surface>
          );
        })}
        <AppText variant="caption" tone="muted">
          {zh.about.voiceCreditsHint}
        </AppText>
      </View>
    </Sheet>
  );
}

const styles = StyleSheet.create({
  content: { gap: 10, paddingBottom: 40 },
  flex: { flex: 1 },
  block: { gap: 10 },
  rowBlock: { flexDirection: 'row', alignItems: 'center', gap: 12 },
  wrap: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  stepper: { flexDirection: 'row', alignItems: 'center', gap: 10 },
  stepperValue: { minWidth: 56, textAlign: 'center' },
  stepperField: { width: 90 },
  center: { textAlign: 'center' },
  sheet: { gap: 10, paddingBottom: 12 },
  voiceRow: { flexDirection: 'row', alignItems: 'center', gap: 8 },
});
