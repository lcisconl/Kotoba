import type { GrammarHit, RubySegment, Sentence } from '@/api/types';

/** One underlined range of the source text (a segment of a grammar hit). Offsets are source-global. */
export type GrammarMark = { start: number; end: number; hit: GrammarHit };

/** Underlined ranges of a sentence: segments of hits shown in the text (display 'highlight'). */
export function grammarMarks(sentence: Sentence): GrammarMark[] {
  const marks: GrammarMark[] = [];
  for (const hit of sentence.grammar ?? []) {
    if (hit.display !== 'highlight') continue;
    for (const [start, end] of hit.spans) if (end > start) marks.push({ start, end, hit });
  }
  return marks.sort((a, b) => a.start - b.start || b.end - a.end);
}

/** Hits whose spans overlap [start, end). */
export function hitsAt(sentence: Sentence, start: number, end: number, includePanel = true): GrammarHit[] {
  return (sentence.grammar ?? []).filter(
    (h) => (includePanel || h.display === 'highlight') && h.spans.some(([s, e]) => s < end && start < e),
  );
}

/** A run of a chunk's ruby segments, underlined when `mark` is set. */
export type MarkedPiece = { segments: RubySegment[]; mark: GrammarMark | null };

/**
 * Splits a chunk (its ruby segments, starting at source offset `start`) at the boundaries of the
 * grammar marks. Kana runs are split exactly; a kanji run with furigana stays whole and is
 * underlined when any mark touches it.
 */
export function splitByMarks(segments: readonly RubySegment[], start: number, marks: readonly GrammarMark[]): MarkedPiece[] {
  const markAt = (pos: number) => marks.find((m) => m.start <= pos && pos < m.end) ?? null;
  const pieces: MarkedPiece[] = [];
  const push = (seg: RubySegment, mark: GrammarMark | null) => {
    const last = pieces[pieces.length - 1];
    if (last && last.mark === mark) last.segments.push(seg);
    else pieces.push({ segments: [seg], mark });
  };
  let pos = start;
  for (const seg of segments) {
    const len = seg.t.length;
    if (seg.r) {
      // Atomic: underline if any mark overlaps it.
      push(seg, marks.find((m) => m.start < pos + len && pos < m.end) ?? null);
    } else {
      let i = 0;
      while (i < len) {
        const mark = markAt(pos + i);
        let j = i + 1;
        while (j < len && markAt(pos + j) === mark) j++;
        push({ t: seg.t.slice(i, j) }, mark);
        i = j;
      }
    }
    pos += len;
  }
  return pieces;
}
