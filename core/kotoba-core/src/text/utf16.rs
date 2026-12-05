//! UTF-16 code-unit offsets <-> UTF-8 byte offsets.
//!
//! The API (like JavaScript and C#) counts text positions in UTF-16 code units: a character
//! outside the Basic Multilingual Plane (e.g. `𠮟`, emoji) occupies two units (a surrogate pair).
//! Rust strings are UTF-8, so every offset from the server must be converted before slicing.
//!
//! An offset that falls *between* the two halves of a surrogate pair cannot be represented in a
//! Rust string. The exact functions ([`utf16_to_byte`], [`Utf16Index::to_byte`]) return `None`
//! for it; the `_floor` / `_ceil` variants snap to the start / end of that character, and the
//! slicing helpers never split a character (start snaps down, end snaps up). Offsets beyond the
//! end are clamped by the lenient functions, like JavaScript's `String.prototype.slice`.

use std::ops::Range;

/// Length of `s` in UTF-16 code units (JavaScript's `String.length`).
pub fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// Walks `s` and returns `(byte, utf16)` of the boundary at or before `utf16_off`, plus the
/// width of the character starting there (0 at the end).
fn locate(s: &str, utf16_off: usize) -> (usize, usize, Option<char>) {
    let mut u = 0;
    for (b, ch) in s.char_indices() {
        let w = ch.len_utf16();
        if u + w > utf16_off {
            return (b, u, Some(ch));
        }
        u += w;
    }
    (s.len(), u, None)
}

/// Exact conversion: the byte offset of UTF-16 offset `utf16_off`, or `None` when it lies past
/// the end or inside a surrogate pair.
pub fn utf16_to_byte(s: &str, utf16_off: usize) -> Option<usize> {
    let (b, u, _) = locate(s, utf16_off);
    (u == utf16_off).then_some(b)
}

/// Lenient conversion: clamps to the end; an offset inside a surrogate pair snaps to the start
/// of that character.
pub fn utf16_to_byte_floor(s: &str, utf16_off: usize) -> usize {
    locate(s, utf16_off).0
}

/// Lenient conversion: clamps to the end; an offset inside a surrogate pair snaps to the end of
/// that character.
pub fn utf16_to_byte_ceil(s: &str, utf16_off: usize) -> usize {
    match locate(s, utf16_off) {
        (b, u, Some(ch)) if u < utf16_off => b + ch.len_utf8(),
        (b, _, _) => b,
    }
}

/// UTF-16 offset of byte offset `byte`, or `None` when it is past the end or not on a character
/// boundary.
pub fn byte_to_utf16(s: &str, byte: usize) -> Option<usize> {
    if !s.is_char_boundary(byte) {
        return None;
    }
    s.get(..byte).map(utf16_len)
}

/// `s.slice(start, end)` in UTF-16 units, JavaScript-style: offsets are clamped to the length and
/// `start >= end` gives `""`. Never splits a character: a start inside a surrogate pair includes
/// that character, and so does an end inside one.
pub fn utf16_slice(s: &str, start: usize, end: usize) -> &str {
    if start >= end {
        return "";
    }
    let a = utf16_to_byte_floor(s, start);
    let b = utf16_to_byte_ceil(s, end);
    s.get(a..b.max(a)).unwrap_or("")
}

/// The longest prefix of `s` with at most `max_units` UTF-16 code units (a surrogate pair that
/// would be cut in half is dropped). Used for limits such as `/tts/text` (≤ 200 units).
pub fn utf16_truncate(s: &str, max_units: usize) -> &str {
    &s[..utf16_to_byte_floor(s, max_units)]
}

/// Precomputed offset table for converting many offsets into the same string (e.g. all tokens
/// of an analysis) in `O(log n)` each.
#[derive(Debug, Clone)]
pub struct Utf16Index {
    /// UTF-16 offset of every character start, plus the total length at the end.
    utf16: Vec<usize>,
    /// Byte offset of every character start, plus the total byte length at the end.
    bytes: Vec<usize>,
}

impl Utf16Index {
    /// Builds the table for `s`.
    pub fn new(s: &str) -> Self {
        let n = s.chars().count();
        let mut utf16 = Vec::with_capacity(n + 1);
        let mut bytes = Vec::with_capacity(n + 1);
        let mut u = 0;
        for (b, ch) in s.char_indices() {
            utf16.push(u);
            bytes.push(b);
            u += ch.len_utf16();
        }
        utf16.push(u);
        bytes.push(s.len());
        Self { utf16, bytes }
    }

    /// Total length in UTF-16 code units.
    pub fn utf16_len(&self) -> usize {
        self.utf16.last().copied().unwrap_or(0)
    }

    /// Total length in bytes.
    pub fn byte_len(&self) -> usize {
        self.bytes.last().copied().unwrap_or(0)
    }

    /// Exact conversion (see [`utf16_to_byte`]).
    pub fn to_byte(&self, utf16_off: usize) -> Option<usize> {
        self.utf16.binary_search(&utf16_off).ok().map(|i| self.bytes[i])
    }

    /// Lenient conversion snapping down (see [`utf16_to_byte_floor`]).
    pub fn to_byte_floor(&self, utf16_off: usize) -> usize {
        match self.utf16.binary_search(&utf16_off) {
            Ok(i) => self.bytes[i],
            Err(0) => 0,
            Err(i) => self.bytes[(i - 1).min(self.bytes.len() - 1)],
        }
        .min(self.byte_len())
    }

    /// Lenient conversion snapping up (see [`utf16_to_byte_ceil`]).
    pub fn to_byte_ceil(&self, utf16_off: usize) -> usize {
        match self.utf16.binary_search(&utf16_off) {
            Ok(i) => self.bytes[i],
            Err(i) => self.bytes.get(i).copied().unwrap_or(self.byte_len()),
        }
    }

    /// UTF-16 offset of a byte offset on a character boundary (see [`byte_to_utf16`]).
    pub fn to_utf16(&self, byte: usize) -> Option<usize> {
        self.bytes.binary_search(&byte).ok().map(|i| self.utf16[i])
    }

    /// Exact conversion of a UTF-16 span `[start, end)` into a byte range; `None` when an end
    /// is out of range, inside a surrogate pair, or `start > end`.
    pub fn span_to_bytes(&self, start: usize, end: usize) -> Option<Range<usize>> {
        let a = self.to_byte(start)?;
        let b = self.to_byte(end)?;
        (a <= b).then_some(a..b)
    }

    /// Lenient conversion of a UTF-16 span into a byte range with the same rules as
    /// [`utf16_slice`] (clamped, never splitting a character, empty when `start >= end`).
    pub fn span_to_bytes_lenient(&self, start: usize, end: usize) -> Range<usize> {
        if start >= end {
            let a = self.to_byte_floor(start);
            return a..a;
        }
        let a = self.to_byte_floor(start);
        a..self.to_byte_ceil(end).max(a)
    }

    /// Converts a byte range back into a UTF-16 span; `None` unless both ends are character
    /// boundaries.
    pub fn bytes_to_span(&self, range: Range<usize>) -> Option<(usize, usize)> {
        Some((self.to_utf16(range.start)?, self.to_utf16(range.end)?))
    }

    /// `s[start..end]` in UTF-16 units with [`utf16_slice`] semantics. `s` must be the string the
    /// index was built for; returns `""` if it is not compatible.
    pub fn slice<'a>(&self, s: &'a str, start: usize, end: usize) -> &'a str {
        s.get(self.span_to_bytes_lenient(start, end)).unwrap_or("")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // "a" (1 unit, 1 byte) + "𠮟" (2 units, 4 bytes) + "る" (1 unit, 3 bytes) + "😀" (2, 4) + "!"
    const S: &str = "a𠮟る😀!";

    #[test]
    fn lengths() {
        assert_eq!(utf16_len(""), 0);
        assert_eq!(utf16_len("abc"), 3);
        assert_eq!(utf16_len("日本語"), 3);
        assert_eq!(utf16_len(S), 7);
        assert_eq!(utf16_len(S), S.encode_utf16().count());
        let idx = Utf16Index::new(S);
        assert_eq!(idx.utf16_len(), 7);
        assert_eq!(idx.byte_len(), S.len());
        assert_eq!(Utf16Index::new("").utf16_len(), 0);
    }

    #[test]
    fn exact_offsets() {
        let expected = [Some(0), Some(1), None, Some(5), Some(8), None, Some(12), Some(13), None];
        let idx = Utf16Index::new(S);
        for (u, want) in expected.iter().enumerate() {
            assert_eq!(utf16_to_byte(S, u), *want, "utf16 {u}");
            assert_eq!(idx.to_byte(u), *want, "index utf16 {u}");
        }
        for (b, want) in [(0, Some(0)), (1, Some(1)), (2, None), (5, Some(3)), (8, Some(4)), (12, Some(6)), (13, Some(7)), (14, None)] {
            assert_eq!(byte_to_utf16(S, b), want, "byte {b}");
            assert_eq!(idx.to_utf16(b), want, "index byte {b}");
        }
    }

    #[test]
    fn lenient_offsets_snap_around_surrogates() {
        let idx = Utf16Index::new(S);
        // Inside 𠮟 (units 1..3): floor -> its start, ceil -> its end.
        assert_eq!(utf16_to_byte_floor(S, 2), 1);
        assert_eq!(utf16_to_byte_ceil(S, 2), 5);
        assert_eq!(idx.to_byte_floor(2), 1);
        assert_eq!(idx.to_byte_ceil(2), 5);
        // Past the end: clamped.
        assert_eq!(utf16_to_byte_floor(S, 99), S.len());
        assert_eq!(utf16_to_byte_ceil(S, 99), S.len());
        assert_eq!(idx.to_byte_floor(99), S.len());
        assert_eq!(idx.to_byte_ceil(99), S.len());
        // Exact boundaries are unchanged.
        for u in [0, 1, 3, 4, 6, 7] {
            assert_eq!(utf16_to_byte_floor(S, u), utf16_to_byte(S, u).unwrap_or(usize::MAX));
            assert_eq!(utf16_to_byte_ceil(S, u), idx.to_byte_ceil(u));
            assert_eq!(utf16_to_byte_floor(S, u), idx.to_byte_floor(u));
        }
    }

    #[test]
    fn slices() {
        assert_eq!(utf16_slice(S, 0, 1), "a");
        assert_eq!(utf16_slice(S, 1, 3), "𠮟");
        assert_eq!(utf16_slice(S, 3, 4), "る");
        assert_eq!(utf16_slice(S, 4, 6), "😀");
        assert_eq!(utf16_slice(S, 1, 7), "𠮟る😀!");
        assert_eq!(utf16_slice(S, 6, 100), "!");
        assert_eq!(utf16_slice(S, 3, 3), "");
        assert_eq!(utf16_slice(S, 5, 2), "");
        assert_eq!(utf16_slice(S, 50, 60), "");
        // Half a surrogate pair widens to the whole character.
        assert_eq!(utf16_slice(S, 2, 3), "𠮟");
        assert_eq!(utf16_slice(S, 0, 2), "a𠮟");
        let idx = Utf16Index::new(S);
        for (a, b) in [(0, 1), (1, 3), (2, 3), (0, 2), (4, 6), (5, 2), (6, 100), (50, 60)] {
            assert_eq!(idx.slice(S, a, b), utf16_slice(S, a, b), "{a}..{b}");
        }
    }

    #[test]
    fn spans_round_trip() {
        let text = "今日は𩸽を食べた。😀";
        let idx = Utf16Index::new(text);
        let units: Vec<u16> = text.encode_utf16().collect();
        // Every char-boundary span agrees with slicing the UTF-16 encoding.
        let bounds: Vec<usize> = (0..=units.len()).filter(|&u| idx.to_byte(u).is_some()).collect();
        for (i, &a) in bounds.iter().enumerate() {
            for &b in &bounds[i..] {
                let r = idx.span_to_bytes(a, b).expect("boundary span");
                assert_eq!(&text[r.clone()], String::from_utf16(&units[a..b]).expect("valid utf16"));
                assert_eq!(idx.bytes_to_span(r), Some((a, b)));
            }
        }
        assert_eq!(idx.span_to_bytes(4, 5), None); // inside 𩸽
        assert_eq!(idx.span_to_bytes(5, 3), None);
        assert_eq!(idx.span_to_bytes(0, 99), None);
        assert_eq!(idx.span_to_bytes_lenient(4, 5), 9..13);
    }

    #[test]
    fn truncate() {
        assert_eq!(utf16_truncate(S, 0), "");
        assert_eq!(utf16_truncate(S, 1), "a");
        assert_eq!(utf16_truncate(S, 2), "a"); // would split 𠮟
        assert_eq!(utf16_truncate(S, 3), "a𠮟");
        assert_eq!(utf16_truncate(S, 100), S);
        let long = "あ".repeat(250);
        assert_eq!(utf16_len(utf16_truncate(&long, 200)), 200);
    }
}
