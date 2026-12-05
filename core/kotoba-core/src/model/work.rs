//! Imported works: long texts (novels, game scripts) split by the server into chapters and parts
//! of a readable size; every part is an ordinary source (docs/api.md "Works").

use serde::{Deserialize, Serialize};

use super::analysis::ArticleDifficulty;
use super::time::ms;

/// A work in the works list (`GET /works`) and the head of [`WorkDetail`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WorkSummary {
    pub id: i64,
    pub title: String,
    /// Unix ms.
    #[serde(with = "ms")]
    pub created_at: i64,
    pub char_count: i32,
    pub part_count: i32,
    /// Parts analysed so far (the rest are queued on the server).
    pub ready_count: i32,
    pub chapter_count: i32,
    /// The part opened last.
    #[serde(default)]
    pub last_source_id: Option<i64>,
    /// 0-based index of `last_source_id`.
    #[serde(default)]
    pub last_index: Option<i32>,
    /// Combined over the analysed parts.
    #[serde(default)]
    pub difficulty: Option<ArticleDifficulty>,
}

/// One part of a work: a whole chapter or a piece of a long one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WorkPart {
    pub source_id: i64,
    /// 0-based reading order.
    pub index: i32,
    #[serde(default)]
    pub chapter: Option<String>,
    /// "第1章 (2/7)", or the chapter when it was not cut.
    pub title: String,
    pub char_count: i32,
    pub ready: bool,
    #[serde(default)]
    pub difficulty: Option<ArticleDifficulty>,
}

/// `GET /works/{id}`, `POST /works`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct WorkDetail {
    pub work: WorkSummary,
    pub parts: Vec<WorkPart>,
}

/// `Paged<WorkSummary>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct PagedWorkSummary {
    pub items: Vec<WorkSummary>,
    #[serde(default)]
    pub next_cursor: Option<String>,
}

/// `Analysis.work`: where a part sits in its work (present for parts only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct WorkPosition {
    /// Work id.
    pub id: i64,
    /// Work title.
    pub title: String,
    #[serde(default)]
    pub chapter: Option<String>,
    /// 0-based index of this part.
    pub index: i32,
    /// Number of parts.
    pub count: i32,
    #[serde(default)]
    pub prev_source_id: Option<i64>,
    #[serde(default)]
    pub next_source_id: Option<i64>,
}

/// `POST /works` JSON body (pasted text instead of a file).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateWorkRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub text: String,
}
