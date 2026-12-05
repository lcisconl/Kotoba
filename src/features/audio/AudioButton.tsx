import Ionicons from '@expo/vector-icons/Ionicons';
import { ActivityIndicator, Pressable, StyleSheet, Text, View, type StyleProp, type ViewStyle } from 'react-native';

import { useAudio, type AudioTarget } from '@/features/audio/useAudio';
import { zh } from '@/i18n/zh';
import { MIN_TOUCH, useTheme } from '@/theme';

export type AudioButtonProps = {
  target: AudioTarget;
  /** Show "VOICEVOX:<speaker>" next to the button (default true). */
  showCredit?: boolean;
  size?: number;
  style?: StyleProp<ViewStyle>;
};

/** Speaker button that plays a word/example/text and shows the VOICEVOX credit. */
export function AudioButton({ target, showCredit = true, size = 22, style }: AudioButtonProps) {
  const { colors } = useTheme();
  const audio = useAudio();
  const playing = audio.isPlaying(target);
  const loading = audio.isLoading(target);
  const usingSpeech = playing && audio.lastSource === 'speech';
  const credit = usingSpeech ? zh.audio.fallback : audio.credit;
  return (
    <View style={[styles.row, style]}>
      <Pressable
        onPress={() => (playing ? audio.stop() : void audio.play(target))}
        accessibilityRole="button"
        accessibilityLabel={playing ? zh.audio.stop : zh.audio.play}
        accessibilityState={{ busy: loading }}
        style={({ pressed }) => [styles.button, { backgroundColor: pressed ? colors.surfacePressed : colors.primaryMuted }]}
      >
        {loading ? (
          <ActivityIndicator size="small" color={colors.primary} />
        ) : (
          <Ionicons name={playing ? 'stop' : 'volume-high'} size={size} color={colors.primary} />
        )}
      </Pressable>
      {showCredit && credit ? (
        <Text style={[styles.credit, { color: colors.textMuted }]} numberOfLines={1}>
          {credit}
        </Text>
      ) : null}
    </View>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  button: {
    width: MIN_TOUCH,
    height: MIN_TOUCH,
    borderRadius: MIN_TOUCH / 2,
    alignItems: 'center',
    justifyContent: 'center',
  },
  credit: { fontSize: 11, flexShrink: 1 },
});
