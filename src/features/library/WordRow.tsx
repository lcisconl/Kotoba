import { memo } from 'react';
import { StyleSheet, View } from 'react-native';

import type { Word } from '@/api/types';
import { AppText, LevelBadge, RubyWord, StatusChip, Surface } from '@/components';
import { wordMeaningText } from '@/features/words/actions';
import { posLabel, zh } from '@/i18n/zh';

/** One word in the library list: lemma with furigana, short meaning, level and status. */
export const WordRow = memo(function WordRow({ word, onPress }: { word: Word; onPress: (word: Word) => void }) {
  const meaning = wordMeaningText(word);
  return (
    <Surface onPress={() => onPress(word)} accessibilityLabel={`${word.lemma} ${word.reading}`} style={styles.row}>
      <View style={styles.main}>
        <RubyWord text={word.lemma} reading={word.reading} fontSize={20} />
        <AppText variant="caption" tone={meaning ? 'secondary' : 'muted'} numberOfLines={2} style={styles.meaning}>
          {meaning || (word.meaning.pending ? zh.common.generating : zh.token.noMeaning)}
        </AppText>
      </View>
      <View style={styles.side}>
        <View style={styles.badges}>
          <LevelBadge level={word.level} estimated={word.levelEstimated} />
          <StatusChip status={word.status} />
        </View>
        <AppText variant="caption" tone="muted">
          {posLabel(word.pos)}
        </AppText>
      </View>
    </Surface>
  );
});

const styles = StyleSheet.create({
  row: { flexDirection: 'row', alignItems: 'center', gap: 12 },
  main: { flex: 1, gap: 2 },
  meaning: { marginTop: 2 },
  side: { alignItems: 'flex-end', gap: 6 },
  badges: { flexDirection: 'row', gap: 6, alignItems: 'center' },
});
