import { useQuery } from '@tanstack/react-query';
import { useMemo, useState } from 'react';
import { Pressable, StyleSheet, View, useWindowDimensions } from 'react-native';
import Svg, { Line, Rect } from 'react-native-svg';

import { getStats } from '@/api/client';
import { isNetworkError } from '@/api/errors';
import { qk } from '@/api/queryKeys';
import type { DailyStat, Stats } from '@/api/types';
import { AppText, ErrorView, LoadingView, Screen, SegmentedControl, Surface } from '@/components';
import { getStore } from '@/db';
import { rz } from '@/features/review/strings';
import { useTheme } from '@/theme';
import { svgPress } from '@/utils/svgPress';
import { localDateKey, startOfLocalDay } from '@/utils/time';

const RANGES = [
  { value: '7', label: rz.stats.range(7) },
  { value: '30', label: rz.stats.range(30) },
  { value: '90', label: rz.stats.range(90) },
];

/** Daily stats from this device's review history (used offline). */
async function localStats(days: number): Promise<Stats> {
  const store = await getStore();
  const since = startOfLocalDay(Date.now() - (days - 1) * 86_400_000);
  const history = await store.listHistorySince(since);
  const byDay = new Map<string, DailyStat>();
  for (let i = 0; i < days; i++) {
    const key = localDateKey(since + i * 86_400_000 + 3_600_000);
    byDay.set(key, { date: key, reviews: 0, again: 0, newCards: 0 });
  }
  for (const h of history) {
    const d = byDay.get(localDateKey(h.reviewedAtMs));
    if (!d) continue;
    d.reviews++;
    if (h.rating === 1) d.again++;
    if (h.wasNew) d.newCards++;
  }
  const counts = await store.countWordsByStatus();
  const total = history.length;
  return {
    daily: [...byDay.values()],
    retention: total ? history.filter((h) => h.rating > 1).length / total : 0,
    totalWords: counts.learning + counts.known + counts.ignored,
    learning: counts.learning,
    known: counts.known,
  };
}

function streak(daily: DailyStat[]): number {
  let n = 0;
  for (let i = daily.length - 1; i >= 0; i--) {
    if (daily[i].reviews > 0) n++;
    else if (i === daily.length - 1) continue; // today not started yet
    else break;
  }
  return n;
}

/** Review statistics: retention, totals, daily reviews (stacked: remembered / again) and new cards. */
export default function StatsScreen() {
  const [range, setRange] = useState('30');
  const days = Number(range);
  const server = useQuery({ queryKey: qk.reviews.stats(days), queryFn: () => getStats(days) });
  const offline = server.isError && isNetworkError(server.error);
  const local = useQuery({
    queryKey: [...qk.reviews.local, 'stats', days],
    queryFn: () => localStats(days),
    enabled: offline,
    networkMode: 'always',
  });
  const data = offline ? local.data : server.data;

  if (server.isPending || (offline && local.isPending)) return <LoadingView />;
  if (!data) return <ErrorView error={server.error ?? local.error} onRetry={() => void server.refetch()} />;

  return (
    <Screen scroll contentContainerStyle={styles.content}>
      <SegmentedControl options={RANGES} value={range} onChange={setRange} />
      {offline ? (
        <AppText variant="caption" tone="warning">
          {rz.stats.offline}
        </AppText>
      ) : null}
      <Body stats={data} days={days} />
    </Screen>
  );
}

function Body({ stats, days }: { stats: Stats; days: number }) {
  const { colors } = useTheme();
  const [selected, setSelected] = useState<number | null>(null);
  const [showTable, setShowTable] = useState(false);
  const totals = useMemo(() => {
    const reviews = stats.daily.reduce((s, d) => s + d.reviews, 0);
    const again = stats.daily.reduce((s, d) => s + d.again, 0);
    const studyDays = stats.daily.filter((d) => d.reviews > 0).length;
    return { reviews, again, studyDays };
  }, [stats.daily]);

  if (totals.reviews === 0 && stats.totalWords === 0) {
    return <AppText tone="muted">{rz.stats.noData}</AppText>;
  }
  const sel = selected != null ? stats.daily[selected] : null;

  return (
    <View style={styles.body}>
      <View style={styles.tiles}>
        <Tile label={rz.stats.retention} value={`${Math.round(stats.retention * 100)}%`} hint={rz.stats.retentionHint} />
        <Tile label={rz.stats.totalWords} value={String(stats.totalWords)} />
        <Tile label={rz.stats.learning} value={String(stats.learning)} />
        <Tile label={rz.stats.known} value={String(stats.known)} />
        <Tile label={rz.stats.periodReviews} value={String(totals.reviews)} />
        <Tile label={rz.stats.perDay} value={(totals.reviews / Math.max(1, days)).toFixed(1)} />
        <Tile label={rz.stats.againRate} value={totals.reviews ? `${Math.round((totals.again / totals.reviews) * 100)}%` : '–'} />
        <Tile label={rz.stats.streak} value={rz.stats.streakValue(streak(stats.daily))} />
      </View>

      <Surface style={styles.chartBox}>
        <AppText variant="label" tone="secondary">
          {rz.stats.dailyReviews}
        </AppText>
        <BarChart daily={stats.daily} selected={selected} onSelect={setSelected} />
        <View style={styles.legend}>
          <Legend color={colors.success} label={rz.stats.seriesPassed} />
          <Legend color={colors.danger} label={rz.stats.seriesAgain} />
          <Legend color={colors.warning} label={rz.stats.seriesNew} />
        </View>
        <AppText variant="caption" tone="secondary">
          {sel
            ? `${sel.date}：${rz.stats.reviewsUnit(sel.reviews)} · ${rz.stats.seriesAgain} ${sel.again} · ${rz.stats.seriesNew} ${sel.newCards}`
            : `${stats.daily[0]?.date ?? ''} – ${stats.daily[stats.daily.length - 1]?.date ?? ''}`}
        </AppText>
      </Surface>

      <Pressable onPress={() => setShowTable((v) => !v)} accessibilityRole="button" style={styles.tableToggle}>
        <AppText tone="primary" variant="label">
          {showTable ? rz.stats.tableHide : rz.stats.tableShow}
        </AppText>
      </Pressable>
      {showTable ? (
        <Surface padded={false}>
          <TableRow cells={[rz.stats.tableDate, rz.stats.tableReviews, rz.stats.tableAgain, rz.stats.tableNew]} header />
          {[...stats.daily].reverse().map((d) => (
            <TableRow key={d.date} cells={[d.date, String(d.reviews), String(d.again), String(d.newCards)]} />
          ))}
        </Surface>
      ) : null}
    </View>
  );
}

function BarChart({ daily, selected, onSelect }: { daily: DailyStat[]; selected: number | null; onSelect: (i: number | null) => void }) {
  const { colors } = useTheme();
  const { width: windowWidth } = useWindowDimensions();
  const width = Math.min(windowWidth, 760) - 64;
  const height = 150;
  const max = Math.max(1, ...daily.map((d) => d.reviews), ...daily.map((d) => d.newCards));
  const slot = width / Math.max(1, daily.length);
  const bar = Math.max(2, slot * 0.7);
  const y = (v: number) => height - (v / max) * (height - 8);
  const bars = daily.flatMap((d, i) => {
    const x = i * slot + (slot - bar) / 2;
    const passed = d.reviews - d.again;
    const opacity = selected != null && selected !== i ? 0.45 : 1;
    const items = [];
    if (passed > 0) {
      items.push(<Rect key={`${d.date}-p`} x={x} y={y(d.reviews)} width={bar} height={y(d.again) - y(d.reviews)} fill={colors.success} opacity={opacity} />);
    }
    if (d.again > 0) {
      items.push(<Rect key={`${d.date}-a`} x={x} y={y(d.again)} width={bar} height={height - y(d.again)} fill={colors.danger} opacity={opacity} />);
    }
    if (d.newCards > 0) {
      items.push(<Rect key={`${d.date}-n`} x={x} y={y(d.newCards) - 1} width={bar} height={2.5} fill={colors.warning} opacity={opacity} />);
    }
    return items;
  });
  // Transparent full-height columns on top of the bars make every day easy to tap.
  const hits = daily.map((d, i) => (
    <Rect key={`${d.date}-hit`} x={i * slot} y={0} width={slot} height={height} fill="#000" fillOpacity={0.001} {...svgPress(() => onSelect(selected === i ? null : i))} />
  ));
  return (
    <Svg width={width} height={height}>
      <Line x1={0} y1={height - 0.5} x2={width} y2={height - 0.5} stroke={colors.divider} strokeWidth={1} />
      {bars}
      {hits}
    </Svg>
  );
}

function Legend({ color, label }: { color: string; label: string }) {
  return (
    <View style={styles.legendItem}>
      <View style={[styles.legendDot, { backgroundColor: color }]} />
      <AppText variant="caption" tone="secondary">
        {label}
      </AppText>
    </View>
  );
}

function Tile({ label, value, hint }: { label: string; value: string; hint?: string }) {
  return (
    <Surface style={styles.tile} accessibilityLabel={hint ? `${label}：${value}。${hint}` : `${label}：${value}`}>
      <AppText variant="heading">{value}</AppText>
      <AppText variant="caption" tone="secondary">
        {label}
      </AppText>
    </Surface>
  );
}

function TableRow({ cells, header = false }: { cells: string[]; header?: boolean }) {
  const { colors } = useTheme();
  return (
    <View style={[styles.tr, { borderBottomColor: colors.divider }]}>
      {cells.map((c, i) => (
        <AppText key={i} variant={header ? 'label' : 'caption'} tone={header ? 'secondary' : 'default'} style={i === 0 ? styles.tdFirst : styles.td}>
          {c}
        </AppText>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  content: { gap: 14, paddingBottom: 40 },
  body: { gap: 14 },
  tiles: { flexDirection: 'row', flexWrap: 'wrap', gap: 10 },
  tile: { flexGrow: 1, flexBasis: '22%', minWidth: 140, gap: 2 },
  chartBox: { gap: 10 },
  legend: { flexDirection: 'row', gap: 14 },
  legendItem: { flexDirection: 'row', alignItems: 'center', gap: 6 },
  legendDot: { width: 10, height: 10, borderRadius: 2 },
  tableToggle: { paddingVertical: 8, alignSelf: 'flex-start' },
  tr: { flexDirection: 'row', paddingHorizontal: 12, paddingVertical: 8, borderBottomWidth: StyleSheet.hairlineWidth },
  tdFirst: { flex: 2 },
  td: { flex: 1, textAlign: 'right' },
});
