//! Dictionary lookup types.

use serde::{Deserialize, Serialize};

use super::enums::JlptLevel;
use super::query::QueryPairs;
use super::time::ms;

/// One JMdict sense; `zh` from Tomoshi (simplified Chinese).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct DictSense {
    #[serde(default)]
    pub pos: Vec<String>,
    #[serde(default)]
    pub en: Vec<String>,
    #[serde(default)]
    pub zh: Vec<String>,
}

/// Human-written Chinese glosses from Wiktionary for one part of speech.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct WiktionaryZh {
    pub pos: String,
    #[serde(default)]
    pub glosses: Vec<String>,
}

/// A JMdict entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct DictEntry {
    pub jmdict_id: i64,
    #[serde(default)]
    pub kanji: Vec<String>,
    #[serde(default)]
    pub kana: Vec<String>,
    #[serde(default)]
    pub common: bool,
    #[serde(default)]
    pub senses: Vec<DictSense>,
    #[serde(default)]
    pub wiktionary_zh: Vec<WiktionaryZh>,
    #[serde(default)]
    pub pitch: Option<Vec<i32>>,
    #[serde(default)]
    pub level: Option<JlptLevel>,
    #[serde(default)]
    pub level_estimated: bool,
    #[serde(default)]
    pub difficulty_score: Option<f64>,
}

/// KANJIDIC information for one kanji.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct KanjiInfo {
    pub literal: String,
    #[serde(default)]
    pub on: Vec<String>,
    #[serde(default)]
    pub kun: Vec<String>,
    #[serde(default)]
    pub meanings: Vec<String>,
    #[serde(default)]
    pub grade: Option<i32>,
    #[serde(default)]
    pub strokes: Option<i32>,
    #[serde(default)]
    pub freq: Option<i32>,
    #[serde(default)]
    pub jlpt_old: Option<i32>,
    #[serde(default)]
    pub radicals: Vec<String>,
}

/// A Tatoeba example pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TatoebaExample {
    pub ja: String,
    pub zh: String,
}

/// An AI-generated Chinese gloss.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct AiGloss {
    #[serde(default)]
    pub zh: Vec<String>,
    #[serde(with = "ms")]
    pub created_at: i64,
}

/// `GET /dict/lookup` result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct LookupResult {
    /// Best match first.
    #[serde(default)]
    pub entries: Vec<DictEntry>,
    #[serde(default)]
    pub ai_gloss: Option<AiGloss>,
    /// The server queued an AI gloss; re-request every 3 s until false.
    #[serde(default)]
    pub ai_gloss_pending: bool,
    /// Each kanji of the lemma, in order.
    #[serde(default)]
    pub kanji: Vec<KanjiInfo>,
    /// Up to 5.
    #[serde(default)]
    pub examples: Vec<TatoebaExample>,
}

/// `GET /dict/lookup` query.
#[derive(Debug, Clone, PartialEq, Eq, Default, uniffi::Record)]
pub struct LookupQuery {
    pub lemma: String,
    #[uniffi(default)]
    pub reading: Option<String>,
    /// Forces AI gloss generation (proper nouns).
    #[uniffi(default = false)]
    pub generate: bool,
}

impl LookupQuery {
    /// Query-string pairs; `generate=true` only when set, like the Expo client.
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        let mut q = QueryPairs::default();
        q.req("lemma", &self.lemma);
        q.opt("reading", self.reading.as_deref());
        q.opt("generate", self.generate.then_some("true"));
        q.into_vec()
    }
}

/// `GET /dict/search` query (prefix search for manual add; returns `Vec<DictEntry>`).
#[derive(Debug, Clone, PartialEq, Eq, Default, uniffi::Record)]
pub struct DictSearchQuery {
    pub q: String,
    #[uniffi(default)]
    pub limit: Option<i32>,
}

impl DictSearchQuery {
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        let mut q = QueryPairs::default();
        q.req("q", &self.q);
        q.opt_num("limit", self.limit);
        q.into_vec()
    }
}
