import { useState, type ReactNode } from 'react';
import { Pressable, StyleSheet, View } from 'react-native';

import type { DictEntry, DictSense, LookupResult } from '@/api/types';
import { AppText, Chip } from '@/components';
import { lib } from '@/features/library/strings';
import { zh } from '@/i18n/zh';
import { useTheme } from '@/theme';

export type DictionaryInfoProps = {
  lookup: LookupResult;
  /** Senses shown before "展开" (default 4). */
  maxSenses?: number;
  showKanji?: boolean;
  showExamples?: boolean;
  /** Called with a Tatoeba sentence when the user wants it as an example of this word. */
  onUseExample?: (ja: string, zhText: string) => void;
  showCredits?: boolean;
};

/**
 * Dictionary data for a word: Tomoshi Chinese senses (with JMdict English when a sense has no
 * Chinese), the Wiktionary supplement, the AI gloss (tagged "AI 生成"), other homograph
 * entries, kanji breakdown and Tatoeba examples.
 */
export function DictionaryInfo({ lookup, maxSenses = 4, showKanji = true, showExamples = true, onUseExample, showCredits = true }: DictionaryInfoProps) {
  const { colors } = useTheme();
  const [expanded, setExpanded] = useState(false);
  const entry = lookup.entries[0] ?? null;
  const senses = entry?.senses ?? [];
  const visible = expanded ? senses : senses.slice(0, maxSenses);
  const hasZh = senses.some((s) => s.zh.length > 0) || (entry?.wiktionaryZh.length ?? 0) > 0;

  return (
    <View style={styles.root}>
      <Section title={zh.token.meanings}>
        {visible.map((sense, i) => (
          <SenseRow key={i} index={i + 1} sense={sense} />
        ))}
        {senses.length > maxSenses ? (
          <Pressable onPress={() => setExpanded((v) => !v)} accessibilityRole="button" style={styles.more}>
            <AppText variant="label" tone="primary">
              {expanded ? lib.showLess : lib.showMoreSenses(senses.length - maxSenses)}
            </AppText>
          </Pressable>
        ) : null}
        {entry && entry.wiktionaryZh.length > 0 ? (
          <View style={styles.block}>
            <AppText variant="caption" tone="muted">
              {zh.token.wiktionary}
            </AppText>
            {entry.wiktionaryZh.map((w, i) => (
              <AppText key={i} variant="body">
                {w.pos ? <AppText variant="caption" tone="muted">{`${w.pos}  `}</AppText> : null}
                {w.glosses.join('；')}
              </AppText>
            ))}
          </View>
        ) : null}
        {lookup.aiGloss ? (
          <View style={[styles.block, styles.aiRow]}>
            <View style={[styles.aiTag, { backgroundColor: colors.warningMuted }]}>
              <AppText variant="caption" color={colors.warning}>
                {zh.token.aiGenerated}
              </AppText>
            </View>
            <AppText variant="body" style={styles.flex}>
              {lookup.aiGloss.zh.join('；')}
            </AppText>
          </View>
        ) : null}
        {lookup.aiGlossPending ? (
          <AppText variant="caption" tone="warning" style={styles.block}>
            {zh.token.aiPending}
          </AppText>
        ) : null}
        {!entry && !lookup.aiGloss && !lookup.aiGlossPending ? (
          <AppText tone="muted">{lib.noDictEntry}</AppText>
        ) : null}
        {entry && !hasZh && !lookup.aiGloss && !lookup.aiGlossPending ? (
          <AppText variant="caption" tone="muted" style={styles.block}>
            {zh.token.noMeaning}
          </AppText>
        ) : null}
      </Section>

      {lookup.entries.length > 1 ? (
        <Section title={lib.otherEntries}>
          {lookup.entries.slice(1, 6).map((e) => (
            <OtherEntry key={e.jmdictId} entry={e} />
          ))}
        </Section>
      ) : null}

      {showKanji && lookup.kanji.length > 0 ? (
        <Section title={zh.token.kanji}>
          {lookup.kanji.map((k) => (
            <View key={k.literal} style={[styles.kanjiRow, { borderColor: colors.divider }]}>
              <AppText style={styles.kanjiLiteral}>{k.literal}</AppText>
              <View style={styles.flex}>
                {k.on.length ? (
                  <AppText variant="body">
                    <AppText variant="caption" tone="muted">{`${lib.kanjiOn} `}</AppText>
                    {k.on.join('、')}
                  </AppText>
                ) : null}
                {k.kun.length ? (
                  <AppText variant="body">
                    <AppText variant="caption" tone="muted">{`${lib.kanjiKun} `}</AppText>
                    {k.kun.join('、')}
                  </AppText>
                ) : null}
                {k.meanings.length ? (
                  <AppText variant="caption" tone="secondary">
                    {k.meanings.slice(0, 5).join(', ')}
                  </AppText>
                ) : null}
                <View style={styles.kanjiMeta}>
                  {k.strokes != null ? <Chip label={zh.token.strokes(k.strokes)} /> : null}
                  {k.grade != null ? <Chip label={zh.token.grade(k.grade)} /> : null}
                  {k.jlptOld != null ? <Chip label={lib.kanjiJlptOld(k.jlptOld)} /> : null}
                  {k.radicals.length ? <Chip label={`${lib.kanjiParts} ${k.radicals.join(' ')}`} /> : null}
                </View>
              </View>
            </View>
          ))}
        </Section>
      ) : null}

      {showExamples && lookup.examples.length > 0 ? (
        <Section title={lib.tatoeba}>
          {lookup.examples.map((ex, i) => (
            <View key={i} style={styles.example}>
              <AppText variant="body">{ex.ja}</AppText>
              <AppText variant="caption" tone="secondary">
                {ex.zh}
              </AppText>
              {onUseExample ? (
                <Pressable onPress={() => onUseExample(ex.ja, ex.zh)} accessibilityRole="button" style={styles.useExample}>
                  <AppText variant="caption" tone="primary">
                    {lib.addAsExample}
                  </AppText>
                </Pressable>
              ) : null}
            </View>
          ))}
        </Section>
      ) : null}

      {showCredits ? (
        <AppText variant="caption" tone="muted" style={styles.credit}>
          {[lib.dictCredit, showKanji && lookup.kanji.length ? lib.kanjiCredit : null, showExamples && lookup.examples.length ? lib.tatoebaCredit : null]
            .filter(Boolean)
            .join('\n')}
        </AppText>
      ) : null}
    </View>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <View style={styles.section}>
      <AppText variant="label" tone="secondary" style={styles.sectionTitle}>
        {title}
      </AppText>
      {children}
    </View>
  );
}

function SenseRow({ index, sense }: { index: number; sense: DictSense }) {
  const text = sense.zh.length ? sense.zh.join('；') : sense.en.join('; ');
  return (
    <View style={styles.sense}>
      <AppText variant="body" tone="muted" style={styles.senseIndex}>
        {index}.
      </AppText>
      <View style={styles.flex}>
        <AppText variant="body" tone={sense.zh.length ? 'default' : 'secondary'}>
          {text}
        </AppText>
        {sense.zh.length && sense.en.length ? (
          <AppText variant="caption" tone="muted" numberOfLines={2}>
            {sense.en.join('; ')}
          </AppText>
        ) : null}
        {sense.pos.length ? (
          <AppText variant="caption" tone="muted">
            {sense.pos.join(' · ')}
          </AppText>
        ) : null}
      </View>
    </View>
  );
}

function OtherEntry({ entry }: { entry: DictEntry }) {
  const head = entry.kanji[0] ?? entry.kana[0] ?? '';
  const reading = entry.kanji.length ? entry.kana[0] ?? '' : '';
  const first = entry.senses.find((s) => s.zh.length) ?? entry.senses[0];
  const gloss = first ? (first.zh.length ? first.zh.join('；') : first.en.join('; ')) : '';
  return (
    <View style={styles.other}>
      <AppText variant="bodyStrong">
        {head}
        {reading ? <AppText tone="secondary">{`【${reading}】`}</AppText> : null}
      </AppText>
      <AppText variant="caption" tone="secondary" numberOfLines={2}>
        {gloss}
      </AppText>
    </View>
  );
}

const styles = StyleSheet.create({
  root: { gap: 4 },
  flex: { flex: 1 },
  section: { marginTop: 14, gap: 6 },
  sectionTitle: { marginBottom: 2 },
  sense: { flexDirection: 'row', gap: 6 },
  senseIndex: { minWidth: 20 },
  more: { paddingVertical: 8 },
  block: { marginTop: 6, gap: 2 },
  aiRow: { flexDirection: 'row', alignItems: 'flex-start', gap: 8 },
  aiTag: { borderRadius: 4, paddingHorizontal: 6, paddingVertical: 1, marginTop: 2 },
  other: { gap: 1, paddingVertical: 2 },
  kanjiRow: { flexDirection: 'row', gap: 12, paddingVertical: 8, borderBottomWidth: StyleSheet.hairlineWidth },
  kanjiLiteral: { fontSize: 36, lineHeight: 44, minWidth: 44, textAlign: 'center' },
  kanjiMeta: { flexDirection: 'row', flexWrap: 'wrap', gap: 6, marginTop: 4 },
  example: { gap: 2, paddingVertical: 4 },
  useExample: { paddingVertical: 4, alignSelf: 'flex-start' },
  credit: { marginTop: 16 },
});
