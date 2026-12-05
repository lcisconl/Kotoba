//! Due cards, sync and review statistics.

use serde::{Deserialize, Serialize};

use super::enums::{CardKind, CardType, JlptLevel, PosCategory, ReviewRating};
use super::grammar::{GrammarExample, GrammarPoint, UserGrammar};
use super::query::QueryPairs;
use super::time::{ms, ms_opt};
use super::user::UserSettings;
use super::word::{Card, Example, Word};

/// `GET /reviews/due` response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct DueResponse {
    #[serde(default)]
    pub cards: Vec<Card>,
    #[serde(default)]
    pub words: Vec<Word>,
    #[serde(default)]
    pub examples: Vec<Example>,
    #[serde(default)]
    pub due_count: i32,
    #[serde(default)]
    pub new_count: i32,
    #[serde(default)]
    pub user_grammar: Vec<UserGrammar>,
    #[serde(default)]
    pub grammar_points: Vec<GrammarPoint>,
    #[serde(default)]
    pub grammar_examples: Vec<GrammarExample>,
}

/// One queued review pushed by `/sync`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SyncReview {
    /// UUID (lowercase, hyphenated); makes the push idempotent.
    pub client_id: String,
    pub card_id: i64,
    pub rating: ReviewRating,
    /// Unix ms.
    #[serde(with = "ms")]
    pub reviewed_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub duration_ms: Option<i32>,
}

/// `POST /sync` body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SyncRequest {
    pub device_id: String,
    /// `server_time` of the previous sync; `None` (sent as `null`) = full download.
    #[serde(default, with = "ms_opt")]
    pub since: Option<i64>,
    #[serde(default)]
    pub reviews: Vec<SyncReview>,
}

/// `POST /sync` response: everything changed since `since` (soft-deleted rows included).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SyncResponse {
    /// Unix ms; send back as the next `since`.
    #[serde(with = "ms")]
    pub server_time: i64,
    /// `client_id`s stored (duplicates are accepted idempotently).
    #[serde(default)]
    pub accepted: Vec<String>,
    #[serde(default)]
    pub words: Vec<Word>,
    #[serde(default)]
    pub examples: Vec<Example>,
    #[serde(default)]
    pub cards: Vec<Card>,
    pub settings: UserSettings,
    #[serde(default)]
    pub user_grammar: Vec<UserGrammar>,
    #[serde(default)]
    pub grammar_examples: Vec<GrammarExample>,
    /// Catalog entries of my library: new to the device or changed (e.g. Chinese ready).
    #[serde(default)]
    pub grammar_points: Vec<GrammarPoint>,
}

/// Reviews of one day (`date` = `YYYY-MM-DD` in the user's day).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct DailyStat {
    pub date: String,
    pub reviews: i32,
    pub again: i32,
    pub new_cards: i32,
}

/// `GET /reviews/stats` response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    #[serde(default)]
    pub daily: Vec<DailyStat>,
    /// Share of reviews with rating > 1 among Review-state cards.
    #[serde(default)]
    pub retention: f64,
    #[serde(default)]
    pub total_words: i32,
    #[serde(default)]
    pub learning: i32,
    #[serde(default)]
    pub known: i32,
}

/// `GET /reviews/due` query. `pos`/`tag` imply word cards only.
#[derive(Debug, Clone, PartialEq, Eq, Default, uniffi::Record)]
pub struct DueQuery {
    #[uniffi(default)]
    pub limit: Option<i32>,
    #[uniffi(default)]
    pub kind: Option<CardKind>,
    #[uniffi(default)]
    pub pos: Option<PosCategory>,
    #[uniffi(default)]
    pub level: Option<JlptLevel>,
    #[uniffi(default)]
    pub tag: Option<String>,
    #[uniffi(default)]
    pub source_id: Option<i64>,
    /// Comma-joined on the wire.
    #[uniffi(default)]
    pub types: Option<Vec<CardType>>,
}

impl DueQuery {
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        let mut q = QueryPairs::default();
        q.opt_num("limit", self.limit);
        q.opt("kind", self.kind.map(|v| v.as_str()));
        q.opt("pos", self.pos.map(|v| v.as_str()));
        q.opt("level", self.level.map(|v| v.as_str()));
        q.opt("tag", self.tag.as_deref());
        q.opt_num("sourceId", self.source_id);
        q.opt_list("types", self.types.as_ref().map(|t| t.iter().map(|c| c.as_str())));
        q.into_vec()
    }
}

/// `GET /reviews/stats` query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, uniffi::Record)]
pub struct StatsQuery {
    /// Server default 30.
    #[uniffi(default)]
    pub days: Option<i32>,
}

impl StatsQuery {
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        let mut q = QueryPairs::default();
        q.opt_num("days", self.days);
        q.into_vec()
    }
}
