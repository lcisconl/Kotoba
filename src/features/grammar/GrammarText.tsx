import { useState } from 'react';
import { Pressable, StyleSheet, View } from 'react-native';

import type { GrammarText, JlptLevel } from '@/api/types';
import { AppText } from '@/components';
import { spanSegments } from '@/features/grammar/spans';
import { gz } from '@/features/grammar/strings';
import { useTheme } from '@/theme';

/** A sentence with the grammar spans underlined in the level colour (or `color`). */
export function HighlightedSentence({ text, spans, level, color: override, variant = 'body' }: {
  text: string;
  spans: readonly (readonly [number, number])[];
  level?: JlptLevel;
  color?: string;
  variant?: 'body' | 'title';
}) {
  const { colors } = useTheme();
  const color = override ?? (level ? colors.level[level] : colors.primary);
  return (
    <AppText variant={variant}>
      {spanSegments(text, spans).map((seg, i) =>
        seg.hit ? (
          <AppText
            key={i}
            variant={variant}
            style={{ color, fontWeight: '600', textDecorationLine: 'underline', textDecorationColor: color }}
          >
            {seg.text}
          </AppText>
        ) : (
          <AppText key={i} variant={variant}>
            {seg.text}
          </AppText>
        ),
      )}
    </AppText>
  );
}

/**
 * Labelled grammar text: the AI-translated Chinese when available (marked as such, English
 * original on demand), otherwise the English with a note while the translation is pending.
 */
export function GrammarTextBlock({ label, text, pending, collapsible = false }: {
  label: string;
  text: GrammarText;
  pending: boolean;
  collapsible?: boolean;
}) {
  const { colors } = useTheme();
  const [showEnglish, setShowEnglish] = useState(false);
  const [expanded, setExpanded] = useState(!collapsible);
  const main = text.zh ?? text.en;
  if (!main) return null;
  return (
    <View style={styles.block}>
      <View style={styles.labelRow}>
        <AppText variant="label" tone="secondary">
          {label}
        </AppText>
        {text.zh ? (
          <AppText variant="caption" tone="muted">
            {gz.aiTranslated}
          </AppText>
        ) : pending ? (
          <AppText variant="caption" tone="muted">
            {gz.translating}
          </AppText>
        ) : null}
      </View>
      <Pressable disabled={expanded} onPress={() => setExpanded(true)} accessibilityRole={expanded ? undefined : 'button'}>
        <AppText variant="body" numberOfLines={expanded ? undefined : 3}>
          {main}
        </AppText>
      </Pressable>
      {text.zh && text.en ? (
        <>
          <Pressable onPress={() => setShowEnglish((v) => !v)} accessibilityRole="button" hitSlop={8}>
            <AppText variant="caption" color={colors.primary}>
              {showEnglish ? gz.hideEnglish : gz.showEnglish}
            </AppText>
          </Pressable>
          {showEnglish ? (
            <AppText variant="caption" tone="secondary">
              {text.en}
            </AppText>
          ) : null}
        </>
      ) : null}
    </View>
  );
}

const styles = StyleSheet.create({
  block: { gap: 4 },
  labelRow: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 8 },
});
