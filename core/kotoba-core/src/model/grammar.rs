//! Grammar catalog, my grammar library and sentence explanations.

use serde::{Deserialize, Serialize};

use super::common::{NullableString, Span, present};
use super::enums::{AiStatus, CardType, GrammarStatusFilter, JlptLevel, TranslationSource, WordStatus};
use super::query::QueryPairs;
use super::time::{ms, ms_opt};
use super::word::Card;

/// A text in Chinese (local-LLM translation, `None` until done) and the published English.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
pub struct GrammarText {
    #[serde(default)]
    pub zh: Option<String>,
    #[serde(default)]
    pub en: Option<String>,
}

/// A published example sentence of a grammar point; `spans` locate the pattern in `ja`
/// (UTF-16 units, may be empty).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct GrammarSourceExample {
    pub ja: String,
    #[serde(default)]
    pub en: Option<String>,
    #[serde(default)]
    pub spans: Vec<Span>,
}

/// A grammar point of the catalog (hanabira.org, CC BY 4.0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct GrammarPoint {
    pub id: i64,
    pub level: JlptLevel,
    pub pattern: String,
    #[serde(default)]
    pub romaji: Option<String>,
    #[serde(default)]
    pub meaning: GrammarText,
    #[serde(default)]
    pub explanation: GrammarText,
    #[serde(default)]
    pub formation: GrammarText,
    #[serde(default)]
    pub zh_pending: bool,
    #[serde(default)]
    pub examples: Vec<GrammarSourceExample>,
    /// false: never detected in articles (no reliable rule, or too common); still learnable.
    #[serde(default)]
    pub detectable: bool,
    #[serde(with = "ms")]
    pub updated_at: i64,
}

/// A row of the grammar list (`GET /grammar`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct GrammarListItem {
    pub id: i64,
    pub level: JlptLevel,
    pub pattern: String,
    #[serde(default)]
    pub meaning_zh: Option<String>,
    #[serde(default)]
    pub meaning_en: Option<String>,
    #[serde(default)]
    pub detectable: bool,
    pub status: WordStatus,
    #[serde(default)]
    pub user_grammar_id: Option<i64>,
}

/// `Paged<GrammarListItem>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct PagedGrammarListItem {
    pub items: Vec<GrammarListItem>,
    #[serde(default)]
    pub next_cursor: Option<String>,
}

/// A grammar point in my library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct UserGrammar {
    pub id: i64,
    pub grammar_id: i64,
    /// Never `New` for a library entry.
    pub status: WordStatus,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(with = "ms")]
    pub created_at: i64,
    #[serde(with = "ms")]
    pub updated_at: i64,
    #[serde(default, with = "ms_opt")]
    pub deleted_at: Option<i64>,
}

/// One of my example sentences of a grammar point; `spans` are UTF-16 offsets within `text`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct GrammarExample {
    pub id: i64,
    pub user_grammar_id: i64,
    pub text: String,
    #[serde(default)]
    pub spans: Vec<Span>,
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

/// `GET /grammar/{id}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct GrammarDetail {
    pub point: GrammarPoint,
    #[serde(default)]
    pub mine: Option<UserGrammar>,
    #[serde(default)]
    pub examples: Vec<GrammarExample>,
    #[serde(default)]
    pub cards: Vec<Card>,
}

/// A grammar point named by the sentence explanation (catalog ids only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct ExplainedPoint {
    pub grammar_id: i64,
    pub level: JlptLevel,
    pub pattern: String,
    pub note: String,
}

/// `POST /sentences/explain` result; post again to poll while `Pending`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct SentenceExplanation {
    pub status: AiStatus,
    #[serde(default)]
    pub translation: Option<String>,
    #[serde(default)]
    pub points: Vec<ExplainedPoint>,
    #[serde(default)]
    pub error: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Requests
// ---------------------------------------------------------------------------------------------

/// A sentence with the pattern located by `spans` (UTF-16, relative to `text`). Body of
/// `POST /user-grammar/{id}/examples` and the `sentence` of [`AddGrammar`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct GrammarSentenceInput {
    pub text: String,
    pub spans: Vec<Span>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub source_id: Option<i64>,
}

/// `POST /grammar/{id}/add` body.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct AddGrammar {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub sentence: Option<GrammarSentenceInput>,
    /// Grammar card types only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub card_types: Option<Vec<CardType>>,
}

/// `PATCH /user-grammar/{id}` body (`None` = unchanged; `note` may be cleared with `null`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
pub struct UserGrammarPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub status: Option<WordStatus>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub note: Option<NullableString>,
}

/// `POST /sentences/explain` body (≤ 300 UTF-16 units).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ExplainSentenceRequest {
    pub text: String,
}

/// `GET /grammar` query.
#[derive(Debug, Clone, PartialEq, Eq, Default, uniffi::Record)]
pub struct GrammarQuery {
    /// N5..N1.
    #[uniffi(default)]
    pub level: Option<JlptLevel>,
    #[uniffi(default)]
    pub status: Option<GrammarStatusFilter>,
    #[uniffi(default)]
    pub q: Option<String>,
    #[uniffi(default)]
    pub cursor: Option<String>,
    #[uniffi(default)]
    pub limit: Option<i32>,
}

impl GrammarQuery {
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        let mut q = QueryPairs::default();
        q.opt("level", self.level.map(|v| v.as_str()));
        q.opt("status", self.status.map(|v| v.as_str()));
        q.opt("q", self.q.as_deref());
        q.opt("cursor", self.cursor.as_deref());
        q.opt_num("limit", self.limit);
        q.into_vec()
    }
}
