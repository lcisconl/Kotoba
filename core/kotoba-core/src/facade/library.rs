//! Library tab, word detail, grammar detail, levels and stats (Expo `app/(tabs)/library.tsx`,
//! `app/word/[id].tsx`, `app/grammar/[id].tsx`, `app/levels/*`, `app/stats.tsx`,
//! `features/words/actions.ts`, `features/grammar/actions.ts`, `features/grammar/GrammarLibrary.tsx`).

use crate::error::CoreError;
use crate::model::{
    AddGrammar, AddWord, DailyStat, DictEntry, DictSearchQuery, Example, ExamplePatch, ExampleSentenceInput,
    GrammarExample, GrammarQuery, GrammarSentenceInput, JlptLevel, LevelProgress, LevelWord, LevelWordsQuery,
    LookupQuery, LookupResult, MarkKnownResult, PagedGrammarListItem, PagedLevelWord, PosCategory, Stats, StatsQuery,
    UserGrammar, UserGrammarPatch, VerbClass, Word, WordPatch, WordStatus, WordsQuery,
};
use crate::model::Card;
use crate::store::{LocalWordFilter, TagCount, WordStatusCounts};
use crate::text::{byte_to_utf16, utf16_len};

use super::KotobaCore;

/// Words shown offline (Expo: local list with limit 500).
const OFFLINE_WORD_LIMIT: u32 = 500;

/// A page of the word list.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct WordListPage {
    pub items: Vec<Word>,
    /// Cursor of the next page (`None` = last page; always `None` offline).
    pub next_cursor: Option<String>,
    /// The server was unreachable: `items` come from this device's copy.
    pub offline: bool,
}

/// The word detail screen.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct WordDetailView {
    pub word: Word,
    /// Oldest first.
    pub examples: Vec<Example>,
    pub cards: Vec<Card>,
    /// Dictionary data (`None` offline).
    pub lookup: Option<LookupResult>,
    /// Offline copy: editing is disabled.
    pub read_only: bool,
    /// A meaning, AI gloss or translation is still being generated: reload every
    /// `poll_intervals().word_detail_ms`.
    pub pending: bool,
}

/// The stats screen.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct StatsView {
    pub stats: Stats,
    /// Days in a row with reviews up to today (today may still be empty).
    pub streak: i32,
    /// The server was unreachable: computed from this device's review history.
    pub offline: bool,
}

/// Part of speech of a dictionary entry, mapped to the app's categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct PosInfo {
    pub pos: PosCategory,
    pub verb_class: Option<VerbClass>,
    pub suru: bool,
}

/// Maps JMdict part-of-speech tags to the app's categories (Expo `posFromJmdict`).
#[uniffi::export]
pub fn pos_from_jmdict(tags: Vec<String>) -> PosInfo {
    let has = |t: &str| tags.iter().any(|x| x == t);
    let any = |f: &dyn Fn(&str) -> bool| tags.iter().any(|x| f(x));
    let info = |pos, verb_class, suru| PosInfo { pos, verb_class, suru };
    let suru = has("vs");
    if has("vk") {
        return info(PosCategory::Verb, Some(VerbClass::Kuru), false);
    }
    if any(&|t| t == "vs-i" || t == "vs-s" || t == "vz") {
        return info(PosCategory::Verb, Some(VerbClass::Suru), false);
    }
    if any(&|t| t == "v1" || t == "v1-s") {
        return info(PosCategory::Verb, Some(VerbClass::Ichidan), false);
    }
    if any(&|t| t.starts_with("v5")) {
        return info(PosCategory::Verb, Some(VerbClass::Godan), false);
    }
    if any(&|t| t == "adj-i" || t == "adj-ix") {
        return info(PosCategory::IAdj, None, false);
    }
    if has("adj-na") {
        return info(PosCategory::NaAdj, None, false);
    }
    if any(&|t| matches!(t, "n" | "n-adv" | "n-t" | "pn" | "n-pr")) {
        return info(PosCategory::Noun, None, suru);
    }
    if any(&|t| t == "adv" || t == "adv-to") {
        return info(PosCategory::Adverb, None, false);
    }
    info(PosCategory::Other, None, suru)
}

/// POS of a dictionary entry: the first sense that maps to something other than `Other`
/// (Expo `posFromEntry`).
#[uniffi::export]
pub fn pos_from_entry(entry: &DictEntry) -> PosInfo {
    for sense in &entry.senses {
        let info = pos_from_jmdict(sense.pos.clone());
        if info.pos != PosCategory::Other {
            return info;
        }
    }
    pos_from_jmdict(entry.senses.first().map(|s| s.pos.clone()).unwrap_or_default())
}

/// Days in a row with reviews, counted back from the last day; an empty last day (today not
/// started yet) does not break the streak (Expo `streak`).
#[uniffi::export]
pub fn review_streak(daily: Vec<DailyStat>) -> i32 {
    let mut n = 0;
    for (i, d) in daily.iter().enumerate().rev() {
        if d.reviews > 0 {
            n += 1;
        } else if i == daily.len() - 1 {
            continue;
        } else {
            break;
        }
    }
    n
}

/// UTF-16 `(start, end, surface)` of the word in a Tatoeba sentence: the lemma, else the reading,
/// else an empty surface at 0 (Expo `addTatoebaExample`).
pub(crate) fn locate_word(text: &str, lemma: &str, reading: &str) -> (u32, u32, String) {
    for needle in [lemma, reading] {
        if needle.is_empty() {
            continue;
        }
        if let Some(byte) = text.find(needle)
            && let Some(start) = byte_to_utf16(text, byte)
        {
            let start = start as u32;
            return (start, start + utf16_len(needle) as u32, needle.to_string());
        }
    }
    (0, 0, String::new())
}

fn is_network(e: &CoreError) -> bool {
    matches!(e, CoreError::Network { .. })
}

fn detail_pending(word: &Word, examples: &[Example], lookup: Option<&LookupResult>) -> bool {
    word.meaning.pending || lookup.is_some_and(|l| l.ai_gloss_pending) || examples.iter().any(|e| e.translation_pending)
}

#[uniffi::export(async_runtime = "tokio")]
impl KotobaCore {
    // ---- library tab ---------------------------------------------------------------------------

    /// My words (server paging); offline, the first 500 matches from this device.
    ///
    /// The local fallback only answers a first page (`cursor == None`): a page-2+ request that
    /// fails returns the network error, so the UI never appends local rows to server pages (the
    /// Expo screen replaces the whole list with the local query instead of merging).
    pub async fn list_words(&self, query: WordsQuery) -> Result<WordListPage, CoreError> {
        match self.api.list_words(&query).await {
            Ok(page) => Ok(WordListPage { items: page.items, next_cursor: page.next_cursor, offline: false }),
            Err(e) if is_network(&e) && query.cursor.is_none() => {
                let filter = LocalWordFilter {
                    pos: query.pos,
                    level: query.level,
                    tag: query.tag,
                    status: query.status,
                    source_id: query.source_id,
                    q: query.q,
                    sort: query.sort,
                    limit: Some(OFFLINE_WORD_LIMIT),
                    offset: None,
                };
                Ok(WordListPage { items: self.store.list_words(filter).await?, next_cursor: None, offline: true })
            }
            Err(e) => Err(e),
        }
    }

    /// Tags of my words with counts (from this device's copy).
    pub async fn list_tags(&self) -> Result<Vec<TagCount>, CoreError> {
        self.store.list_tags().await
    }

    /// Number of my words per status (from this device's copy).
    pub async fn word_status_counts(&self) -> Result<WordStatusCounts, CoreError> {
        self.store.count_words_by_status().await
    }

    /// Japanese–Chinese dictionary search (library "add word" search).
    pub async fn search_dict(&self, q: String, limit: Option<i32>) -> Result<Vec<DictEntry>, CoreError> {
        self.api.search_dict(&DictSearchQuery { q, limit }).await
    }

    /// Adds a dictionary entry as a word (search results).
    pub async fn add_dict_word(&self, entry: DictEntry, status: WordStatus) -> Result<Word, CoreError> {
        let info = pos_from_entry(&entry);
        let reading = entry.kana.first().cloned().unwrap_or_default();
        let lemma = entry.kanji.first().cloned().unwrap_or_else(|| reading.clone());
        let body = AddWord {
            lemma,
            reading,
            pos: info.pos,
            verb_class: info.verb_class,
            suru: Some(info.suru),
            jmdict_id: Some(entry.jmdict_id),
            sentence: None,
            tags: None,
            card_types: None,
        };
        self.add_word_with_status(body, status).await
    }

    /// Adds a word from an explicit body.
    pub async fn add_word(&self, body: AddWord) -> Result<Word, CoreError> {
        self.add_word_with_status(body, WordStatus::Learning).await
    }

    // ---- word detail ---------------------------------------------------------------------------

    /// The word detail screen: server data, or this device's copy (read-only) when offline.
    pub async fn word_detail(&self, id: i64) -> Result<WordDetailView, CoreError> {
        match self.api.get_word(id).await {
            Ok(d) => {
                let _ = self.store.upsert_words(vec![d.word.clone()]).await;
                Ok(WordDetailView {
                    pending: detail_pending(&d.word, &d.examples, Some(&d.lookup)),
                    word: d.word,
                    examples: d.examples,
                    cards: d.cards,
                    lookup: Some(d.lookup),
                    read_only: false,
                })
            }
            Err(e) if is_network(&e) => match self.store.get_word_detail(id).await? {
                Some(local) => Ok(WordDetailView {
                    pending: false,
                    word: local.word,
                    examples: local.examples,
                    cards: local.cards,
                    lookup: None,
                    read_only: true,
                }),
                None => Err(e),
            },
            Err(e) => Err(e),
        }
    }

    /// Edits a word (reading, meaning, mnemonic, status, tags, POS). Status changes sync.
    pub async fn update_word(&self, id: i64, patch: WordPatch) -> Result<Word, CoreError> {
        let status_changed = patch.status.is_some();
        let word = self.api.update_word(id, &patch).await?;
        let _ = self.store.upsert_words(vec![word.clone()]).await;
        self.library_changed(status_changed);
        Ok(word)
    }

    /// Deletes a word with its examples and cards.
    pub async fn delete_word(&self, id: i64) -> Result<(), CoreError> {
        self.api.delete_word(id).await?;
        let _ = self.store.remove_word(id).await;
        self.library_changed(false);
        Ok(())
    }

    /// Adds my own example sentence (offsets are UTF-16 code units within `text`).
    pub async fn add_example(&self, word_id: i64, input: ExampleSentenceInput) -> Result<Example, CoreError> {
        let ex = self.api.add_example(word_id, &input).await?;
        let _ = self.store.upsert_examples(vec![ex.clone()]).await;
        Ok(ex)
    }

    /// Adds a Tatoeba sentence of the dictionary section as an example, locating the word in it
    /// and keeping the Chinese translation when there is one.
    pub async fn add_tatoeba_example(&self, word_id: i64, ja: String, zh: Option<String>) -> Result<Example, CoreError> {
        let word = match self.store.get_word(word_id).await? {
            Some(w) => w,
            None => self.api.get_word(word_id).await?.word,
        };
        let (start, end, surface) = locate_word(&ja, &word.lemma, &word.reading);
        let mut ex =
            self.api.add_example(word_id, &ExampleSentenceInput { text: ja, surface, start, end, source_id: None }).await?;
        if let Some(zh) = zh.filter(|z| !z.trim().is_empty()) {
            ex = self.api.update_example(ex.id, &ExamplePatch { translation: zh }).await?;
        }
        let _ = self.store.upsert_examples(vec![ex.clone()]).await;
        Ok(ex)
    }

    /// Sets an example's translation by hand.
    pub async fn update_example(&self, id: i64, translation: String) -> Result<Example, CoreError> {
        let ex = self.api.update_example(id, &ExamplePatch { translation }).await?;
        let _ = self.store.upsert_examples(vec![ex.clone()]).await;
        Ok(ex)
    }

    /// Asks the AI to translate an example again.
    pub async fn retranslate_example(&self, id: i64) -> Result<Example, CoreError> {
        let ex = self.api.retranslate_example(id).await?;
        let _ = self.store.upsert_examples(vec![ex.clone()]).await;
        Ok(ex)
    }

    pub async fn delete_example(&self, id: i64) -> Result<(), CoreError> {
        self.api.delete_example(id).await?;
        let _ = self.store.remove_example(id).await;
        Ok(())
    }

    // ---- grammar -------------------------------------------------------------------------------

    /// The grammar catalog / my grammar (library tab, grammar levels).
    pub async fn list_grammar(&self, query: GrammarQuery) -> Result<PagedGrammarListItem, CoreError> {
        self.api.list_grammar(&query).await
    }

    /// Adds a grammar point to my library (grammar detail "加入学习").
    pub async fn add_grammar(&self, grammar_id: i64, body: AddGrammar) -> Result<UserGrammar, CoreError> {
        self.add_grammar_with_status(grammar_id, body, WordStatus::Learning).await
    }

    /// Edits my grammar row (status, note). Status changes sync.
    pub async fn update_user_grammar(&self, id: i64, patch: UserGrammarPatch) -> Result<UserGrammar, CoreError> {
        let status_changed = patch.status.is_some();
        let row = self.api.update_user_grammar(id, &patch).await?;
        let _ = self.store.upsert_user_grammar(vec![row.clone()]).await;
        self.library_changed(status_changed);
        Ok(row)
    }

    /// Removes a grammar point from my library (its cards and my sentences too).
    pub async fn remove_user_grammar(&self, id: i64) -> Result<(), CoreError> {
        self.api.delete_user_grammar(id).await?;
        let _ = self.store.remove_user_grammar(id).await;
        self.library_changed(true);
        Ok(())
    }

    /// Adds my own sentence to a library grammar row (`spans` in UTF-16 units of `text`).
    pub async fn add_grammar_example(
        &self,
        user_grammar_id: i64,
        input: GrammarSentenceInput,
    ) -> Result<GrammarExample, CoreError> {
        let ex = self.api.add_grammar_example(user_grammar_id, &input).await?;
        let _ = self.store.upsert_grammar_examples(vec![ex.clone()]).await;
        Ok(ex)
    }

    pub async fn delete_grammar_example(&self, id: i64) -> Result<(), CoreError> {
        self.api.delete_grammar_example(id).await?;
        self.sync_in_background();
        Ok(())
    }

    /// Marks every grammar point of a level known.
    pub async fn mark_grammar_level_known(&self, level: JlptLevel) -> Result<MarkKnownResult, CoreError> {
        let r = self.api.mark_grammar_level_known(level).await?;
        self.library_changed(true);
        Ok(r)
    }

    // ---- levels --------------------------------------------------------------------------------

    /// Known / learning share of each JLPT level.
    pub async fn level_progress(&self) -> Result<Vec<LevelProgress>, CoreError> {
        self.api.level_progress().await
    }

    /// Words of a level with my status.
    pub async fn level_words(&self, level: JlptLevel, query: LevelWordsQuery) -> Result<PagedLevelWord, CoreError> {
        self.api.level_words(level, &query).await
    }

    /// Marks every word of a level known.
    pub async fn mark_level_known(&self, level: JlptLevel) -> Result<MarkKnownResult, CoreError> {
        let r = self.api.mark_level_known(level).await?;
        self.library_changed(true);
        Ok(r)
    }

    /// Adds a word of a level list (looks up its dictionary entry for the part of speech).
    pub async fn add_level_word(&self, word: LevelWord) -> Result<Word, CoreError> {
        let lemma = word.kanji.clone().filter(|k| !k.is_empty()).unwrap_or_else(|| word.kana.clone());
        let lookup = self.api.lookup(&LookupQuery { lemma: lemma.clone(), reading: Some(word.kana.clone()), generate: false }).await?;
        let entry = lookup.entries.iter().find(|e| e.jmdict_id == word.jmdict_id).or(lookup.entries.first());
        let info = entry.map(pos_from_entry).unwrap_or(PosInfo { pos: PosCategory::Other, verb_class: None, suru: false });
        let body = AddWord {
            lemma,
            reading: word.kana,
            pos: info.pos,
            verb_class: info.verb_class,
            suru: Some(info.suru),
            jmdict_id: Some(word.jmdict_id),
            sentence: None,
            tags: None,
            card_types: None,
        };
        self.add_word_with_status(body, WordStatus::Learning).await
    }

    // ---- stats ---------------------------------------------------------------------------------

    /// Review statistics of the last `days` days (server; this device's history offline).
    pub async fn stats(&self, days: u32) -> Result<StatsView, CoreError> {
        let days = days.clamp(1, crate::store::MAX_STATS_DAYS);
        let (stats, offline) = match self.api.stats(&StatsQuery { days: Some(days as i32) }).await {
            Ok(s) => (s, false),
            Err(e) if is_network(&e) => (self.store.local_stats(days, self.now(), self.tz()).await?, true),
            Err(e) => return Err(e),
        };
        Ok(StatsView { streak: review_streak(stats.daily.clone()), stats, offline })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn jmdict_pos_mapping() {
        assert_eq!(pos_from_jmdict(tags(&["v5r", "vt"])).verb_class, Some(VerbClass::Godan));
        assert_eq!(pos_from_jmdict(tags(&["v1", "vt"])).verb_class, Some(VerbClass::Ichidan));
        assert_eq!(pos_from_jmdict(tags(&["vk"])).verb_class, Some(VerbClass::Kuru));
        assert_eq!(pos_from_jmdict(tags(&["vs-i"])).verb_class, Some(VerbClass::Suru));
        assert_eq!(pos_from_jmdict(tags(&["n", "vs"])), PosInfo { pos: PosCategory::Noun, verb_class: None, suru: true });
        assert_eq!(pos_from_jmdict(tags(&["adj-i"])).pos, PosCategory::IAdj);
        assert_eq!(pos_from_jmdict(tags(&["adj-na", "n"])).pos, PosCategory::NaAdj);
        assert_eq!(pos_from_jmdict(tags(&["adv-to"])).pos, PosCategory::Adverb);
        assert_eq!(pos_from_jmdict(tags(&["exp", "vs"])), PosInfo { pos: PosCategory::Other, verb_class: None, suru: true });
    }

    #[test]
    fn streak_skips_an_empty_today() {
        let day = |reviews| DailyStat { date: String::new(), reviews, again: 0, new_cards: 0 };
        assert_eq!(review_streak(vec![day(1), day(0), day(2), day(3), day(0)]), 2);
        assert_eq!(review_streak(vec![day(1), day(1), day(1)]), 3);
        assert_eq!(review_streak(vec![day(1), day(0), day(0)]), 0);
        assert_eq!(review_streak(vec![]), 0);
    }

    #[test]
    fn tatoeba_offsets_are_utf16() {
        assert_eq!(locate_word("𠮷野家で食べる。", "食べる", "たべる"), (5, 8, "食べる".into()));
        assert_eq!(locate_word("たべるよ", "食べる", "たべる"), (0, 3, "たべる".into()));
        assert_eq!(locate_word("何もない", "食べる", "たべる"), (0, 0, String::new()));
    }
}
