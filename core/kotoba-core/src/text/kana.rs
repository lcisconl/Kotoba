//! Japanese text helpers: kana conversion, kanji detection, furigana alignment.
//!
//! Port of the Expo client's `src/utils/kana.ts`. Character ranges and the alignment rule are
//! identical; the regular-expression based alignment is re-implemented as an explicit
//! backtracking matcher with the same (lazy, left-to-right) match order.

use std::collections::HashSet;

use crate::model::RubySegment;

/// First katakana handled by the conversion (`ァ`, U+30A1).
const KATAKANA_START: u32 = 0x30a1;
/// Last katakana handled by the conversion (`ヶ`, U+30F6).
const KATAKANA_END: u32 = 0x30f6;
/// Distance between a katakana and its hiragana counterpart.
const KANA_OFFSET: u32 = 0x60;

fn shift(ch: char, lo: u32, hi: u32, apply: impl Fn(u32) -> u32) -> char {
    let code = ch as u32;
    if (lo..=hi).contains(&code) { char::from_u32(apply(code)).unwrap_or(ch) } else { ch }
}

/// Converts katakana (`ァ`..`ヶ`) to hiragana; every other character is left untouched
/// (the long vowel mark `ー` stays as is).
///
/// ```
/// assert_eq!(kotoba_core::text::to_hiragana("タベル・ー"), "たべる・ー");
/// ```
pub fn to_hiragana(s: &str) -> String {
    s.chars().map(|c| shift(c, KATAKANA_START, KATAKANA_END, |x| x - KANA_OFFSET)).collect()
}

/// Converts hiragana (`ぁ`..`ゖ`) to katakana; every other character is left untouched.
pub fn to_katakana(s: &str) -> String {
    s.chars()
        .map(|c| shift(c, KATAKANA_START - KANA_OFFSET, KATAKANA_END - KANA_OFFSET, |x| x + KANA_OFFSET))
        .collect()
}

/// CJK ideograph, including `々` and `ヶ` (used inside kanji compounds).
///
/// Ranges: CJK Extension A (U+3400–U+4DBF), CJK Unified (U+4E00–U+9FFF), Compatibility
/// (U+F900–U+FAFF), U+3005, U+30F6 and the supplementary planes U+20000–U+2FFFF.
pub fn is_kanji(ch: char) -> bool {
    matches!(ch as u32,
        0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0x3005 | 0x30f6 | 0x20000..=0x2ffff)
}

/// True when `s` contains at least one [`is_kanji`] character.
pub fn has_kanji(s: &str) -> bool {
    s.chars().any(is_kanji)
}

/// Hiragana or katakana block character (U+3040–U+30FF, includes `ー` and `・`).
pub fn is_kana(ch: char) -> bool {
    // [぀-ゟ゠-ヿー] in the Expo app: hiragana block + katakana block, contiguous.
    matches!(ch as u32, 0x3040..=0x30ff)
}

/// A run of consecutive kanji / non-kanji characters.
struct Run {
    text: String,
    kanji: bool,
    /// For non-kanji runs: the run in hiragana, as characters (what the reading must contain).
    literal: Vec<char>,
}

fn split_runs(text: &str) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for ch in text.chars() {
        let k = is_kanji(ch);
        match runs.last_mut() {
            Some(last) if last.kanji == k => last.text.push(ch),
            _ => runs.push(Run { text: ch.to_string(), kanji: k, literal: Vec::new() }),
        }
    }
    for run in runs.iter_mut().filter(|r| !r.kanji) {
        run.literal = to_hiragana(&run.text).chars().collect();
    }
    runs
}

/// JavaScript's `.` (with the `u` flag, without `s`) does not match line terminators.
fn is_line_terminator(ch: char) -> bool {
    matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// Matches `runs[ri..]` against `reading[pos..]` to the end of the reading. Kanji runs are lazy
/// `(.+?)` groups, other runs literal text, exactly like the Expo client's anchored regex.
/// `caps` receives the reading slice (as char range) of every kanji run, in order.
fn match_runs(
    runs: &[Run],
    ri: usize,
    reading: &[char],
    pos: usize,
    caps: &mut Vec<(usize, usize)>,
    failed: &mut HashSet<(usize, usize)>,
) -> bool {
    let Some(run) = runs.get(ri) else { return pos == reading.len() };
    if failed.contains(&(ri, pos)) {
        return false;
    }
    if run.kanji {
        let mut end = pos;
        while end < reading.len() {
            if is_line_terminator(reading[end]) {
                break;
            }
            end += 1;
            caps.push((pos, end));
            if match_runs(runs, ri + 1, reading, end, caps, failed) {
                return true;
            }
            caps.pop();
        }
    } else {
        let lit = &run.literal;
        if reading.get(pos..pos + lit.len()) == Some(lit.as_slice())
            && match_runs(runs, ri + 1, reading, pos + lit.len(), caps, failed)
        {
            return true;
        }
    }
    failed.insert((ri, pos));
    false
}

/// Builds furigana segments for a word from its written form and reading, aligning okurigana:
/// `ruby_from_reading("食べる", Some("たべる"))` gives `[{t:"食", r:"た"}, {t:"べる"}]`.
///
/// - Empty `text` gives no segments.
/// - No (or empty) reading, or no kanji in `text`: one segment `{t: text}` without reading.
/// - The reading is converted to hiragana; when it cannot be aligned with the kana parts of
///   `text`, one segment carrying the whole reading is returned.
///
/// Used where the API gives lemma + reading but no `RubySegment[]` (library, review cards).
pub fn ruby_from_reading(text: &str, reading: Option<&str>) -> Vec<RubySegment> {
    if text.is_empty() {
        return Vec::new();
    }
    let reading = match reading {
        Some(r) if !r.is_empty() && has_kanji(text) => r,
        _ => return vec![RubySegment { t: text.to_string(), r: None }],
    };
    let runs = split_runs(text);
    let hira = to_hiragana(reading);
    let chars: Vec<char> = hira.chars().collect();
    let mut caps = Vec::new();
    if !match_runs(&runs, 0, &chars, 0, &mut caps, &mut HashSet::new()) {
        return vec![RubySegment { t: text.to_string(), r: Some(hira) }];
    }
    let mut caps = caps.into_iter();
    runs.into_iter()
        .map(|run| {
            let r = if run.kanji {
                caps.next().map(|(a, b)| chars[a..b].iter().collect::<String>())
            } else {
                None
            };
            RubySegment { t: run.text, r }
        })
        .collect()
}

/// Furigana segments of a word from lemma + reading, for the UIs (library rows, review cards,
/// dictionary entries): see [`ruby_from_reading`].
#[uniffi::export]
pub fn word_ruby(text: String, reading: Option<String>) -> Vec<RubySegment> {
    ruby_from_reading(&text, reading.as_deref())
}

/// Katakana → hiragana for the UIs (token sheet reading fallback): see [`to_hiragana`].
#[uniffi::export]
pub fn to_hiragana_text(text: String) -> String {
    to_hiragana(&text)
}

/// Plain text of ruby segments (the base text without readings).
pub fn ruby_text(segments: &[RubySegment]) -> String {
    segments.iter().map(|s| s.t.as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(t: &str, r: Option<&str>) -> RubySegment {
        RubySegment { t: t.into(), r: r.map(Into::into) }
    }

    #[test]
    fn kana_conversion() {
        assert_eq!(to_hiragana("カタカナ"), "かたかな");
        assert_eq!(to_hiragana("ァヴヵヶ"), "ぁゔゕゖ");
        assert_eq!(to_hiragana("コーヒー abc 漢字"), "こーひー abc 漢字");
        assert_eq!(to_hiragana("ヷ"), "ヷ"); // U+30F7 is outside the range
        assert_eq!(to_katakana("ひらがな"), "ヒラガナ");
        assert_eq!(to_katakana("ぁゖ"), "ァヶ");
        assert_eq!(to_katakana("ゝ"), "ゝ"); // U+309D is outside the range
        assert_eq!(to_katakana(&to_hiragana("テスト")), "テスト");
    }

    #[test]
    fn kanji_and_kana_classes() {
        for c in ['漢', '々', 'ヶ', '㐀', '豈', '𠀋', '𪚲'] {
            assert!(is_kanji(c), "{c}");
        }
        for c in ['あ', 'ア', 'ー', 'a', '。', '〆'] {
            assert!(!is_kanji(c), "{c}");
        }
        for c in ['あ', 'ゟ', 'ア', 'ー', '・', 'ヿ'] {
            assert!(is_kana(c), "{c}");
        }
        assert!(!is_kana('漢'));
        assert!(!is_kana('a'));
        assert!(has_kanji("お茶"));
        assert!(!has_kanji("おちゃ"));
        assert!(has_kanji("𠮟る"));
    }

    #[test]
    fn ruby_alignment() {
        assert_eq!(ruby_from_reading("食べる", Some("たべる")), vec![seg("食", Some("た")), seg("べる", None)]);
        assert_eq!(
            ruby_from_reading("お茶", Some("おちゃ")),
            vec![seg("お", None), seg("茶", Some("ちゃ"))]
        );
        assert_eq!(
            ruby_from_reading("取り扱い", Some("とりあつかい")),
            vec![seg("取", Some("と")), seg("り", None), seg("扱", Some("あつか")), seg("い", None)]
        );
        // Katakana readings are converted to hiragana.
        assert_eq!(ruby_from_reading("日本", Some("ニホン")), vec![seg("日本", Some("にほん"))]);
        // Katakana in the text matches a hiragana reading.
        assert_eq!(
            ruby_from_reading("ガス代", Some("がすだい")),
            vec![seg("ガス", None), seg("代", Some("だい"))]
        );
        // Lazy groups: the first kanji run takes as little as possible.
        assert_eq!(
            ruby_from_reading("見る見る", Some("みるみる")),
            vec![seg("見", Some("み")), seg("る", None), seg("見", Some("み")), seg("る", None)]
        );
        assert_eq!(
            ruby_from_reading("人々", Some("ひとびと")),
            vec![seg("人々", Some("ひとびと"))]
        );
    }

    #[test]
    fn ruby_fallbacks() {
        assert!(ruby_from_reading("", Some("あ")).is_empty());
        assert_eq!(ruby_from_reading("たべる", Some("たべる")), vec![seg("たべる", None)]);
        assert_eq!(ruby_from_reading("食べる", None), vec![seg("食べる", None)]);
        assert_eq!(ruby_from_reading("食べる", Some("")), vec![seg("食べる", None)]);
        // Okurigana does not match: whole reading on one segment.
        assert_eq!(ruby_from_reading("食べる", Some("たのむ")), vec![seg("食べる", Some("たのむ"))]);
        // A kanji group needs at least one character.
        assert_eq!(ruby_from_reading("食べる", Some("べる")), vec![seg("食べる", Some("べる"))]);
        // `.` does not match a line terminator.
        assert_eq!(ruby_from_reading("食", Some("た\nべ")), vec![seg("食", Some("た\nべ"))]);
    }

    #[test]
    fn ruby_text_joins_bases() {
        assert_eq!(ruby_text(&ruby_from_reading("取り扱い", Some("とりあつかい"))), "取り扱い");
        assert_eq!(ruby_text(&[]), "");
    }

    #[test]
    fn alignment_is_not_exponential() {
        let text = "漢あ".repeat(30) + "ん";
        let reading = "かあ".repeat(30) + "x";
        assert_eq!(ruby_from_reading(&text, Some(&reading)).len(), 1);
    }
}
