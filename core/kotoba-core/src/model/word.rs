//! Words, examples and FSRS cards.

use serde::{Deserialize, Serialize};

use super::common::{NullableString, NullableVerbClass, present};
use super::dict::LookupResult;
use super::enums::{
    CardState, CardType, JlptLevel, MeaningSource, PosCategory, ScheduleStatus, TranslationSource,
    VerbClass, WordSort, WordStatus,
};
use super::query::QueryPairs;
use super::time::{ms, ms_opt};

/// The meaning shown for a word on cards and lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Meaning {
    pub source: MeaningSource,
    /// Short Chinese glosses.
    #[serde(default)]
    pub zh: Vec<String>,
    /// AI gloss queued/generating.
    #[serde(default)]
    pub pending: bool,
}

/// A word in my library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Word {
    pub id: i64,
    pub lemma: String,
    pub reading: String,
    pub pos: PosCategory,
    #[serde(default)]
    pub verb_class: Option<VerbClass>,
    #[serde(default)]
    pub suru: bool,
    #[serde(default)]
    pub jmdict_id: Option<i64>,
    /// Never `New` for a library word.
    pub status: WordStatus,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub custom_meaning: Option<String>,
    #[serde(default)]
    pub mnemonic: Option<String>,
    pub meaning: Meaning,
    #[serde(default)]
    pub level: Option<JlptLevel>,
    #[serde(default)]
    pub level_estimated: bool,
    /// 0..100.
    #[serde(default)]
    pub difficulty_score: Option<f64>,
    /// Accent positions (0 = heiban).
    #[serde(default)]
    pub pitch: Option<Vec<i32>>,
    #[serde(with = "ms")]
    pub created_at: i64,
    #[serde(with = "ms")]
    pub updated_at: i64,
    #[serde(default, with = "ms_opt")]
    pub deleted_at: Option<i64>,
}

/// An example sentence of a word; `start`/`end` locate `surface` in `text` (UTF-16 units).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Example {
    pub id: i64,
    pub word_id: i64,
    pub text: String,
    pub surface: String,
    pub start: u32,
    pub end: u32,
    #[serde(default)]
    pub translation: Option<String>,
    #[serde(default)]
    pub translation_source: Option<TranslationSource>,
    #[serde(default)]
    pub translation_pending: bool,
    #[serde(default)]
    pub source_id: Option<i64>,
    #[serde(with = "ms")]
    pub updated_at: i64,
    #[serde(default, with = "ms_opt")]
    pub deleted_at: Option<i64>,
}

/// FSRS-6 card in the shape of ts-fsrs 6.0.1 (`id` doubles as the ts-fsrs card id).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: i64,
    #[serde(rename = "type")]
    pub card_type: CardType,
    /// Word cards.
    #[serde(default)]
    pub word_id: Option<i64>,
    /// Grammar cards (`grammar_usage`, `grammar_cloze`).
    #[serde(default)]
    pub user_grammar_id: Option<i64>,
    #[serde(with = "ms")]
    pub due_at: i64,
    #[serde(default, with = "ms_opt")]
    pub last_review_at: Option<i64>,
    pub stability: f64,
    pub difficulty: f64,
    pub state: CardState,
    pub schedule_status: ScheduleStatus,
    pub learning_step: i32,
    pub scheduled_days: i32,
    pub reps: i32,
    pub lapses: i32,
    #[serde(default)]
    pub suspended: bool,
    #[serde(with = "ms")]
    pub updated_at: i64,
    #[serde(default, with = "ms_opt")]
    pub deleted_at: Option<i64>,
}

/// `Paged<Word>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct PagedWord {
    pub items: Vec<Word>,
    #[serde(default)]
    pub next_cursor: Option<String>,
}

/// `GET /words/{id}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct WordDetail {
    pub word: Word,
    pub examples: Vec<Example>,
    pub cards: Vec<Card>,
    pub lookup: LookupResult,
}

/// `{ created, updated }` of the mark-known endpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct MarkKnownResult {
    pub created: i32,
    pub updated: i32,
}

// ---------------------------------------------------------------------------------------------
// Requests
// ---------------------------------------------------------------------------------------------

/// An example sentence sent with a word: `start`/`end` locate `surface` in `text` (UTF-16).
/// Also the body of `POST /words/{id}/examples`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct ExampleSentenceInput {
    pub text: String,
    pub surface: String,
    pub start: u32,
    pub end: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub source_id: Option<i64>,
}

/// `POST /words` body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct AddWord {
    pub lemma: String,
    pub reading: String,
    pub pos: PosCategory,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub verb_class: Option<VerbClass>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub suru: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub jmdict_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub sentence: Option<ExampleSentenceInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub tags: Option<Vec<String>>,
    /// Word card types; default = the user's `defaultCardTypes`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub card_types: Option<Vec<CardType>>,
}

/// `PATCH /words/{id}` body. `None` = leave unchanged; nullable fields use `Nullable*` so an
/// explicit `null` (clear) can be sent.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WordPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub reading: Option<String>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub custom_meaning: Option<NullableString>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub mnemonic: Option<NullableString>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub status: Option<WordStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub pos: Option<PosCategory>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub verb_class: Option<NullableVerbClass>,
}

/// `PATCH /examples/{id}` body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ExamplePatch {
    pub translation: String,
}

/// `POST /words/mark-known` and `POST /grammar/mark-known` body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct MarkKnownRequest {
    pub level: JlptLevel,
}

/// `GET /words` query.
#[derive(Debug, Clone, PartialEq, Eq, Default, uniffi::Record)]
pub struct WordsQuery {
    #[uniffi(default)]
    pub pos: Option<PosCategory>,
    #[uniffi(default)]
    pub level: Option<JlptLevel>,
    #[uniffi(default)]
    pub tag: Option<String>,
    #[uniffi(default)]
    pub status: Option<WordStatus>,
    #[uniffi(default)]
    pub source_id: Option<i64>,
    #[uniffi(default)]
    pub q: Option<String>,
    #[uniffi(default)]
    pub sort: Option<WordSort>,
    #[uniffi(default)]
    pub cursor: Option<String>,
    #[uniffi(default)]
    pub limit: Option<i32>,
}

impl WordsQuery {
    /// Query-string pairs (absent / empty values omitted).
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        let mut q = QueryPairs::default();
        q.opt("pos", self.pos.map(|v| v.as_str()));
        q.opt("level", self.level.map(|v| v.as_str()));
        q.opt("tag", self.tag.as_deref());
        q.opt("status", self.status.map(|v| v.as_str()));
        q.opt_num("sourceId", self.source_id);
        q.opt("q", self.q.as_deref());
        q.opt("sort", self.sort.map(|v| v.as_str()));
        q.opt("cursor", self.cursor.as_deref());
        q.opt_num("limit", self.limit);
        q.into_vec()
    }
}
