//! JLPT level progress and level word lists.

use serde::{Deserialize, Serialize};

use super::enums::{JlptLevel, LevelWordsStatus};
use super::query::QueryPairs;

/// Progress through one JLPT level (`GET /levels/progress`, N5..N1 only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct LevelProgress {
    pub level: JlptLevel,
    pub total: i32,
    pub in_library: i32,
    pub known: i32,
    #[serde(default)]
    pub grammar_total: i32,
    #[serde(default)]
    pub grammar_in_library: i32,
    #[serde(default)]
    pub grammar_known: i32,
}

/// A word of a JLPT level list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct LevelWord {
    pub jmdict_id: i64,
    #[serde(default)]
    pub kanji: Option<String>,
    pub kana: String,
    #[serde(default)]
    pub zh: Vec<String>,
    #[serde(default)]
    pub freq_rank: Option<i32>,
    #[serde(default)]
    pub in_library: bool,
}

/// `Paged<LevelWord>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct PagedLevelWord {
    pub items: Vec<LevelWord>,
    #[serde(default)]
    pub next_cursor: Option<String>,
}

/// `GET /levels/{level}/words` query.
#[derive(Debug, Clone, PartialEq, Eq, Default, uniffi::Record)]
pub struct LevelWordsQuery {
    #[uniffi(default)]
    pub status: Option<LevelWordsStatus>,
    #[uniffi(default)]
    pub cursor: Option<String>,
    #[uniffi(default)]
    pub limit: Option<i32>,
}

impl LevelWordsQuery {
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        let mut q = QueryPairs::default();
        q.opt("status", self.status.map(|v| v.as_str()));
        q.opt("cursor", self.cursor.as_deref());
        q.opt_num("limit", self.limit);
        q.into_vec()
    }
}
