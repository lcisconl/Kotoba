import type { GrammarExample, GrammarPoint } from '@/api/types';

/** A piece of text, marked when it lies inside one of the grammar spans. */
export type SpanSegment = { text: string; hit: boolean };

/** Splits `text` at the given [start, end) spans (offsets within text; overlaps merged). */
export function spanSegments(text: string, spans: readonly (readonly [number, number])[]): SpanSegment[] {
  const sorted = spans
    .map(([s, e]) => [Math.max(0, s), Math.min(text.length, e)] as const)
    .filter(([s, e]) => e > s)
    .sort((a, b) => a[0] - b[0]);
  const out: SpanSegment[] = [];
  let pos = 0;
  for (const [s, e] of sorted) {
    if (e <= pos) continue;
    const start = Math.max(s, pos);
    if (start > pos) out.push({ text: text.slice(pos, start), hit: false });
    out.push({ text: text.slice(start, e), hit: true });
    pos = e;
  }
  if (pos < text.length) out.push({ text: text.slice(pos), hit: false });
  return out;
}

/** Shifts absolute spans (offsets into a source text) to be relative to a sentence starting at `offset`. */
export function relativeSpans(spans: readonly (readonly [number, number])[], offset: number): [number, number][] {
  return spans.map(([s, e]) => [s - offset, e - offset]);
}

/** The sentence a grammar card shows: one of my own examples first, else a published one. */
export type GrammarSentence = {
  text: string;
  spans: [number, number][];
  translation: string | null;
  translationPending: boolean;
  mine: boolean;
};

export function pickGrammarSentence(point: GrammarPoint, examples: readonly GrammarExample[], needSpans: boolean, seed = 0): GrammarSentence | null {
  const mine = examples.filter((e) => !needSpans || e.spans.length > 0);
  if (mine.length > 0) {
    const e = mine[seed % mine.length];
    return { text: e.text, spans: e.spans, translation: e.translation, translationPending: e.translationPending, mine: true };
  }
  const published = point.examples.filter((e) => !needSpans || e.spans.length > 0);
  if (published.length > 0) {
    const e = published[seed % published.length];
    return { text: e.ja, spans: e.spans, translation: e.en, translationPending: false, mine: false };
  }
  return null;
}

/** Chinese if translated, else the published English. */
export function grammarText(t: { zh: string | null; en: string | null }): string {
  return t.zh ?? t.en ?? '';
}
