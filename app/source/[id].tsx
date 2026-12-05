import { useQuery } from '@tanstack/react-query';
import { router, Stack, useLocalSearchParams } from 'expo-router';
import { useCallback, useState } from 'react';
import { StyleSheet, View } from 'react-native';

import { deleteSource, getSource } from '@/api/client';
import { errorMessage } from '@/api/errors';
import { queryClient } from '@/api/queryClient';
import { qk } from '@/api/queryKeys';
import type { AnalyzedToken, GrammarHit, Sentence } from '@/api/types';
import { AppText, EmptyState, ErrorView, IconButton, LoadingView, Screen, SegmentedControl } from '@/components';
import GrammarSheet, { type GrammarPick } from '@/features/grammar/GrammarSheet';
import SentencePanel from '@/features/grammar/SentencePanel';
import { gz } from '@/features/grammar/strings';
import ImageAnalysisView from '@/features/image/ImageAnalysisView';
import { DifficultySummary } from '@/features/reading/DifficultySummary';
import ReadingView from '@/features/reading/ReadingView';
import TokenSheet from '@/features/reading/TokenSheet';
import { zh } from '@/i18n/zh';
import { useSettings } from '@/state';
import { useTheme } from '@/theme';
import { confirmAction, showMessage } from '@/utils/dialogs';

type Picked = { token: AnalyzedToken; sentence: Sentence };
type Tab = 'image' | 'text';

const TABS = [
  { value: 'image' as const, label: zh.reading.imageTab },
  { value: 'text' as const, label: zh.reading.textTab },
];

/** Reading view of one source (image sources: photo with overlays + a text tab). */
export default function SourceScreen() {
  const params = useLocalSearchParams<{ id: string }>();
  const id = Number(params.id);
  const valid = Number.isInteger(id) && id > 0;
  const settings = useSettings();
  const { colors } = useTheme();
  const [furigana, setFurigana] = useState(settings.furiganaDefault);
  const [tab, setTab] = useState<Tab>('image');
  const [picked, setPicked] = useState<Picked | null>(null);
  const [grammarOn, setGrammarOn] = useState(settings.grammarUnderline);
  const [grammarPick, setGrammarPick] = useState<GrammarPick | null>(null);
  const [panel, setPanel] = useState<Sentence | null>(null);

  const query = useQuery({
    queryKey: qk.sources.detail(id),
    queryFn: () => getSource(id),
    enabled: valid,
  });
  const analysis = query.data;
  const source = analysis?.source ?? null;
  const isImage = !!analysis?.image && (source?.type === 'image' || source?.hasImage === true);

  const onTokenPress = useCallback((token: AnalyzedToken, sentence: Sentence) => setPicked({ token, sentence }), []);
  const onGrammarPress = useCallback((hits: GrammarHit[], sentence: Sentence) => setGrammarPick({ hits, sentence }), []);
  const onSentencePress = useCallback((sentence: Sentence) => setPanel(sentence), []);
  const onChanged = useCallback(() => {
    void query.refetch();
  }, [query]);

  async function remove() {
    if (!source) return;
    const ok = await confirmAction({
      title: `${zh.reading.deleteSource}「${source.title}」？`,
      message: zh.reading.deleteSourceConfirm,
      confirmLabel: zh.common.delete,
      destructive: true,
    });
    if (!ok) return;
    try {
      await deleteSource(source.id);
      queryClient.removeQueries({ queryKey: qk.sources.detail(source.id) });
      void queryClient.invalidateQueries({ queryKey: qk.sources.all });
      router.back();
    } catch (e) {
      showMessage(zh.reading.deleteSource, errorMessage(e));
    }
  }

  const headerRight = () => (
    <View style={styles.headerButtons}>
      {!isImage || tab === 'text' ? (
        <IconButton
          icon={grammarOn ? 'school' : 'school-outline'}
          color={grammarOn ? colors.primary : colors.textSecondary}
          accessibilityLabel={grammarOn ? gz.reader.toggleOff : gz.reader.toggleOn}
          onPress={() => setGrammarOn((v) => !v)}
        />
      ) : null}
      {!isImage || tab === 'text' ? (
        <IconButton
          icon={furigana ? 'text' : 'text-outline'}
          color={furigana ? colors.primary : colors.textSecondary}
          accessibilityLabel={furigana ? zh.reading.furiganaOff : zh.reading.furiganaOn}
          onPress={() => setFurigana((v) => !v)}
        />
      ) : null}
      {source ? <IconButton icon="trash-outline" accessibilityLabel={zh.reading.deleteSource} onPress={() => void remove()} /> : null}
    </View>
  );

  const header = analysis ? (
    <View style={styles.summary}>
      {source?.title ? (
        <AppText variant="heading" style={styles.title}>
          {source.title}
        </AppText>
      ) : null}
      <DifficultySummary difficulty={analysis.difficulty} />
      {analysis.sentences.some((s) => s.tokens.some((t) => t.parts?.length)) ? (
        <AppText variant="caption" tone="muted">
          {zh.reading.longPressToSplit}
        </AppText>
      ) : null}
    </View>
  ) : null;

  let body;
  if (!valid) body = <EmptyState icon="alert-circle-outline" title={zh.errors.not_found} />;
  else if (query.isPending) body = <LoadingView />;
  else if (query.isError) body = <ErrorView error={query.error} onRetry={() => void query.refetch()} />;
  else if (analysis && isImage) {
    body = (
      <View style={styles.flex}>
        <View style={styles.tabs}>
          <SegmentedControl options={TABS} value={tab} onChange={setTab} />
        </View>
        {tab === 'image' ? (
          <ImageAnalysisView analysis={analysis} sourceId={id} onTokenPress={onTokenPress} selected={picked?.token ?? null} />
        ) : (
          <ReadingView
            analysis={analysis}
            onTokenPress={onTokenPress}
            showFurigana={furigana}
            selected={picked?.token ?? null}
            header={header}
            showGrammar={grammarOn}
            onGrammarPress={onGrammarPress}
            onSentencePress={onSentencePress}
          />
        )}
      </View>
    );
  } else if (analysis) {
    body =
      analysis.sentences.length === 0 ? (
        <EmptyState icon="document-outline" title="没有可显示的文本" />
      ) : (
        <ReadingView
            analysis={analysis}
            onTokenPress={onTokenPress}
            showFurigana={furigana}
            selected={picked?.token ?? null}
            header={header}
            showGrammar={grammarOn}
            onGrammarPress={onGrammarPress}
            onSentencePress={onSentencePress}
          />
      );
  }

  return (
    <Screen padded={false}>
      <Stack.Screen options={{ title: source?.title || zh.screens.source, headerRight }} />
      {body}
      <TokenSheet
        token={picked?.token ?? null}
        sentence={picked?.sentence ?? null}
        sourceId={source?.id ?? (valid ? id : null)}
        onClose={() => setPicked(null)}
        onChanged={onChanged}
        onGrammar={(hits) => {
          const sentence = picked?.sentence ?? null;
          setPicked(null);
          setGrammarPick({ hits, sentence });
        }}
        onSentence={() => {
          const sentence = picked?.sentence ?? null;
          setPicked(null);
          setPanel(sentence);
        }}
      />
      <SentencePanel
        sentence={panel}
        onClose={() => setPanel(null)}
        onPick={(pick) => {
          setPanel(null);
          setGrammarPick(pick);
        }}
      />
      <GrammarSheet pick={grammarPick} sourceId={source?.id ?? (valid ? id : null)} onClose={() => setGrammarPick(null)} onChanged={onChanged} />
    </Screen>
  );
}

const styles = StyleSheet.create({
  flex: { flex: 1 },
  headerButtons: { flexDirection: 'row', alignItems: 'center' },
  summary: { gap: 10, paddingTop: 16, paddingBottom: 4 },
  title: { marginBottom: 2 },
  tabs: { paddingHorizontal: 16, paddingVertical: 10 },
});
