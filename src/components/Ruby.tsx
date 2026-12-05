import { StyleSheet, Text, View, type StyleProp, type TextStyle, type ViewStyle } from 'react-native';

import type { RubySegment } from '@/api/types';
import { useTheme } from '@/theme';
import { rubyFromReading, rubyText } from '@/utils/kana';

/**
 * Furigana renderer. React Native has no <ruby>, so each segment is a column with the reading
 * stacked above the base text. Lay several Ruby components out in a
 * `flexDirection: 'row', flexWrap: 'wrap', alignItems: 'flex-end'` container to flow text.
 *
 * Space for the furigana line is reserved whenever `reserveRubySpace` is true (default: equal to
 * `showFurigana`) so chunks with and without readings share a baseline.
 */
export type RubyProps = {
  segments: readonly RubySegment[];
  /** Show readings above kanji runs (default true). */
  showFurigana?: boolean;
  /** Keep the furigana line height even for segments without reading (default = showFurigana). */
  reserveRubySpace?: boolean;
  /** Base font size (default theme reading size 20). */
  fontSize?: number;
  color?: string;
  rubyColor?: string;
  fontWeight?: TextStyle['fontWeight'];
  style?: StyleProp<ViewStyle>;
  textStyle?: StyleProp<TextStyle>;
};

/** Furigana size relative to the base font. */
export const RUBY_SCALE = 0.5;

/** Total height of one Ruby line for a base font size (furigana line + base line). */
export function rubyLineHeight(fontSize: number, withRuby = true): number {
  const base = Math.round(fontSize * 1.45);
  return withRuby ? base + Math.round(fontSize * RUBY_SCALE * 1.25) : base;
}

export function Ruby({
  segments,
  showFurigana = true,
  reserveRubySpace,
  fontSize,
  color,
  rubyColor,
  fontWeight,
  style,
  textStyle,
}: RubyProps) {
  const theme = useTheme();
  const size = fontSize ?? theme.fontSize.reading;
  const rubySize = Math.max(8, Math.round(size * RUBY_SCALE));
  const rubyLine = Math.round(rubySize * 1.25);
  const baseLine = Math.round(size * 1.45);
  const reserve = reserveRubySpace ?? showFurigana;
  const baseStyle: TextStyle = { fontSize: size, lineHeight: baseLine, color: color ?? theme.colors.text, fontWeight };
  const rubyStyle: TextStyle = { fontSize: rubySize, lineHeight: rubyLine, color: rubyColor ?? theme.colors.ruby };
  const label = rubyText([...segments]);

  return (
    <View style={[styles.row, style]} accessible accessibilityRole="text" accessibilityLabel={label}>
      {segments.map((seg, i) => {
        const hasReading = showFurigana && !!seg.r;
        // Furigana is centred over its kanji and may overhang into the neighbours (as in
        // Japanese typesetting) instead of widening the column and opening gaps in the text.
        // No numberOfLines here: on the web it adds max-width:100%, which would shrink the
        // overhanging box back to the kanji width. The wide box keeps readings on one line.
        const overhang = -Math.round(size * 2.5);
        return (
          <View key={i} style={[styles.column, hasReading && { paddingTop: rubyLine }]}>
            {hasReading ? (
              <Text
                style={[rubyStyle, styles.rubyText, { left: overhang, right: overhang }]}
                importantForAccessibility="no"
                accessibilityElementsHidden
              >
                {seg.r}
              </Text>
            ) : reserve ? (
              <View style={{ height: rubyLine }} />
            ) : null}
            <Text style={[baseStyle, textStyle]} importantForAccessibility="no" accessibilityElementsHidden>
              {seg.t}
            </Text>
          </View>
        );
      })}
    </View>
  );
}

export type RubyWordProps = Omit<RubyProps, 'segments'> & {
  /** Written form, e.g. "食べる". */
  text: string;
  /** Hiragana reading, e.g. "たべる" (furigana is aligned to kanji runs). */
  reading: string | null | undefined;
};

/** Furigana for a word given lemma + reading (library rows, review cards). */
export function RubyWord({ text, reading, ...rest }: RubyWordProps) {
  return <Ruby segments={rubyFromReading(text, reading)} {...rest} />;
}

const styles = StyleSheet.create({
  row: {
    flexDirection: 'row',
    alignItems: 'flex-end',
  },
  column: {
    alignItems: 'center',
  },
  rubyText: {
    position: 'absolute',
    top: 0,
    textAlign: 'center',
  },
});
