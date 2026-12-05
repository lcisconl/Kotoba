//! Reader model: `Analysis` + options -> [`ReaderDocument`] (paragraphs, sentences, units with
//! ruby, look and grammar underline pieces), plus every lookup the reading screen needs, computed
//! from the stable keys / indices the UI passes back. Image sources also get overlay polygons.
//!
//! This is the logic of the Expo app's reading view (`src/features/reading/*`,
//! `src/features/grammar/marks.ts`, `spans.ts`, `SentencePanel.tsx`, `GrammarSheet.tsx`,
//! `src/features/image/ImageAnalysisView.tsx`, `app/source/[id].tsx`); the platform UIs only
//! draw what it returns and never touch UTF-16 offsets.
//!
//! Identification across the FFI:
//! - a sentence is its index in `Analysis::sentences` ([`ReaderSentence::index`]);
//! - a token (or a part of a compound) is its key `"start:end"` ([`ReaderToken::key`]);
//! - a grammar hit is its `grammar_id` within a sentence.

mod document;
mod image;
mod look;
mod marks;
mod utf16;

use std::sync::Arc;

use crate::error::CoreError;
use crate::model::limits::EXPLAIN_MAX_LENGTH;
use crate::model::{
    Analysis, AnalyzedToken, ExampleSentenceInput, GrammarHit, GrammarHitDisplay, GrammarSentenceInput, JlptLevel,
    Sentence, WordStatus,
};

pub use document::{
    ReaderDocument, ReaderGrammarChip, ReaderOptions, ReaderParagraph, ReaderPiece, ReaderSentence, ReaderSummary,
    ReaderToken, ReaderUnderline, ReaderUnit, TokenTap, is_line_end_prohibited, is_line_start_prohibited,
};
pub use image::{ReaderImageLayer, ReaderOverlay, image_layer};
pub use look::{
    MAX_PARAGRAPH_CHARS, ParagraphPlan, TokenLook, build_paragraphs, example_from_token, level_index, token_key,
    token_look,
};
pub use marks::{
    GrammarMark, MarkedPiece, ReaderTextSegment, grammar_marks, hits_at, relative_spans, span_segments,
    split_by_marks,
};

/// Content of the sentence panel ("这句话的语法").
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ReaderSentencePanel {
    pub sentence_index: u32,
    /// The sentence with the spans of all its hits marked (drawn in the primary colour).
    pub segments: Vec<ReaderTextSegment>,
    /// Every detected grammar point of the sentence, panel-only ones included, in server order.
    /// Empty: show "没有识别到语法点" + hint.
    pub hits: Vec<GrammarHit>,
    /// The trimmed sentence sent to `POST /sentences/explain`.
    pub explain_text: String,
    /// Longer than the explain limit: the AI button is disabled and "句子太长（最多 N 字）" shown.
    pub explain_too_long: bool,
    /// The explain limit (UTF-16 units) for that message.
    pub explain_max_length: u32,
}

/// The reader of one analysis. Immutable; build a new one when the analysis is refetched
/// (e.g. after a word's status changed).
#[derive(Debug, uniffi::Object)]
pub struct Reader {
    analysis: Analysis,
    text_index: utf16::Utf16Index,
}

impl Reader {
    /// Rust-side constructor (the facade builds readers from analyses it fetched).
    pub fn from_analysis(analysis: Analysis) -> Self {
        let text_index = utf16::Utf16Index::new(&analysis.text);
        Reader { analysis, text_index }
    }

    /// The analysis this reader was built from.
    pub fn analysis(&self) -> &Analysis {
        &self.analysis
    }

    fn sentence_at(&self, index: u32) -> Result<&Sentence, CoreError> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.analysis.sentences.get(i))
            .ok_or_else(|| CoreError::InvalidInput { reason: format!("no sentence {index}") })
    }

    fn token_in<'a>(&self, sentence: &'a Sentence, index: u32, key: &str) -> Result<&'a AnalyzedToken, CoreError> {
        find_token(sentence, key)
            .ok_or_else(|| CoreError::InvalidInput { reason: format!("no token {key} in sentence {index}") })
    }

    fn default_source(&self, source_id: Option<i64>) -> Option<i64> {
        source_id.or_else(|| self.analysis.source.as_ref().map(|s| s.id))
    }
}

/// Finds a token of a sentence, or a part of one of its compounds, by key.
fn find_token<'a>(sentence: &'a Sentence, key: &str) -> Option<&'a AnalyzedToken> {
    sentence.tokens.iter().find_map(|t| {
        if token_key(t) == key {
            Some(t)
        } else {
            t.parts.as_deref().and_then(|parts| parts.iter().find(|p| token_key(p) == key))
        }
    })
}

#[uniffi::export]
impl Reader {
    /// Builds a reader for an analysis.
    #[uniffi::constructor]
    pub fn new(analysis: Analysis) -> Arc<Self> {
        Arc::new(Self::from_analysis(analysis))
    }

    /// Header data: title, difficulty summary, hints, image / empty flags.
    pub fn summary(&self) -> ReaderSummary {
        document::summary(&self.analysis)
    }

    /// The reading view for these options. Cheap enough to rebuild on every toggle.
    pub fn document(&self, options: ReaderOptions) -> ReaderDocument {
        document::build(&self.analysis, &self.text_index, &options)
    }

    /// Number of sentences.
    pub fn sentence_count(&self) -> u32 {
        u32::try_from(self.analysis.sentences.len()).unwrap_or(u32::MAX)
    }

    /// Full text of a sentence.
    pub fn sentence_text(&self, sentence_index: u32) -> Result<String, CoreError> {
        Ok(self.sentence_at(sentence_index)?.text.clone())
    }

    /// The analysed token (or compound part) behind a key, for the word sheet.
    pub fn token(&self, sentence_index: u32, token_key: String) -> Result<AnalyzedToken, CoreError> {
        let sentence = self.sentence_at(sentence_index)?;
        Ok(self.token_in(sentence, sentence_index, &token_key)?.clone())
    }

    /// Grammar hits whose spans overlap the token. The word sheet lists them with
    /// `include_panel = true`; a tap on an underlined particle ([`TokenTap::Grammar`]) uses
    /// `include_panel = false`.
    pub fn hits_at(&self, sentence_index: u32, token_key: String, include_panel: bool) -> Result<Vec<GrammarHit>, CoreError> {
        let sentence = self.sentence_at(sentence_index)?;
        let token = self.token_in(sentence, sentence_index, &token_key)?;
        Ok(marks::hits_at(sentence, token.start, token.end, include_panel))
    }

    /// The sentence panel.
    pub fn sentence_panel(&self, sentence_index: u32) -> Result<ReaderSentencePanel, CoreError> {
        let sentence = self.sentence_at(sentence_index)?;
        let spans: Vec<_> = sentence.grammar.iter().flat_map(|h| relative_spans(&h.spans, sentence.start)).collect();
        let explain_text = utf16::js_trim(&sentence.text).to_owned();
        let max = u32::try_from(EXPLAIN_MAX_LENGTH).unwrap_or(u32::MAX);
        Ok(ReaderSentencePanel {
            sentence_index,
            segments: span_segments(&sentence.text, &spans),
            hits: sentence.grammar.clone(),
            explain_too_long: utf16::len16(&explain_text) > max,
            explain_text,
            explain_max_length: max,
        })
    }

    /// The hit to open for a grammar point the AI explanation found: the detected hit with the
    /// same id when the rules found it too, else a panel-only hit without spans.
    pub fn ai_point_hit(
        &self,
        sentence_index: u32,
        grammar_id: i64,
        level: JlptLevel,
        pattern: String,
    ) -> Result<GrammarHit, CoreError> {
        let sentence = self.sentence_at(sentence_index)?;
        Ok(sentence.grammar.iter().find(|h| h.grammar_id == grammar_id).cloned().unwrap_or(GrammarHit {
            grammar_id,
            level,
            pattern,
            spans: Vec::new(),
            display: GrammarHitDisplay::Panel,
            status: WordStatus::New,
            user_grammar_id: None,
        }))
    }

    /// The example sentence sent with `POST /words` when adding the token's word: sentence text,
    /// surface, sentence-relative UTF-16 offsets. `source_id` defaults to the analysis' source.
    pub fn word_example(
        &self,
        sentence_index: u32,
        token_key: String,
        source_id: Option<i64>,
    ) -> Result<ExampleSentenceInput, CoreError> {
        let sentence = self.sentence_at(sentence_index)?;
        let token = self.token_in(sentence, sentence_index, &token_key)?;
        Ok(example_from_token(token, sentence, self.default_source(source_id)))
    }

    /// The sentence sent with `POST /grammar/{id}/add`: sentence text and the hit's spans
    /// relative to the sentence (empty when the point was not detected in this sentence).
    /// `source_id` defaults to the analysis' source.
    pub fn grammar_sentence(
        &self,
        sentence_index: u32,
        grammar_id: i64,
        source_id: Option<i64>,
    ) -> Result<GrammarSentenceInput, CoreError> {
        let sentence = self.sentence_at(sentence_index)?;
        Ok(GrammarSentenceInput {
            text: sentence.text.clone(),
            spans: hit_relative_spans(sentence, grammar_id),
            source_id: self.default_source(source_id),
        })
    }

    /// "本句" in the grammar sheet: the sentence with this hit's spans marked (level colour).
    /// Empty when the hit has no spans in this sentence (the block is then hidden).
    pub fn grammar_sentence_segments(&self, sentence_index: u32, grammar_id: i64) -> Result<Vec<ReaderTextSegment>, CoreError> {
        let sentence = self.sentence_at(sentence_index)?;
        let spans = hit_relative_spans(sentence, grammar_id);
        Ok(if spans.is_empty() { Vec::new() } else { span_segments(&sentence.text, &spans) })
    }

    /// Overlay layer of an image source (`None` without usable image metadata).
    pub fn image_layer(&self, my_level: Option<JlptLevel>) -> Option<ReaderImageLayer> {
        image::image_layer(&self.analysis, my_level)
    }
}

fn hit_relative_spans(sentence: &Sentence, grammar_id: i64) -> Vec<crate::model::Span> {
    sentence
        .grammar
        .iter()
        .find(|h| h.grammar_id == grammar_id)
        .map(|h| relative_spans(&h.spans, sentence.start))
        .unwrap_or_default()
}
