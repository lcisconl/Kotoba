//! Analysis of a text (reader input), sources and background jobs.

use serde::{Deserialize, Serialize};

use super::common::{LevelCounts, Quad, Span, null_as_default};
use super::enums::{
    GrammarHitDisplay, JlptLevel, JobStatus, JobType, OcrMode, PosCategory, SourceSort, SourceType,
    VerbClass, WordStatus,
};
use super::query::QueryPairs;
use super::time::ms;

/// A furigana segment: `r` (hiragana) goes over `t`; only kanji runs carry a reading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RubySegment {
    pub t: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r: Option<String>,
}

/// A display chunk of the analyzed text. Offsets are UTF-16 code units into `Analysis.text`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzedToken {
    /// Display chunk, e.g. "食べられなかった".
    pub text: String,
    pub start: u32,
    pub end: u32,
    /// false for particles, auxiliaries, symbols, numbers.
    pub clickable: bool,
    /// Dictionary form, "食べる".
    #[serde(default)]
    pub lemma: Option<String>,
    /// Hiragana reading of the lemma, "たべる".
    #[serde(default)]
    pub reading: Option<String>,
    #[serde(default)]
    pub pos: Option<PosCategory>,
    #[serde(default)]
    pub verb_class: Option<VerbClass>,
    /// Noun that takes する (勉強).
    #[serde(default)]
    pub suru: bool,
    /// Proper noun (人名/地名…).
    #[serde(default)]
    pub proper: bool,
    /// Furigana for `text`.
    #[serde(default, deserialize_with = "null_as_default")]
    pub ruby: Vec<RubySegment>,
    /// Present when the chunk is a merged compound; long-press splits into these.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<Vec<AnalyzedToken>>,
    #[serde(default)]
    pub jmdict_id: Option<i64>,
    #[serde(default)]
    pub level: Option<JlptLevel>,
    /// true = estimated from frequency/kanji, false = from the JLPT list.
    #[serde(default)]
    pub level_estimated: bool,
    pub status: WordStatus,
    /// My word id when `status != New`.
    #[serde(default)]
    pub word_id: Option<i64>,
    /// Image sources only: one quad per OCR line the token touches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boxes: Option<Vec<Quad>>,
}

/// A grammar point detected in a sentence (rule-based).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct GrammarHit {
    pub grammar_id: i64,
    /// N5..N1.
    pub level: JlptLevel,
    /// "Verb たことがある".
    pub pattern: String,
    /// UTF-16 offsets into the source text, one per pattern segment (あまり…ない).
    pub spans: Vec<Span>,
    pub display: GrammarHitDisplay,
    /// Mine; `New` = not in my grammar library.
    pub status: WordStatus,
    #[serde(default)]
    pub user_grammar_id: Option<i64>,
}

/// A sentence of the analyzed text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct Sentence {
    pub text: String,
    pub start: u32,
    pub end: u32,
    pub tokens: Vec<AnalyzedToken>,
    /// Detected grammar (`null` in analyses stored before grammar detection reads as empty).
    #[serde(default, deserialize_with = "null_as_default")]
    pub grammar: Vec<GrammarHit>,
}

/// Difficulty summary of a text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct ArticleDifficulty {
    /// 0..1, share of clickable non-proper tokens whose word is learning/known.
    pub coverage: f64,
    /// Clickable non-proper tokens.
    pub token_count: i32,
    /// Token counts per level (unknown level counted as `beyond`).
    pub distribution: LevelCounts,
    /// Lowest level L where tokens at <= L reach 95%.
    #[serde(default)]
    pub suggested_level: Option<JlptLevel>,
    /// Grammar hits in the text.
    #[serde(default)]
    pub grammar_count: i32,
    /// Grammar hits per level; `None` for sources analysed before grammar detection.
    #[serde(default)]
    pub grammar_distribution: Option<LevelCounts>,
    /// Same 95% rule over grammar hits.
    #[serde(default)]
    pub grammar_suggested_level: Option<JlptLevel>,
    /// The harder of `suggested_level` and `grammar_suggested_level`.
    #[serde(default)]
    pub overall_level: Option<JlptLevel>,
}

/// A source in the library list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SourceSummary {
    pub id: i64,
    #[serde(rename = "type")]
    pub source_type: SourceType,
    pub title: String,
    /// Unix ms.
    #[serde(with = "ms")]
    pub created_at: i64,
    pub char_count: i32,
    #[serde(default)]
    pub difficulty: Option<ArticleDifficulty>,
    #[serde(default)]
    pub has_image: bool,
}

/// One OCR line of an image source; offsets are UTF-16 code units into `Analysis.text`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct OcrLine {
    #[serde(rename = "box")]
    pub quad: Quad,
    pub text: String,
    pub start: u32,
    pub end: u32,
    #[serde(default)]
    pub vertical: bool,
}

/// Image metadata of an image source analysis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct AnalysisImage {
    pub width: i32,
    pub height: i32,
    pub lines: Vec<OcrLine>,
}

/// Result of analysing a text (`/analyze/*`, `/sources/{id}`, finished OCR jobs).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct Analysis {
    /// `None` when analysed with `save = false`.
    #[serde(default)]
    pub source: Option<SourceSummary>,
    pub text: String,
    pub sentences: Vec<Sentence>,
    pub difficulty: ArticleDifficulty,
    /// Image sources only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<AnalysisImage>,
    /// Parts of imported works only: the work and the neighbouring parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<super::work::WorkPosition>,
}

/// `Paged<SourceSummary>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct PagedSourceSummary {
    pub items: Vec<SourceSummary>,
    #[serde(default)]
    pub next_cursor: Option<String>,
}

/// A background job (`GET /jobs/{id}`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: i64,
    #[serde(rename = "type")]
    pub job_type: JobType,
    pub status: JobStatus,
    #[serde(default)]
    pub error: Option<String>,
    /// For OCR jobs when done.
    #[serde(default)]
    pub result: Option<Analysis>,
    #[serde(with = "ms")]
    pub created_at: i64,
    #[serde(with = "ms")]
    pub updated_at: i64,
}

// ---------------------------------------------------------------------------------------------
// Requests
// ---------------------------------------------------------------------------------------------

/// `POST /analyze/text` body (text ≤ 50 000 UTF-16 units).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct AnalyzeTextRequest {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub title: Option<String>,
    /// Defaults to true on the server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub save: Option<bool>,
}

/// `POST /analyze/url` body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AnalyzeUrlRequest {
    pub url: String,
}

/// Form fields of `POST /analyze/image` besides the `file` part.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AnalyzeImageFields {
    pub mode: OcrMode,
    #[uniffi(default)]
    pub title: Option<String>,
}

/// `POST /analyze/image` response (202).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzeImageAccepted {
    pub job_id: i64,
    pub source_id: i64,
}

/// `GET /sources` query.
#[derive(Debug, Clone, PartialEq, Eq, Default, uniffi::Record)]
pub struct SourcesQuery {
    #[uniffi(default)]
    pub sort: Option<SourceSort>,
    #[uniffi(default)]
    pub source_type: Option<SourceType>,
    #[uniffi(default)]
    pub cursor: Option<String>,
    #[uniffi(default)]
    pub limit: Option<i32>,
}

impl SourcesQuery {
    /// Query-string pairs (absent / empty values omitted).
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        let mut q = QueryPairs::default();
        q.opt("sort", self.sort.map(|v| v.as_str()));
        q.opt("type", self.source_type.map(|v| v.as_str()));
        q.opt("cursor", self.cursor.as_deref());
        q.opt_num("limit", self.limit);
        q.into_vec()
    }
}
