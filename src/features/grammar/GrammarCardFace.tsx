import { StyleSheet, View } from 'react-native';

import { AppText, LevelBadge } from '@/components';
import { AudioButton } from '@/features/audio/AudioButton';
import { gz } from '@/features/grammar/strings';
import { grammarText, pickGrammarSentence, spanSegments } from '@/features/grammar/spans';
import { rz } from '@/features/review/strings';
import type { GrammarReviewItem } from '@/features/review/useReviewSession';
import { useTheme } from '@/theme';

/**
 * Front/back of a grammar card.
 * - grammar_usage: a sentence with the pattern highlighted → its meaning and use
 * - grammar_cloze: the pattern blanked out (meaning and translation as hints) → the form
 * The sentence is one of my own examples when there is one, else a published example.
 */
export function GrammarCardFace({ item, revealed }: { item: GrammarReviewItem; revealed: boolean }) {
  const { colors } = useTheme();
  const { card, point, grammar } = item;
  const cloze = card.type === 'grammar_cloze';
  const sentence = pickGrammarSentence(point, item.examples, cloze, card.reps);
  const meaning = grammarText(point.meaning);
  const formation = grammarText(point.formation);

  const sentenceBlock = (blank: boolean) =>
    sentence ? (
      <View style={styles.sentence}>
        <AppText variant="title" style={styles.sentenceText}>
          {spanSegments(sentence.text, sentence.spans).map((seg, i) =>
            seg.hit ? (
              <AppText
                key={i}
                variant="title"
                color={blank ? colors.primary : colors.token.newText}
                style={!blank ? { backgroundColor: colors.token.newBg } : undefined}
              >
                {blank ? '＿'.repeat(Math.max(2, seg.text.length)) : seg.text}
              </AppText>
            ) : (
              <AppText key={i} variant="title">
                {seg.text}
              </AppText>
            ),
          )}
        </AppText>
        {!blank ? <AudioButton target={{ kind: 'text', text: sentence.text.slice(0, 200) }} showCredit={false} size={18} /> : null}
      </View>
    ) : (
      <AppText variant="body" tone="muted" align="center">
        {gz.card.noSentence}
      </AppText>
    );

  const translation = sentence?.translation ? (
    <AppText variant="body" tone="secondary" align="center">
      {sentence.translation}
    </AppText>
  ) : sentence?.translationPending ? (
    <AppText variant="caption" tone="muted" align="center">
      {rz.session.translationPending}
    </AppText>
  ) : null;

  const answer = (
    <View style={[styles.answer, { borderColor: colors.divider }]}>
      <AppText variant="heading" align="center">
        {point.pattern}
      </AppText>
      {meaning ? (
        <AppText variant="body" align="center">
          {meaning}
        </AppText>
      ) : null}
      {formation ? (
        <View style={styles.row}>
          <AppText variant="caption" tone="muted">
            {gz.card.formation}
          </AppText>
          <AppText variant="caption" tone="secondary" style={styles.flex}>
            {formation}
          </AppText>
        </View>
      ) : null}
      {grammar.note ? (
        <View style={styles.row}>
          <AppText variant="caption" tone="muted">
            {gz.card.note}
          </AppText>
          <AppText variant="caption" style={styles.flex}>
            {grammar.note}
          </AppText>
        </View>
      ) : null}
      {point.meaning.zh ? (
        <AppText variant="caption" tone="muted" align="center">
          {gz.aiTranslated}
        </AppText>
      ) : null}
    </View>
  );

  return (
    <View style={styles.root}>
      <View style={styles.badges}>
        <LevelBadge level={point.level} />
        <AppText variant="caption" tone="muted">
          {gz.card.grammar}
        </AppText>
        {card.state === 0 ? (
          <AppText variant="caption" tone="warning">
            {rz.session.newCard}
          </AppText>
        ) : null}
      </View>

      <AppText variant="caption" tone="muted" align="center">
        {cloze ? gz.card.clozePrompt : gz.card.usagePrompt}
      </AppText>

      {cloze && !revealed ? (
        <>
          {sentenceBlock(true)}
          {meaning ? (
            <AppText variant="body" tone="secondary" align="center">
              {gz.card.hint(meaning)}
            </AppText>
          ) : null}
          {translation}
        </>
      ) : (
        <>
          {sentenceBlock(false)}
          {revealed ? (
            <>
              {translation}
              {answer}
            </>
          ) : null}
        </>
      )}
    </View>
  );
}

const styles = StyleSheet.create({
  root: { gap: 16 },
  badges: { flexDirection: 'row', alignItems: 'center', justifyContent: 'center', gap: 8 },
  sentence: { alignItems: 'center', gap: 6, paddingHorizontal: 4 },
  sentenceText: { textAlign: 'center', lineHeight: 34 },
  answer: { gap: 8, borderTopWidth: StyleSheet.hairlineWidth, paddingTop: 12 },
  row: { flexDirection: 'row', gap: 8, alignItems: 'flex-start' },
  flex: { flex: 1 },
});
