import { Image } from 'expo-image';
import { useMemo, useState } from 'react';
import { ActivityIndicator, ScrollView, StyleSheet, View, type LayoutChangeEvent } from 'react-native';
import Svg, { Polygon } from 'react-native-svg';

import { sourceImagePath } from '@/api/client';
import type { AnalyzedToken, Analysis, Quad, Sentence } from '@/api/types';
import { useAuthedImageSource } from '@/api/useAuthedImageSource';
import { AppText, ErrorView, IconButton } from '@/components';
import { overlayFill, tokenKey, tokenLook } from '@/features/reading/look';
import { useSettings } from '@/state';
import { useTheme } from '@/theme';
import { svgPress } from '@/utils/svgPress';

const ZOOMS = [1, 1.5, 2, 3] as const;

type Overlay = { key: string; token: AnalyzedToken; sentence: Sentence; boxes: Quad[]; fill: string };

function quadPoints(q: Quad): string {
  return q.map(([x, y]) => `${x},${y}`).join(' ');
}

/**
 * The uploaded photo with every recognised word drawn as a tappable translucent quad, coloured
 * like the reading view (unknown = amber, learning = blue). Quads are in image pixels; the SVG
 * uses the image size as its viewBox so they scale with the picture. Zoom with the +/- buttons.
 */
export default function ImageAnalysisView(props: {
  analysis: Analysis;
  sourceId: number;
  onTokenPress(token: AnalyzedToken, sentence: Sentence): void;
  /** Token whose sheet is open (outlined). */
  selected?: AnalyzedToken | null;
}) {
  const { analysis, sourceId, onTokenPress, selected = null } = props;
  const { colors } = useTheme();
  const settings = useSettings();
  const image = analysis.image;
  const { source, loading, error } = useAuthedImageSource(sourceImagePath(sourceId));
  const [width, setWidth] = useState(0);
  const [zoomIndex, setZoomIndex] = useState(0);
  const zoom = ZOOMS[zoomIndex];

  const overlays = useMemo<Overlay[]>(() => {
    const out: Overlay[] = [];
    for (const sentence of analysis.sentences) {
      for (const token of sentence.tokens) {
        if (!token.clickable || !token.boxes?.length) continue;
        const fill = overlayFill(tokenLook(token, settings.myLevel), colors.token) ?? 'rgba(0,0,0,0.01)';
        out.push({ key: tokenKey(token), token, sentence, boxes: token.boxes, fill });
      }
    }
    return out;
  }, [analysis, settings.myLevel, colors.token]);

  if (!image || image.width <= 0 || image.height <= 0) {
    return <ErrorView error={new Error('no image data')} />;
  }

  const displayWidth = Math.max(1, width * zoom);
  const displayHeight = (displayWidth * image.height) / image.width;
  const selectedKey = selected ? tokenKey(selected) : null;
  const onLayout = (e: LayoutChangeEvent) => setWidth(e.nativeEvent.layout.width);
  // Thin outline in image pixels that stays ~1.5 screen px whatever the zoom.
  const stroke = (1.5 * image.width) / displayWidth;

  return (
    <View style={styles.root} onLayout={onLayout}>
      {width > 0 ? (
        <ScrollView contentContainerStyle={styles.vertical} maximumZoomScale={1} minimumZoomScale={1}>
          <ScrollView horizontal scrollEnabled={zoom > 1} contentContainerStyle={{ width: displayWidth }}>
            <View style={{ width: displayWidth, height: displayHeight }}>
              {source ? (
                <Image
                  source={source}
                  style={StyleSheet.absoluteFill}
                  contentFit="fill"
                  transition={150}
                  accessibilityIgnoresInvertColors
                />
              ) : null}
              <Svg
                width={displayWidth}
                height={displayHeight}
                viewBox={`0 0 ${image.width} ${image.height}`}
                preserveAspectRatio="none"
                style={StyleSheet.absoluteFill}
              >
                {overlays.map((o) =>
                  o.boxes.map((box, i) => (
                    <Polygon
                      key={`${o.key}#${i}`}
                      points={quadPoints(box)}
                      fill={selectedKey === o.key ? colors.token.pressedBg : o.fill}
                      fillOpacity={selectedKey === o.key ? 0.55 : 1}
                      stroke={selectedKey === o.key ? colors.token.overlayStroke : 'none'}
                      strokeWidth={stroke}
                      {...svgPress(() => onTokenPress(o.token, o.sentence))}
                    />
                  )),
                )}
              </Svg>
              {loading ? <ActivityIndicator style={StyleSheet.absoluteFill} color={colors.primary} /> : null}
            </View>
          </ScrollView>
          {error ? <ErrorView error={error} /> : null}
          <AppText variant="caption" tone="muted" style={styles.hint}>
            点击高亮的词查看释义，「文本」页可以逐句阅读。
          </AppText>
        </ScrollView>
      ) : null}
      <View style={[styles.zoom, { backgroundColor: colors.surface, borderColor: colors.border }]}>
        <IconButton
          icon="remove"
          size={20}
          accessibilityLabel="缩小"
          disabled={zoomIndex === 0}
          onPress={() => setZoomIndex((z) => Math.max(0, z - 1))}
        />
        <AppText variant="caption" tone="secondary" style={styles.zoomLabel}>
          {`${zoom}×`}
        </AppText>
        <IconButton
          icon="add"
          size={20}
          accessibilityLabel="放大"
          disabled={zoomIndex === ZOOMS.length - 1}
          onPress={() => setZoomIndex((z) => Math.min(ZOOMS.length - 1, z + 1))}
        />
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  root: { flex: 1 },
  vertical: { paddingBottom: 72 },
  hint: { paddingHorizontal: 16, paddingTop: 10 },
  zoom: {
    position: 'absolute',
    right: 12,
    bottom: 16,
    flexDirection: 'row',
    alignItems: 'center',
    borderRadius: 24,
    borderWidth: StyleSheet.hairlineWidth,
    paddingHorizontal: 4,
  },
  zoomLabel: { minWidth: 32, textAlign: 'center' },
});
