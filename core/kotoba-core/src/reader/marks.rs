//! Grammar marks: which runs of the text are underlined, which hits sit at a place, and how a
//! token's ruby segments are cut at mark boundaries. Port of the Expo app's
//! `src/features/grammar/marks.ts` and `spans.ts`.
//!
//! All offsets are UTF-16 code units, as delivered by the server.

use crate::model::{GrammarHit, GrammarHitDisplay, RubySegment, Sentence, Span};

use super::utf16::{Utf16Index, len16};

/// One underlined range of the source text (a segment of a grammar hit). Offsets are
/// source-global; `hit` indexes `Sentence::grammar`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrammarMark {
    pub start: u32,
    pub end: u32,
    pub hit: usize,
}

impl GrammarMark {
    fn overlaps(&self, start: u32, end: u32) -> bool {
        self.start < end && start < self.end
    }
}

/// Underlined ranges of a sentence: the non-empty segments of hits shown in the text
/// (`display == highlight`), sorted by start ascending, then end descending (stable).
pub fn grammar_marks(sentence: &Sentence) -> Vec<GrammarMark> {
    let mut marks: Vec<GrammarMark> = sentence
        .grammar
        .iter()
        .enumerate()
        .filter(|(_, h)| h.display == GrammarHitDisplay::Highlight)
        .flat_map(|(i, h)| {
            h.spans.iter().filter(|s| s.end > s.start).map(move |s| GrammarMark { start: s.start, end: s.end, hit: i })
        })
        .collect();
    marks.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
    marks
}

/// Hits whose spans overlap `[start, end)`; panel-only hits are included when `include_panel`.
pub fn hits_at(sentence: &Sentence, start: u32, end: u32, include_panel: bool) -> Vec<GrammarHit> {
    sentence
        .grammar
        .iter()
        .filter(|h| {
            (include_panel || h.display == GrammarHitDisplay::Highlight)
                && h.spans.iter().any(|s| s.start < end && start < s.end)
        })
        .cloned()
        .collect()
}

/// A run of a chunk's ruby segments, underlined by `marks[mark]` when `mark` is set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkedPiece {
    pub segments: Vec<RubySegment>,
    pub mark: Option<usize>,
}

/// True when the segment carries a (non-empty) reading, i.e. is an atomic kanji run.
pub(crate) fn has_reading(seg: &RubySegment) -> bool {
    seg.r.as_deref().is_some_and(|r| !r.is_empty())
}

/// Splits a chunk (its ruby segments, starting at source offset `start`) at the boundaries of
/// `marks`. Kana runs are split exactly; a kanji run with furigana stays whole and is underlined
/// when any mark touches it. Consecutive runs under the same mark (or none) are merged.
///
/// Like the Expo app, the first matching mark in `marks` order wins where marks overlap.
pub fn split_by_marks(segments: &[RubySegment], start: u32, marks: &[GrammarMark]) -> Vec<MarkedPiece> {
    let mark_at = |pos: u32| marks.iter().position(|m| m.start <= pos && pos < m.end);
    let mut pieces: Vec<MarkedPiece> = Vec::new();
    let mut push = |seg: RubySegment, mark: Option<usize>| match pieces.last_mut() {
        Some(last) if last.mark == mark => last.segments.push(seg),
        _ => pieces.push(MarkedPiece { segments: vec![seg], mark }),
    };
    let mut pos = start;
    for seg in segments {
        let len = len16(&seg.t);
        if has_reading(seg) {
            let end = pos.saturating_add(len);
            push(seg.clone(), marks.iter().position(|m| m.overlaps(pos, end)));
        } else {
            // Group characters by the mark at their first code unit.
            let mut run = String::new();
            let mut run_mark: Option<Option<usize>> = None;
            let mut p = pos;
            for ch in seg.t.chars() {
                let mark = mark_at(p);
                if run_mark.is_some_and(|m| m != mark) {
                    push(RubySegment { t: std::mem::take(&mut run), r: None }, run_mark.flatten());
                }
                run_mark = Some(mark);
                run.push(ch);
                p = p.saturating_add(ch.len_utf16() as u32);
            }
            if let Some(mark) = run_mark {
                push(RubySegment { t: run, r: None }, mark);
            }
        }
        pos = pos.saturating_add(len);
    }
    pieces
}

/// A piece of a sentence, marked when it lies inside one of the grammar spans.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReaderTextSegment {
    pub text: String,
    pub hit: bool,
}

/// Splits `text` at the given `[start, end)` spans (UTF-16 offsets within `text`; clamped,
/// empty spans dropped, overlaps merged). Port of `spanSegments`. A span edge inside a surrogate
/// pair widens the span to the whole character.
pub fn span_segments(text: &str, spans: &[Span]) -> Vec<ReaderTextSegment> {
    let ix = Utf16Index::new(text);
    let len = ix.len16();
    let mut sorted: Vec<(u32, u32)> = spans
        .iter()
        .map(|s| (ix.floor(s.start), ix.ceil(s.end.min(len))))
        .filter(|(s, e)| e > s)
        .collect();
    sorted.sort_by_key(|&(s, _)| s);
    let mut out = Vec::new();
    let mut pos = 0u32;
    for (s, e) in sorted {
        if e <= pos {
            continue;
        }
        let start = s.max(pos);
        if start > pos {
            out.push(ReaderTextSegment { text: ix.slice(text, pos, start).to_owned(), hit: false });
        }
        out.push(ReaderTextSegment { text: ix.slice(text, start, e).to_owned(), hit: true });
        pos = e;
    }
    if pos < len {
        out.push(ReaderTextSegment { text: ix.slice(text, pos, len).to_owned(), hit: false });
    }
    out
}

/// [`span_segments`] for the UIs (grammar examples with spans relative to their own text).
#[uniffi::export]
pub fn sentence_segments(text: String, spans: Vec<Span>) -> Vec<ReaderTextSegment> {
    span_segments(&text, &spans)
}

/// Shifts absolute spans (offsets into the source text) to be relative to a sentence starting
/// at `offset`. Offsets before the sentence clamp to 0 (the API has no negative offsets).
pub fn relative_spans(spans: &[Span], offset: u32) -> Vec<Span> {
    spans.iter().map(|s| Span::new(s.start.saturating_sub(offset), s.end.saturating_sub(offset))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(t: &str, r: Option<&str>) -> RubySegment {
        RubySegment { t: t.into(), r: r.map(Into::into) }
    }

    fn texts(pieces: &[MarkedPiece]) -> Vec<(String, Option<usize>)> {
        pieces.iter().map(|p| (p.segments.iter().map(|s| s.t.as_str()).collect::<String>(), p.mark)).collect()
    }

    #[test]
    fn kana_split_exactly_kanji_atomic() {
        // 行った at 18..21, mark [20, 26) covers た only.
        let marks = [GrammarMark { start: 20, end: 26, hit: 0 }];
        let pieces = split_by_marks(&[seg("行", Some("い")), seg("った", None)], 18, &marks);
        assert_eq!(texts(&pieces), vec![("行っ".into(), None), ("た".into(), Some(0))]);
        assert_eq!(pieces[0].segments.len(), 2, "kanji run and kana run stay separate segments");

        // 思います at 83..87, mark [82, 85): kanji 思 touched -> whole, い marked, ます not.
        let marks = [GrammarMark { start: 82, end: 85, hit: 0 }];
        let pieces = split_by_marks(&[seg("思", Some("おも")), seg("います", None)], 83, &marks);
        assert_eq!(texts(&pieces), vec![("思い".into(), Some(0)), ("ます".into(), None)]);
    }

    #[test]
    fn surrogate_pairs_keep_offsets() {
        // "🍣すぎ" with a mark on すぎ (UTF-16 2..4 relative to 10).
        let marks = [GrammarMark { start: 12, end: 14, hit: 3 }];
        let pieces = split_by_marks(&[seg("🍣すぎて", None)], 10, &marks);
        assert_eq!(texts(&pieces), vec![("🍣".into(), None), ("すぎ".into(), Some(0)), ("て".into(), None)]);
        // A rare kanji with reading counts two units.
        let marks = [GrammarMark { start: 2, end: 3, hit: 0 }];
        let pieces = split_by_marks(&[seg("𠮷", Some("よし")), seg("野", None)], 0, &marks);
        assert_eq!(texts(&pieces), vec![("𠮷".into(), None), ("野".into(), Some(0))]);
    }

    #[test]
    fn adjacent_marks_stay_distinct() {
        let marks = [GrammarMark { start: 0, end: 1, hit: 0 }, GrammarMark { start: 1, end: 2, hit: 0 }];
        let pieces = split_by_marks(&[seg("ので", None)], 0, &marks);
        assert_eq!(texts(&pieces), vec![("の".into(), Some(0)), ("で".into(), Some(1))]);
    }

    #[test]
    fn span_segments_merge_and_clamp() {
        let segs = span_segments("𠮷野家で牛丼", &[Span::new(4, 5), Span::new(4, 6), Span::new(9, 20), Span::new(3, 3)]);
        let flat: Vec<(&str, bool)> = segs.iter().map(|s| (s.text.as_str(), s.hit)).collect();
        // Like the Expo app: overlapping spans never repeat text, adjacent hit pieces stay apart.
        assert_eq!(flat, vec![("𠮷野家", false), ("で", true), ("牛", true), ("丼", false)]);
        assert!(span_segments("", &[Span::new(0, 2)]).is_empty());
        let all = span_segments("あい", &[]);
        assert_eq!(all, vec![ReaderTextSegment { text: "あい".into(), hit: false }]);
    }

    #[test]
    fn relative_spans_shift() {
        assert_eq!(relative_spans(&[Span::new(20, 26), Span::new(3, 5)], 10), vec![Span::new(10, 16), Span::new(0, 0)]);
    }
}
