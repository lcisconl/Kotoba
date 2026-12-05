//! Token look, token keys, paragraph grouping and word-example offsets. Port of the Expo app's
//! `src/features/reading/look.ts`.

use crate::model::{Analysis, AnalyzedToken, ExampleSentenceInput, JlptLevel, Sentence, WordStatus};

use super::utf16::{Utf16Index, is_js_space, len16, slice16};

/// How a chunk is marked in the reading view and on image overlays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum TokenLook {
    /// Unknown word at or above my level: highlighted (amber background, dark text).
    New,
    /// Unknown but easier than my level, or a proper noun: faint background + thin underline.
    NewFaint,
    /// In my library, learning: blue background + underline, blue text.
    Learning,
    /// Known / ignored words and non-clickable chunks: no decoration.
    Plain,
}

/// Index of a level in `N5, N4, N3, N2, N1, beyond` (easiest first).
pub fn level_index(level: JlptLevel) -> usize {
    match level {
        JlptLevel::N5 => 0,
        JlptLevel::N4 => 1,
        JlptLevel::N3 => 2,
        JlptLevel::N2 => 3,
        JlptLevel::N1 => 4,
        JlptLevel::Beyond => 5,
    }
}

/// Unknown words are highlighted; when the user set `my_level`, unknown words easier than that
/// level (and proper nouns) are only faintly marked. Learning words get the blue style; known and
/// ignored words, and non-clickable tokens, are plain.
pub fn token_look(token: &AnalyzedToken, my_level: Option<JlptLevel>) -> TokenLook {
    if !token.clickable {
        return TokenLook::Plain;
    }
    match token.status {
        WordStatus::Learning => return TokenLook::Learning,
        WordStatus::Known | WordStatus::Ignored => return TokenLook::Plain,
        WordStatus::New => {}
    }
    if token.proper {
        return TokenLook::NewFaint;
    }
    if let (Some(mine), Some(level)) = (my_level, token.level)
        && level_index(level) < level_index(mine)
    {
        return TokenLook::NewFaint;
    }
    TokenLook::New
}

/// Stable key of a token within its source text: `"{start}:{end}"` (UTF-16 offsets).
pub fn token_key(token: &AnalyzedToken) -> String {
    format!("{}:{}", token.start, token.end)
}

/// Paragraph chunks longer than this (UTF-16 units) are split at sentence boundaries.
pub const MAX_PARAGRAPH_CHARS: i64 = 400;

/// A paragraph: a run of sentences (indices into `Analysis::sentences`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParagraphPlan {
    /// Start offset of the first sentence, as a string (list key).
    pub key: String,
    pub sentences: std::ops::Range<usize>,
    /// True when this chunk continues the previous one (a long paragraph cut in pieces).
    pub continued: bool,
}

/// True when `s` ends with a line break followed only by whitespace (`/\n\s*$/`).
fn ends_with_line_break(s: &str) -> bool {
    s.chars().rev().take_while(|&c| is_js_space(c)).any(|c| c == '\n')
}

/// Groups sentences into paragraphs: a paragraph ends where the source text has a line break
/// after a sentence. Paragraphs reaching [`MAX_PARAGRAPH_CHARS`] are cut into several chunks,
/// the following chunk marked `continued`.
pub fn build_paragraphs(analysis: &Analysis) -> Vec<ParagraphPlan> {
    build_paragraphs_with(analysis, &Utf16Index::new(&analysis.text))
}

pub(crate) fn build_paragraphs_with(analysis: &Analysis, text_index: &Utf16Index) -> Vec<ParagraphPlan> {
    let sentences = &analysis.sentences;
    let mut out = Vec::new();
    let mut first = 0usize;
    let mut chars: i64 = 0;
    let mut continued = false;
    for (i, s) in sentences.iter().enumerate() {
        chars += i64::from(s.end) - i64::from(s.start);
        let next = sentences.get(i + 1);
        let gap = next.map_or("", |n| text_index.slice(&analysis.text, s.end, n.start));
        let line_break = ends_with_line_break(&s.text) || gap.contains('\n');
        if next.is_none() || line_break || chars >= MAX_PARAGRAPH_CHARS {
            out.push(ParagraphPlan { key: sentences[first].start.to_string(), sentences: first..i + 1, continued });
            continued = next.is_some() && !line_break;
            first = i + 1;
            chars = 0;
        }
    }
    out
}

/// Sentence-relative example offsets for `POST /words` (token offsets are source-global):
/// the sentence text, the token's surface in it, and its UTF-16 range within the sentence.
pub fn example_from_token(token: &AnalyzedToken, sentence: &Sentence, source_id: Option<i64>) -> ExampleSentenceInput {
    let start = token.start.saturating_sub(sentence.start);
    let end = len16(&sentence.text).min(token.end.saturating_sub(sentence.start));
    let surface = slice16(&sentence.text, start, end);
    ExampleSentenceInput {
        text: sentence.text.clone(),
        surface: if surface.is_empty() { token.text.clone() } else { surface.to_owned() },
        start,
        end,
        source_id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_break_rule() {
        assert!(ends_with_line_break("文。\n"));
        assert!(ends_with_line_break("文。\n\u{3000} "));
        assert!(!ends_with_line_break("文。 "));
        assert!(!ends_with_line_break("文\n。"));
    }

    #[test]
    fn level_order() {
        assert!(level_index(JlptLevel::N5) < level_index(JlptLevel::N1));
        assert!(level_index(JlptLevel::N1) < level_index(JlptLevel::Beyond));
    }
}
