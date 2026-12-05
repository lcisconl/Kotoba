import { StyleSheet, View } from 'react-native';

import type { GrammarListItem } from '@/api/types';
import { AppText, Button, LevelBadge, StatusChip, Surface } from '@/components';
import { gz } from '@/features/grammar/strings';

/** A grammar point in a list: level, pattern, short meaning, my status (or an add button). */
export function GrammarRow({ item, onPress, onAdd, adding = false }: {
  item: GrammarListItem;
  onPress(item: GrammarListItem): void;
  /** Shows an add button for points not in my library. */
  onAdd?(item: GrammarListItem): void;
  adding?: boolean;
}) {
  const meaning = item.meaningZh ?? item.meaningEn;
  return (
    <Surface onPress={() => onPress(item)} accessibilityLabel={item.pattern} style={styles.row}>
      <LevelBadge level={item.level} />
      <View style={styles.flex}>
        <AppText variant="bodyStrong">{item.pattern}</AppText>
        {meaning ? (
          <AppText variant="caption" tone="secondary" numberOfLines={2}>
            {meaning}
          </AppText>
        ) : null}
      </View>
      {item.status !== 'new' ? (
        <StatusChip status={item.status} />
      ) : onAdd ? (
        <Button title={gz.sheet.add} size="sm" variant="secondary" icon="add" onPress={() => onAdd(item)} loading={adding} />
      ) : null}
    </Surface>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: 'row', alignItems: 'center', gap: 10 },
  flex: { flex: 1, gap: 2 },
});
