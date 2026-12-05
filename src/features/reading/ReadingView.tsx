import { memo, useCallback, useMemo, useState, type ReactElement } from 'react';
import { FlatList, Pressable, StyleSheet, View, type StyleProp, type ViewStyle } from 'react-native';

import type { AnalyzedToken, Analysis, GrammarHit, JlptLevel, RubySegment, Sentence } from '@/api/types';
import { AppText, Ruby } from '@/components';
import { grammarMarks, hitsAt, splitByMarks, type GrammarMark } from '@/features/grammar/marks';
import { gz } from '@/features/grammar/strings';
import { buildParagraphs, tokenKey, tokenLook, type Paragraph, type TokenLook } from '@/features/reading/look';
import { useSettings } from '@/state';
import { SCREEN_PADDING, useTheme, type Theme } from '@/theme';

export type ReadingViewProps = {
  analysis: Analysis;
  onTokenPress(token: AnalyzedToken, sentence: Sentence): void;
  /** Furigana above kanji (default: the user's furiganaDefault setting). */
  showFurigana?: boolean;
  /** Token whose sheet is open (drawn pressed). */
  selected?: AnalyzedToken | null;
  /** Underline detected grammar (dashed = not in my grammar library) and show a grammar chip per sentence. */
  showGrammar?: boolean;
  /** Tap on an underlined particle/auxiliary (content words open the word sheet). */
  onGrammarPress?(hits: GrammarHit[], sentence: Sentence): void;
  /** Tap on a sentence's grammar chip. */
  onSentencePress?(sentence: Sentence): void;
  /** Rendered above the text inside the scroll view. */
  header?: ReactElement | null;
  footer?: ReactElement | null;
  contentContainerStyle?: StyleProp<ViewStyle>;
};

/**
 * Article text as tappable chunks. Unknown words are highlighted (faintly when easier than my
 * level), learning words are blue, known/ignored words plain. Long-press a merged compound to
 * split it into its parts. Paragraphs are list items so long articles stay fast.
 */
export default function ReadingView(props: ReadingViewProps) {
  const { analysis, onTokenPress, selected = null, header, footer, contentContainerStyle, showGrammar = false, onGrammarPress, onSentencePress } = props;
  const settings = useSettings();
  const showFurigana = props.showFurigana ?? settings.furiganaDefault;
  const theme = useTheme();
  const paragraphs = useMemo(() => buildParagraphs(analysis), [analysis]);
  const [split, setSplit] = useState<ReadonlySet<string>>(() => new Set());

  const toggleSplit = useCallback((token: AnalyzedToken) => {
    setSplit((prev) => {
      const next = new Set(prev);
      const key = tokenKey(token);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  }, []);

  const selectedKey = selected ? tokenKey(selected) : null;

  const renderItem = useCallback(
    ({ item }: { item: Paragraph }) => (
      <ParagraphView
        paragraph={item}
        text={analysis.text}
        myLevel={settings.myLevel}
        showFurigana={showFurigana}
        split={split}
        selectedKey={selectedKey}
        theme={theme}
        onTokenPress={onTokenPress}
        onTokenLongPress={toggleSplit}
        showGrammar={showGrammar}
        onGrammarPress={onGrammarPress}
        onSentencePress={onSentencePress}
      />
    ),
    [analysis.text, settings.myLevel, showFurigana, split, selectedKey, theme, onTokenPress, toggleSplit, showGrammar, onGrammarPress, onSentencePress],
  );

  return (
    <FlatList
      data={paragraphs}
      keyExtractor={(p) => p.key}
      renderItem={renderItem}
      extraData={renderItem}
      ListHeaderComponent={header ?? undefined}
      ListFooterComponent={footer ?? undefined}
      contentContainerStyle={[styles.content, contentContainerStyle]}
      initialNumToRender={12}
      windowSize={9}
      removeClippedSubviews={false}
    />
  );
}

type ParagraphViewProps = {
  paragraph: Paragraph;
  text: string;
  myLevel: JlptLevel | null;
  showFurigana: boolean;
  split: ReadonlySet<string>;
  selectedKey: string | null;
  theme: Theme;
  onTokenPress(token: AnalyzedToken, sentence: Sentence): void;
  onTokenLongPress(token: AnalyzedToken): void;
  showGrammar: boolean;
  onGrammarPress?(hits: GrammarHit[], sentence: Sentence): void;
  onSentencePress?(sentence: Sentence): void;
};

const ParagraphView = memo(function ParagraphView({
  paragraph,
  text,
  myLevel,
  showFurigana,
  split,
  selectedKey,
  theme,
  onTokenPress,
  onTokenLongPress,
  showGrammar,
  onGrammarPress,
  onSentencePress,
}: ParagraphViewProps) {
  const items: ReactElement[] = [];
  for (const sentence of paragraph.sentences) {
    let cursor = sentence.start;
    const marks = showGrammar ? grammarMarks(sentence) : [];
    for (const token of sentence.tokens) {
      if (token.start > cursor) pushGap(items, text.slice(cursor, token.start), `g${cursor}`, showFurigana, theme);
      const parts = split.has(tokenKey(token)) && token.parts?.length ? token.parts : null;
      if (parts) {
        for (const part of parts) {
          items.push(
            <TokenChunk
              key={`p${tokenKey(part)}`}
              token={part}
              sentence={sentence}
              look={tokenLook(part, myLevel)}
              selected={selectedKey === tokenKey(part)}
              showFurigana={showFurigana}
              theme={theme}
              onPress={onTokenPress}
              onLongPress={() => onTokenLongPress(token)}
              splitPart
              marks={marks}
              onGrammarPress={onGrammarPress}
            />,
          );
        }
      } else {
        items.push(
          <TokenChunk
            key={`t${tokenKey(token)}`}
            token={token}
            sentence={sentence}
            look={tokenLook(token, myLevel)}
            selected={selectedKey === tokenKey(token)}
            showFurigana={showFurigana}
            theme={theme}
            onPress={onTokenPress}
            onLongPress={token.parts?.length ? () => onTokenLongPress(token) : undefined}
            marks={marks}
            onGrammarPress={onGrammarPress}
          />,
        );
      }
      cursor = Math.max(cursor, token.end);
    }
    if (sentence.end > cursor) pushGap(items, text.slice(cursor, sentence.end), `g${cursor}`, showFurigana, theme);
    const count = sentence.grammar?.length ?? 0;
    if (showGrammar && count > 0 && onSentencePress) {
      items.push(
        <Pressable
          key={`s${sentence.start}`}
          onPress={() => onSentencePress(sentence)}
          accessibilityRole="button"
          accessibilityLabel={`${gz.reader.panelTitle}：${gz.reader.count(count)}`}
          style={({ pressed }) => [styles.grammarChip, { borderColor: theme.colors.primary }, pressed && { backgroundColor: theme.colors.token.pressedBg }]}
        >
          <AppText style={[styles.grammarChipText, { color: theme.colors.primary }]}>{`${gz.grammar} ${count}`}</AppText>
        </Pressable>,
      );
    }
  }
  return <View style={[styles.paragraph, paragraph.continued && styles.continued]}>{items}</View>;
});

function pushGap(items: ReactElement[], raw: string, key: string, showFurigana: boolean, theme: Theme) {
  const gap = raw.replace(/[\r\n]+/g, '');
  if (!gap) return;
  items.push(
    <Ruby key={key} segments={[{ t: gap }]} showFurigana={false} reserveRubySpace={showFurigana} color={theme.colors.text} />,
  );
}

type TokenChunkProps = {
  token: AnalyzedToken;
  sentence: Sentence;
  look: TokenLook;
  selected: boolean;
  showFurigana: boolean;
  theme: Theme;
  onPress(token: AnalyzedToken, sentence: Sentence): void;
  onLongPress?: () => void;
  splitPart?: boolean;
  /** Grammar underlines of the sentence (source offsets). */
  marks?: readonly GrammarMark[];
  onGrammarPress?(hits: GrammarHit[], sentence: Sentence): void;
};

/** Ruby text with the grammar-marked runs underlined in the level colour (dashed until in my library). */
function MarkedRuby({ segments, start, marks, showFurigana, color, theme }: {
  segments: readonly RubySegment[];
  start: number;
  marks: readonly GrammarMark[];
  showFurigana: boolean;
  color: string;
  theme: Theme;
}) {
  return (
    <View style={styles.marked}>
      {splitByMarks(segments, start, marks).map((piece, i) => (
        <View
          key={i}
          style={
            piece.mark
              ? {
                  borderBottomWidth: 2,
                  borderBottomColor: theme.colors.level[piece.mark.hit.level],
                  borderStyle: piece.mark.hit.status === 'new' ? 'dashed' : 'solid',
                }
              : undefined
          }
        >
          <Ruby segments={piece.segments} showFurigana={showFurigana} reserveRubySpace={showFurigana} color={color} />
        </View>
      ))}
    </View>
  );
}

function TokenChunk({ token, sentence, look, selected, showFurigana, theme, onPress, onLongPress, splitPart, marks = [], onGrammarPress }: TokenChunkProps) {
  const { colors } = theme;
  const segments: readonly RubySegment[] = token.ruby.length ? token.ruby : [{ t: token.text }];
  const chunkMarks = marks.filter((m) => m.start < token.end && token.start < m.end);
  const render = (color: string) =>
    chunkMarks.length > 0 ? (
      <MarkedRuby segments={segments} start={token.start} marks={chunkMarks} showFurigana={showFurigana} color={color} theme={theme} />
    ) : (
      <Ruby segments={segments} showFurigana={showFurigana} reserveRubySpace={showFurigana} color={color} />
    );
  if (!token.clickable) {
    if (chunkMarks.length > 0 && onGrammarPress) {
      return (
        <Pressable
          onPress={() => onGrammarPress(hitsAt(sentence, token.start, token.end, false), sentence)}
          accessibilityRole="button"
          accessibilityLabel={`${gz.grammar}：${chunkMarks.map((m) => m.hit.pattern).join('、')}`}
          style={({ pressed }) => [styles.chunk, pressed && { backgroundColor: colors.token.pressedBg }]}
        >
          {render(colors.text)}
        </Pressable>
      );
    }
    return render(colors.text);
  }
  const lookStyle: ViewStyle =
    look === 'new'
      ? { backgroundColor: colors.token.newBg }
      : look === 'newFaint'
        ? { backgroundColor: colors.token.newFaintBg, borderBottomWidth: 1, borderBottomColor: colors.token.newFaintUnderline }
        : look === 'learning'
          ? { backgroundColor: colors.token.learningBg, borderBottomWidth: 2, borderBottomColor: colors.token.learningUnderline }
          : {};
  const textColor = look === 'new' ? colors.token.newText : look === 'learning' ? colors.token.learningText : colors.text;
  return (
    <Pressable
      onPress={() => onPress(token, sentence)}
      onLongPress={onLongPress}
      delayLongPress={350}
      accessibilityRole="button"
      accessibilityLabel={token.lemma && token.lemma !== token.text ? `${token.text}（${token.lemma}）` : token.text}
      accessibilityHint={onLongPress && !splitPart ? '长按拆分复合词' : undefined}
      style={({ pressed }) => [
        styles.chunk,
        lookStyle,
        splitPart && { borderRightWidth: StyleSheet.hairlineWidth, borderRightColor: colors.border },
        (pressed || selected) && { backgroundColor: colors.token.pressedBg },
      ]}
    >
      {render(textColor)}
    </Pressable>
  );
}

const styles = StyleSheet.create({
  content: { paddingHorizontal: SCREEN_PADDING, paddingBottom: 48 },
  paragraph: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    alignItems: 'flex-end',
    marginTop: 14,
  },
  continued: { marginTop: 0 },
  chunk: { borderRadius: 4, marginHorizontal: 0.5 },
  marked: { flexDirection: 'row', alignItems: 'flex-end' },
  grammarChip: {
    alignSelf: 'flex-end',
    marginLeft: 3,
    marginBottom: 4,
    paddingHorizontal: 5,
    borderWidth: StyleSheet.hairlineWidth,
    borderRadius: 8,
  },
  grammarChipText: { fontSize: 11, lineHeight: 16 },
});
