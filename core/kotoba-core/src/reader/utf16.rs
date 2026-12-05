//! UTF-16 code-unit helpers for the reader.
//!
//! The API addresses text with UTF-16 code-unit offsets (JavaScript / C# string indices); Rust
//! strings are UTF-8. These helpers reproduce JavaScript's `String.prototype.slice` and `.length`
//! on `&str`. They are private to the reader on purpose (the `text` module owns the public
//! versions); the small duplication keeps the modules independent.
//!
//! Offsets that fall inside a surrogate pair (never produced by the server) are rounded up to the
//! end of that character, so a slice can never cut a character in half.

/// Length of `s` in UTF-16 code units (JavaScript `s.length`).
pub(crate) fn len16(s: &str) -> u32 {
    let n: usize = s.chars().map(char::len_utf16).sum();
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Maps UTF-16 offsets of one string to byte offsets, for repeated slicing of a long text.
#[derive(Debug, Clone)]
pub(crate) struct Utf16Index {
    /// `(utf16 offset, byte offset)` of every char start, followed by the end of the string.
    bounds: Vec<(u32, usize)>,
}

impl Utf16Index {
    pub(crate) fn new(s: &str) -> Self {
        let mut bounds = Vec::with_capacity(s.len() + 1);
        let mut u = 0u32;
        for (b, ch) in s.char_indices() {
            bounds.push((u, b));
            u = u.saturating_add(ch.len_utf16() as u32);
        }
        bounds.push((u, s.len()));
        Utf16Index { bounds }
    }

    /// Total length in UTF-16 code units.
    pub(crate) fn len16(&self) -> u32 {
        self.bounds.last().map_or(0, |b| b.0)
    }

    /// Byte offset of UTF-16 offset `u`, clamped to the string and rounded up to a char boundary.
    pub(crate) fn byte_at(&self, u: u32) -> usize {
        let i = self.bounds.partition_point(|&(x, _)| x < u);
        self.bounds.get(i).or(self.bounds.last()).map_or(0, |b| b.1)
    }

    /// The char boundary at or before `u` (clamped to the string).
    pub(crate) fn floor(&self, u: u32) -> u32 {
        let i = self.bounds.partition_point(|&(x, _)| x <= u);
        i.checked_sub(1).and_then(|i| self.bounds.get(i)).map_or(0, |b| b.0)
    }

    /// The char boundary at or after `u` (clamped to the string).
    pub(crate) fn ceil(&self, u: u32) -> u32 {
        let i = self.bounds.partition_point(|&(x, _)| x < u);
        self.bounds.get(i).or(self.bounds.last()).map_or(0, |b| b.0)
    }

    /// `s.slice(start, end)` with JavaScript semantics for non-negative offsets: clamped to the
    /// string, empty when `start >= end`.
    pub(crate) fn slice<'a>(&self, s: &'a str, start: u32, end: u32) -> &'a str {
        let a = self.byte_at(start);
        let b = self.byte_at(end);
        if a >= b { "" } else { s.get(a..b).unwrap_or("") }
    }
}

/// One-off `s.slice(start, end)` (see [`Utf16Index::slice`]).
pub(crate) fn slice16(s: &str, start: u32, end: u32) -> &str {
    Utf16Index::new(s).slice(s, start, end)
}

/// JavaScript's `\s` (ECMAScript WhiteSpace + LineTerminator).
pub(crate) fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n'
            | '\u{0B}'
            | '\u{0C}'
            | '\r'
            | ' '
            | '\u{A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

/// JavaScript's `String.prototype.trim`.
pub(crate) fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_counts_surrogate_pairs_twice() {
        assert_eq!(len16(""), 0);
        assert_eq!(len16("abc"), 3);
        assert_eq!(len16("日本語"), 3);
        assert_eq!(len16("🍣を"), 3);
        assert_eq!(len16("𠮷野家"), 4);
    }

    #[test]
    fn slice_like_javascript() {
        let s = "𠮷野家で🍣を食べた";
        let ix = Utf16Index::new(s);
        assert_eq!(ix.len16(), 11);
        assert_eq!(ix.slice(s, 0, 2), "𠮷");
        assert_eq!(ix.slice(s, 2, 4), "野家");
        assert_eq!(ix.slice(s, 5, 7), "🍣");
        assert_eq!(ix.slice(s, 7, 100), "を食べた");
        assert_eq!(ix.slice(s, 9, 3), "");
        assert_eq!(ix.slice(s, 100, 200), "");
        // Inside a surrogate pair: rounded up to the end of the character.
        assert_eq!(ix.slice(s, 1, 4), "野家");
        assert_eq!(ix.slice(s, 0, 1), "𠮷");
        assert_eq!(slice16("", 0, 3), "");
        assert_eq!((ix.floor(1), ix.ceil(1)), (0, 2));
        assert_eq!((ix.floor(2), ix.ceil(2)), (2, 2));
        assert_eq!((ix.floor(99), ix.ceil(99)), (11, 11));
    }

    #[test]
    fn js_whitespace() {
        assert_eq!(js_trim("\u{3000} 文\r\n"), "文");
        assert!(is_js_space('\u{FEFF}'));
        assert!(!is_js_space('\u{85}'));
    }
}
