import { StyleSheet, View } from 'react-native';

import type { Example } from '@/api/types';
import { AppText, LevelBadge, RubyWord } from '@/components';
import { AudioButton } from '@/features/audio/AudioButton';
import { GrammarCardFace } from '@/features/grammar/GrammarCardFace';
import type { ReviewItem, WordReviewItem } from '@/features/review/useReviewSession';
import { rz } from '@/features/review/strings';
import { wordMeaningText } from '@/features/words/actions';
import { posLabel, verbClassLabel } from '@/i18n/zh';
import { useTheme } from '@/theme';

function exampleParts(ex: Example): { before: string; surface: string; after: string } | null {
  if (ex.end <= ex.start || ex.text.slice(ex.start, ex.end) !== ex.surface) return null;
  return { before: ex.text.slice(0, ex.start), surface: ex.surface, after: ex.text.slice(ex.end) };
}

/** Front/back of a review card (word or grammar). */
export function CardFace({ item, revealed, showFurigana }: { item: ReviewItem; revealed: boolean; showFurigana: boolean }) {
  return item.kind === 'grammar' ? (
    <GrammarCardFace item={item} revealed={revealed} />
  ) : (
    <WordCardFace item={item} revealed={revealed} showFurigana={showFurigana} />
  );
}

/**
 * Front/back of a word card.
 * - recognition: Japanese word → Chinese meaning
 * - recall: Chinese meaning (+ example with the word blanked out) → Japanese word
 * - listening: audio → word and meaning
 */
function WordCardFace({ item, revealed, showFurigana }: { item: WordReviewItem; revealed: boolean; showFurigana: boolean }) {
  const { colors } = useTheme();
  const { card, word } = item;
  const example = item.examples[0] ?? null;
  const parts = example ? exampleParts(example) : null;
  const meaning = wordMeaningText(word, 4);
  const audioTarget = { kind: 'word' as const, wordId: word.id, text: word.lemma, reading: word.reading };
  const posLine = [posLabel(word.pos), verbClassLabel(word.verbClass)].filter(Boolean).join(' · ');

  const wordBlock = (furigana: boolean) => (
    <View style={styles.center}>
      <RubyWord text={word.lemma} reading={word.reading} showFurigana={furigana} reserveRubySpace fontSize={40} fontWeight="600" />
    </View>
  );

  const meaningBlock = (
    <View style={styles.meaning}>
      <AppText variant="heading" align="center">
        {meaning || (word.meaning.pending ? rz.session.aiPending : rz.session.noMeaning)}
      </AppText>
      <AppText variant="caption" tone="muted" align="center">
        {posLine}
      </AppText>
    </View>
  );

  const exampleBlock = (cloze: boolean) =>
    example ? (
      <View style={[styles.example, { borderColor: colors.divider }]}>
        <AppText variant="caption" tone="muted">
          {rz.session.example}
        </AppText>
        {parts ? (
          <AppText variant="body">
            {parts.before}
            <AppText
              variant="bodyStrong"
              color={cloze ? colors.primary : colors.token.newText}
              style={!cloze ? { backgroundColor: colors.token.newFaintBg } : undefined}
            >
              {cloze ? '＿'.repeat(Math.max(2, parts.surface.length)) : parts.surface}
            </AppText>
            {parts.after}
          </AppText>
        ) : (
          <AppText variant="body">{cloze ? example.text.split(word.lemma).join('＿＿') : example.text}</AppText>
        )}
        {example.translation ? (
          <AppText variant="caption" tone="secondary">
            {example.translation}
          </AppText>
        ) : example.translationPending ? (
          <AppText variant="caption" tone="muted">
            {rz.session.translationPending}
          </AppText>
        ) : null}
        {!cloze ? <AudioButton target={{ kind: 'example', exampleId: example.id, text: example.text }} showCredit={false} size={18} /> : null}
      </View>
    ) : null;

  const extras = (
    <>
      {word.mnemonic ? (
        <View style={styles.mnemonic}>
          <AppText variant="caption" tone="muted">
            {rz.session.mnemonic}
          </AppText>
          <AppText variant="body">{word.mnemonic}</AppText>
        </View>
      ) : null}
    </>
  );

  return (
    <View style={styles.root}>
      <View style={styles.badges}>
        <LevelBadge level={word.level} estimated={word.levelEstimated} />
        {card.state === 0 ? (
          <AppText variant="caption" tone="warning">
            {rz.session.newCard}
          </AppText>
        ) : null}
      </View>

      {card.type === 'recognition' ? (
        <>
          <AppText variant="caption" tone="muted" align="center">
            {rz.session.recognitionPrompt}
          </AppText>
          {wordBlock(revealed || showFurigana)}
          {revealed ? (
            <>
              <View style={styles.center}>
                <AudioButton target={audioTarget} />
              </View>
              {meaningBlock}
              {exampleBlock(false)}
              {extras}
            </>
          ) : null}
        </>
      ) : card.type === 'recall' ? (
        <>
          <AppText variant="caption" tone="muted" align="center">
            {rz.session.recallPrompt}
          </AppText>
          {meaningBlock}
          {revealed ? (
            <>
              {wordBlock(true)}
              <View style={styles.center}>
                <AudioButton target={audioTarget} />
              </View>
              {exampleBlock(false)}
              {extras}
            </>
          ) : (
            exampleBlock(true)
          )}
        </>
      ) : (
        <>
          <AppText variant="caption" tone="muted" align="center">
            {rz.session.listeningPrompt}
          </AppText>
          <View style={styles.center}>
            <AudioButton target={audioTarget} size={32} />
          </View>
          {revealed ? (
            <>
              {wordBlock(true)}
              {meaningBlock}
              {exampleBlock(false)}
              {extras}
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
  center: { alignItems: 'center' },
  meaning: { gap: 4, paddingHorizontal: 8 },
  example: { gap: 6, borderTopWidth: StyleSheet.hairlineWidth, paddingTop: 12 },
  mnemonic: { gap: 2 },
});
