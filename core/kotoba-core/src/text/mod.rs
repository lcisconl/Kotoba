//! Kana/kanji helpers, ruby helpers and UTF-16 <-> UTF-8 offset conversion.
//!
//! - [`kana`] ports the Expo client's `src/utils/kana.ts` (kana conversion, kanji detection,
//!   furigana alignment) with the same character ranges and the same alignment rules.
//! - [`utf16`] converts the API's UTF-16 code-unit offsets (`start`/`end`, spans) into UTF-8 byte
//!   offsets and string slices, and back.

pub mod kana;
pub mod utf16;

pub use kana::{
    has_kanji, is_kana, is_kanji, ruby_from_reading, ruby_text, to_hiragana, to_katakana,
};
pub use utf16::{
    Utf16Index, byte_to_utf16, utf16_len, utf16_slice, utf16_to_byte, utf16_to_byte_ceil,
    utf16_to_byte_floor, utf16_truncate,
};
