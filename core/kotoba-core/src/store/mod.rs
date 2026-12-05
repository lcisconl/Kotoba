//! Local SQLite store (rusqlite, bundled): words, examples, cards, grammar, pending reviews,
//! review history, sync state and device prefs.
//!
//! Port of the Expo client's offline store (`src/db/*`, sqliteStore.ts is the reference; the
//! semantics match memoryStore.ts too).
//!
//! - [`StoreConn`] owns the `rusqlite::Connection` and offers every operation synchronously.
//!   Every write runs in one transaction.
//! - [`Store`] is the `Send + Sync`, cheaply clonable handle the rest of the core uses: a
//!   `Mutex<StoreConn>` driven through `tokio::task::spawn_blocking` (inline when no Tokio
//!   runtime is running). Its async methods mirror the `StoreConn` ones; [`Store::call`] runs
//!   several operations under one lock.
//! - Server rows are cached as their JSON (`data` column) plus filter/sort columns; rows with
//!   `deleted_at` are removed (with their dependants) instead of stored.
//! - Cards with queued reviews keep their local scheduling when a sync response contains them.
//!
//! ```ignore
//! let store = Store::open_in_dir(&config.data_dir)?;
//! let due = store.query_cards(CardQuery::due(CardFilter::default(), now_ms, Some(100))).await?;
//! ```

mod day;
mod query;
mod schema;
mod types;
mod write;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use chrono_tz::Tz;
use rusqlite::{Connection, OptionalExtension, Transaction, params, params_from_iter};

use crate::error::CoreError;
use crate::model::{
    Card, Example, GrammarExample, GrammarPoint, ReviewRating, Stats, UserGrammar, Word,
};

pub use day::{
    MAX_STATS_DAYS, build_local_stats, end_of_local_day, local_date, local_date_key,
    parse_time_zone, start_of_date, start_of_local_day, stats_range_start,
};
pub use query::DEFAULT_WORD_STATUSES;
pub use schema::SCHEMA_VERSION;
pub use types::*;

use write::{CHUNK, Cached, KvTable, dedup, exec_chunked, placeholders};

/// File name of the database inside the app data directory.
pub const DB_FILE_NAME: &str = "kotoba.db";

/// Sync state keys (same spelling as the Expo client's `SYNC_STATE_KEYS`).
pub mod keys {
    /// `serverTime` of the last applied sync response (Unix ms as decimal text).
    pub const SINCE: &str = "since";
    /// When the last sync finished on this device (ISO-8601 UTC).
    pub const LAST_SYNC_AT: &str = "lastSyncAt";
}

fn storage(e: rusqlite::Error) -> CoreError {
    CoreError::Storage { reason: e.to_string() }
}

fn to_i32(n: i64) -> i32 {
    i32::try_from(n).unwrap_or(if n < 0 { i32::MIN } else { i32::MAX })
}

// =============================================================================================
// StoreConn: synchronous API
// =============================================================================================

/// The open, migrated database with every store operation (synchronous). Use it through
/// [`Store`] from async code.
pub struct StoreConn {
    conn: Connection,
}

impl std::fmt::Debug for StoreConn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoreConn").field("path", &self.conn.path()).finish()
    }
}

impl StoreConn {
    /// Opens (creating if needed) the database file and migrates it.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, CoreError> {
        let path = path.as_ref();
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| CoreError::Storage {
                reason: format!("cannot create {}: {e}", dir.display()),
            })?;
        }
        Self::init(Connection::open(path).map_err(storage)?)
    }

    /// A private in-memory database (tests, previews).
    pub fn open_in_memory() -> Result<Self, CoreError> {
        Self::init(Connection::open_in_memory().map_err(storage)?)
    }

    fn init(mut conn: Connection) -> Result<Self, CoreError> {
        schema::configure(&conn).map_err(storage)?;
        schema::migrate(&mut conn).map_err(|e| match e {
            schema::MigrateError::TooNew(v) => CoreError::Storage {
                reason: format!(
                    "local database schema v{v} is newer than this app (v{SCHEMA_VERSION})"
                ),
            },
            schema::MigrateError::Sql(e) => storage(e),
        })?;
        Ok(StoreConn { conn })
    }

    /// Runs `f` on the connection (reads).
    fn read<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T, CoreError> {
        f(&self.conn).map_err(storage)
    }

    /// Runs `f` in a transaction, committing when it succeeds (rolled back on error).
    fn write<T>(
        &mut self,
        f: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T>,
    ) -> Result<T, CoreError> {
        let tx = self.conn.transaction().map_err(storage)?;
        let value = f(&tx).map_err(storage)?;
        tx.commit().map_err(storage)?;
        Ok(value)
    }

    /// `SELECT <cols> FROM <table> WHERE <key> IN (ids) <order>` in chunks.
    fn by_ids<T: Cached>(
        conn: &Connection,
        table: &str,
        key: &str,
        ids: &[i64],
        order: &str,
    ) -> rusqlite::Result<Vec<T>> {
        let mut out = Vec::new();
        for chunk in dedup(ids).chunks(CHUNK) {
            let sql = format!(
                "SELECT {} FROM {table} WHERE {key} IN ({}) {order}",
                T::COLS,
                placeholders(chunk.len())
            );
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map(params_from_iter(chunk.iter()), T::from_row)?;
            for row in rows {
                out.push(row?);
            }
        }
        Ok(out)
    }

    /// `SELECT <cols> FROM <table> WHERE <filter>`.
    fn rows_where<T: Cached>(
        conn: &Connection,
        table: &str,
        filter: &str,
        params: impl rusqlite::Params,
    ) -> rusqlite::Result<Vec<T>> {
        let mut stmt =
            conn.prepare_cached(&format!("SELECT {} FROM {table} WHERE {filter}", T::COLS))?;
        let rows = stmt.query_map(params, T::from_row)?;
        rows.collect()
    }

    /// The first row of `SELECT <cols> FROM <table> WHERE <filter>` bound to `value`.
    fn row_where<T: Cached>(
        conn: &Connection,
        table: &str,
        filter: &str,
        value: i64,
    ) -> rusqlite::Result<Option<T>> {
        conn.query_row(
            &format!("SELECT {} FROM {table} WHERE {filter}", T::COLS),
            [value],
            T::from_row,
        )
        .optional()
    }

    // ---- words --------------------------------------------------------------------------------

    /// Upserts words (soft-deleted ones are removed with their tags, cards and examples).
    pub fn upsert_words(&mut self, words: &[Word]) -> Result<(), CoreError> {
        if words.is_empty() {
            return Ok(());
        }
        self.write(|tx| write::write_words(tx, words))
    }

    pub fn get_word(&self, id: i64) -> Result<Option<Word>, CoreError> {
        self.read(|c| Self::row_where(c, "words", "id = ?1", id))
    }

    /// Words by id (missing ids are absent from the map).
    pub fn get_words_by_ids(&self, ids: &[i64]) -> Result<HashMap<i64, Word>, CoreError> {
        let words: Vec<Word> = self.read(|c| Self::by_ids(c, "words", "id", ids, ""))?;
        Ok(words.into_iter().map(|w| (w.id, w)).collect())
    }

    /// The offline word list (filters, sort, pagination of [`LocalWordFilter`]).
    pub fn list_words(&self, filter: &LocalWordFilter) -> Result<Vec<Word>, CoreError> {
        let q = query::word_list(filter);
        self.read(|c| {
            let mut stmt = c.prepare(&q.sql)?;
            let rows = stmt.query_map(params_from_iter(q.params.iter()), Word::from_row)?;
            rows.collect()
        })
    }

    /// Tags with their word counts, most used first (ties by tag).
    pub fn list_tags(&self) -> Result<Vec<TagCount>, CoreError> {
        self.read(|c| {
            let mut stmt = c.prepare_cached(
                "SELECT tag, COUNT(*) FROM word_tags GROUP BY tag ORDER BY COUNT(*) DESC, tag ASC",
            )?;
            let rows =
                stmt.query_map([], |r| Ok(TagCount { tag: r.get(0)?, count: to_i32(r.get(1)?) }))?;
            rows.collect()
        })
    }

    pub fn count_words_by_status(&self) -> Result<WordStatusCounts, CoreError> {
        self.read(|c| {
            let mut stmt =
                c.prepare_cached("SELECT status, COUNT(*) FROM words GROUP BY status")?;
            let mut out = WordStatusCounts::default();
            let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
            for row in rows {
                let (status, n) = row?;
                match status.as_str() {
                    "learning" => out.learning = to_i32(n),
                    "known" => out.known = to_i32(n),
                    "ignored" => out.ignored = to_i32(n),
                    _ => {}
                }
            }
            Ok(out)
        })
    }

    /// Removes a word with its tags, cards and examples.
    pub fn remove_word(&mut self, id: i64) -> Result<(), CoreError> {
        self.write(|tx| write::delete_word_rows(tx, id))
    }

    /// A word with its examples (oldest first) and cards (by id).
    pub fn get_word_detail(&self, id: i64) -> Result<Option<LocalWordDetail>, CoreError> {
        self.read(|c| {
            let Some(word) = Self::row_where::<Word>(c, "words", "id = ?1", id)? else {
                return Ok(None);
            };
            let examples = Self::rows_where(c, "examples", "word_id = ?1 ORDER BY id ASC", [id])?;
            let cards = Self::rows_where(c, "cards", "word_id = ?1 ORDER BY id ASC", [id])?;
            Ok(Some(LocalWordDetail { word, examples, cards }))
        })
    }

    // ---- examples -----------------------------------------------------------------------------

    pub fn upsert_examples(&mut self, examples: &[Example]) -> Result<(), CoreError> {
        if examples.is_empty() {
            return Ok(());
        }
        self.write(|tx| write::write_examples(tx, examples))
    }

    /// Examples keyed by word id, oldest first.
    pub fn get_examples_for_words(
        &self,
        word_ids: &[i64],
    ) -> Result<HashMap<i64, Vec<Example>>, CoreError> {
        let rows: Vec<Example> =
            self.read(|c| Self::by_ids(c, "examples", "word_id", word_ids, "ORDER BY id ASC"))?;
        let mut map: HashMap<i64, Vec<Example>> = HashMap::new();
        for e in rows {
            map.entry(e.word_id).or_default().push(e);
        }
        // Chunks are ordered individually; keep each list oldest first overall.
        for list in map.values_mut() {
            list.sort_by_key(|e| e.id);
        }
        Ok(map)
    }

    pub fn remove_example(&mut self, id: i64) -> Result<(), CoreError> {
        self.write(|tx| tx.execute("DELETE FROM examples WHERE id = ?1", [id]).map(|_| ()))
    }

    // ---- cards --------------------------------------------------------------------------------

    /// Upserts cards (soft-deleted ones are removed). Does not protect cards with queued reviews;
    /// [`StoreConn::apply_sync`] does.
    pub fn upsert_cards(&mut self, cards: &[Card]) -> Result<(), CoreError> {
        if cards.is_empty() {
            return Ok(());
        }
        self.write(|tx| write::write_cards(tx, cards, None))
    }

    pub fn get_card(&self, id: i64) -> Result<Option<Card>, CoreError> {
        self.read(|c| Self::row_where(c, "cards", "id = ?1", id))
    }

    pub fn get_cards_by_ids(&self, ids: &[i64]) -> Result<HashMap<i64, Card>, CoreError> {
        let cards: Vec<Card> = self.read(|c| Self::by_ids(c, "cards", "id", ids, ""))?;
        Ok(cards.into_iter().map(|c| (c.id, c)).collect())
    }

    /// Cards of a word, by id.
    pub fn get_cards_for_word(&self, word_id: i64) -> Result<Vec<Card>, CoreError> {
        self.read(|c| Self::rows_where(c, "cards", "word_id = ?1 ORDER BY id ASC", [word_id]))
    }

    /// Cards of a library grammar row, by id.
    pub fn get_cards_for_user_grammar(&self, user_grammar_id: i64) -> Result<Vec<Card>, CoreError> {
        self.read(|c| {
            Self::rows_where(c, "cards", "user_grammar_id = ?1 ORDER BY id ASC", [user_grammar_id])
        })
    }

    /// Due or new cards matching the query (see [`CardQuery`]).
    pub fn query_cards(&self, q: &CardQuery) -> Result<Vec<Card>, CoreError> {
        let sql = query::card_query(q, false);
        self.read(|c| {
            let mut stmt = c.prepare(&sql.sql)?;
            let rows = stmt.query_map(params_from_iter(sql.params.iter()), Card::from_row)?;
            rows.collect()
        })
    }

    /// Number of cards matching the query (the limit is ignored).
    pub fn count_cards(&self, q: &CardQuery) -> Result<i32, CoreError> {
        let sql = query::card_query(q, true);
        self.read(|c| {
            c.query_row(&sql.sql, params_from_iter(sql.params.iter()), |r| r.get::<_, i64>(0))
        })
        .map(to_i32)
    }

    // ---- grammar ------------------------------------------------------------------------------

    /// Upserts library grammar rows (soft-deleted ones are removed with their cards/examples).
    pub fn upsert_user_grammar(&mut self, rows: &[UserGrammar]) -> Result<(), CoreError> {
        if rows.is_empty() {
            return Ok(());
        }
        self.write(|tx| write::write_user_grammar(tx, rows))
    }

    /// Upserts catalog entries of my library.
    pub fn upsert_grammar_points(&mut self, points: &[GrammarPoint]) -> Result<(), CoreError> {
        if points.is_empty() {
            return Ok(());
        }
        self.write(|tx| write::write_grammar_points(tx, points))
    }

    pub fn upsert_grammar_examples(&mut self, rows: &[GrammarExample]) -> Result<(), CoreError> {
        if rows.is_empty() {
            return Ok(());
        }
        self.write(|tx| write::write_grammar_examples(tx, rows))
    }

    pub fn get_user_grammar(&self, id: i64) -> Result<Option<UserGrammar>, CoreError> {
        self.read(|c| Self::row_where(c, "user_grammar", "id = ?1", id))
    }

    pub fn get_user_grammar_by_ids(
        &self,
        ids: &[i64],
    ) -> Result<HashMap<i64, UserGrammar>, CoreError> {
        let rows: Vec<UserGrammar> =
            self.read(|c| Self::by_ids(c, "user_grammar", "id", ids, ""))?;
        Ok(rows.into_iter().map(|g| (g.id, g)).collect())
    }

    /// The library row of a catalog grammar point, if cached.
    pub fn get_user_grammar_for_point(
        &self,
        grammar_id: i64,
    ) -> Result<Option<UserGrammar>, CoreError> {
        self.read(|c| {
            Self::row_where(
                c,
                "user_grammar",
                "grammar_id = ?1 ORDER BY id ASC LIMIT 1",
                grammar_id,
            )
        })
    }

    pub fn get_grammar_point(&self, id: i64) -> Result<Option<GrammarPoint>, CoreError> {
        self.read(|c| Self::row_where(c, "grammar_points", "id = ?1", id))
    }

    pub fn get_grammar_points_by_ids(
        &self,
        ids: &[i64],
    ) -> Result<HashMap<i64, GrammarPoint>, CoreError> {
        let rows: Vec<GrammarPoint> =
            self.read(|c| Self::by_ids(c, "grammar_points", "id", ids, ""))?;
        Ok(rows.into_iter().map(|p| (p.id, p)).collect())
    }

    /// My sentences keyed by library grammar id, oldest first.
    pub fn get_grammar_examples_for(
        &self,
        user_grammar_ids: &[i64],
    ) -> Result<HashMap<i64, Vec<GrammarExample>>, CoreError> {
        let rows: Vec<GrammarExample> = self.read(|c| {
            Self::by_ids(
                c,
                "grammar_examples",
                "user_grammar_id",
                user_grammar_ids,
                "ORDER BY id ASC",
            )
        })?;
        let mut map: HashMap<i64, Vec<GrammarExample>> = HashMap::new();
        for e in rows {
            map.entry(e.user_grammar_id).or_default().push(e);
        }
        for list in map.values_mut() {
            list.sort_by_key(|e| e.id);
        }
        Ok(map)
    }

    /// Removes a library grammar row with its cards and examples.
    pub fn remove_user_grammar(&mut self, id: i64) -> Result<(), CoreError> {
        self.write(|tx| write::delete_user_grammar_rows(tx, id))
    }

    // ---- local reviews ------------------------------------------------------------------------

    /// Atomically stores the rescheduled card, queues the review log and records the history.
    pub fn apply_local_review(&mut self, review: &LocalReview) -> Result<(), CoreError> {
        if review.review.card_id != review.card.id || review.history.card_id != review.card.id {
            return Err(CoreError::InvalidInput { reason: "local review: card ids differ".into() });
        }
        if review.review.client_id != review.history.client_id {
            return Err(CoreError::InvalidInput {
                reason: "local review: client ids differ".into(),
            });
        }
        self.write(|tx| {
            write::write_cards(tx, std::slice::from_ref(&review.card), None)?;
            write::queue_review(tx, &review.review)?;
            write::write_history(tx, &review.history)
        })
    }

    /// Reverts a local review that has not been pushed yet: restores `previous_card` and deletes
    /// the queued log + history. Returns `false` when the review was already synced (nothing
    /// changed).
    pub fn undo_local_review(
        &mut self,
        client_id: &str,
        previous_card: &Card,
    ) -> Result<bool, CoreError> {
        self.write(|tx| {
            let queued: Option<String> = tx
                .query_row(
                    "SELECT client_id FROM pending_reviews WHERE client_id = ?1",
                    [client_id],
                    |r| r.get(0),
                )
                .optional()?;
            if queued.is_none() {
                return Ok(false);
            }
            tx.execute("DELETE FROM pending_reviews WHERE client_id = ?1", [client_id])?;
            tx.execute("DELETE FROM review_history WHERE client_id = ?1", [client_id])?;
            write::write_cards(tx, std::slice::from_ref(previous_card), None)?;
            Ok(true)
        })
    }

    /// Queued reviews, oldest first (at most `limit`).
    pub fn list_pending_reviews(
        &self,
        limit: Option<u32>,
    ) -> Result<Vec<PendingReview>, CoreError> {
        self.read(|c| {
            let mut stmt = c.prepare_cached(
                "SELECT client_id, card_id, rating, reviewed_at_ms, duration_ms FROM pending_reviews
                 ORDER BY seq ASC LIMIT ?1",
            )?;
            let limit = limit.map_or(-1, i64::from);
            let rows = stmt.query_map([limit], |r| {
                let rating: i32 = r.get(2)?;
                Ok(PendingReview {
                    client_id: r.get(0)?,
                    card_id: r.get(1)?,
                    rating: rating_from_sql(rating, 2)?,
                    reviewed_at: r.get(3)?,
                    duration_ms: r.get(4)?,
                })
            })?;
            rows.collect()
        })
    }

    pub fn count_pending_reviews(&self) -> Result<i32, CoreError> {
        self.read(|c| {
            c.query_row("SELECT COUNT(*) FROM pending_reviews", [], |r| r.get::<_, i64>(0))
        })
        .map(to_i32)
    }

    /// Drops queued reviews (accepted by the server, or for cards the server deleted).
    pub fn delete_pending_reviews(&mut self, client_ids: &[String]) -> Result<(), CoreError> {
        if client_ids.is_empty() {
            return Ok(());
        }
        self.write(|tx| {
            exec_chunked(tx, "DELETE FROM pending_reviews WHERE client_id IN ({})", client_ids)
        })
    }

    /// Number of distinct cards first reviewed (state New) at or after `since_ms`, optionally only
    /// word or grammar cards.
    pub fn count_new_cards_reviewed_since(
        &self,
        since_ms: i64,
        subject: Option<CardSubject>,
    ) -> Result<i32, CoreError> {
        self.read(|c| match subject {
            Some(s) => c.query_row(
                "SELECT COUNT(DISTINCT card_id) FROM review_history
                 WHERE was_new = 1 AND reviewed_at_ms >= ?1 AND subject = ?2",
                params![since_ms, s.as_str()],
                |r| r.get::<_, i64>(0),
            ),
            None => c.query_row(
                "SELECT COUNT(DISTINCT card_id) FROM review_history WHERE was_new = 1 AND reviewed_at_ms >= ?1",
                [since_ms],
                |r| r.get::<_, i64>(0),
            ),
        })
        .map(to_i32)
    }

    /// New word / grammar cards introduced on this device since local midnight of `now_ms`.
    pub fn new_cards_today(&self, now_ms: i64, tz: Tz) -> Result<NewCardsToday, CoreError> {
        let since = start_of_local_day(now_ms, tz);
        Ok(NewCardsToday {
            word: self.count_new_cards_reviewed_since(since, Some(CardSubject::Word))?,
            grammar: self.count_new_cards_reviewed_since(since, Some(CardSubject::Grammar))?,
        })
    }

    /// History rows reviewed at or after `since_ms`, oldest first.
    pub fn list_history_since(&self, since_ms: i64) -> Result<Vec<ReviewHistoryEntry>, CoreError> {
        self.read(|c| {
            let mut stmt = c.prepare_cached(
                "SELECT client_id, card_id, word_id, user_grammar_id, card_type, rating, reviewed_at_ms, was_new, duration_ms
                 FROM review_history WHERE reviewed_at_ms >= ?1 ORDER BY reviewed_at_ms ASC, rowid ASC",
            )?;
            let rows = stmt.query_map([since_ms], |r| {
                let card_type: String = r.get(4)?;
                let rating: i32 = r.get(5)?;
                Ok(ReviewHistoryEntry {
                    client_id: r.get(0)?,
                    card_id: r.get(1)?,
                    word_id: r.get(2)?,
                    user_grammar_id: r.get(3)?,
                    card_type: crate::model::CardType::from_wire(&card_type).ok_or_else(|| bad_value(4, &card_type))?,
                    rating: rating_from_sql(rating, 5)?,
                    reviewed_at_ms: r.get(6)?,
                    was_new: r.get(7)?,
                    duration_ms: r.get(8)?,
                })
            })?;
            rows.collect()
        })
    }

    /// Number of reviews done on this device since `since_ms` (the review tab's "today" count
    /// with `since_ms = start_of_local_day(now)`).
    pub fn count_history_since(&self, since_ms: i64) -> Result<i32, CoreError> {
        self.read(|c| {
            c.query_row(
                "SELECT COUNT(*) FROM review_history WHERE reviewed_at_ms >= ?1",
                [since_ms],
                |r| r.get::<_, i64>(0),
            )
        })
        .map(to_i32)
    }

    /// Offline statistics over the last `days` user days (port of app/stats.tsx `localStats`).
    pub fn local_stats(&self, days: u32, now_ms: i64, tz: Tz) -> Result<Stats, CoreError> {
        let (_, since) = stats_range_start(days, now_ms, tz);
        let history = self.list_history_since(since)?;
        let counts = self.count_words_by_status()?;
        Ok(build_local_stats(&history, counts, days, now_ms, tz))
    }

    // ---- sync ---------------------------------------------------------------------------------

    /// Applies one `/sync` response in a single transaction: removes accepted reviews, replaces
    /// the cache on a full download, upserts every row (soft deletes remove), keeps the local
    /// scheduling of cards that still have queued reviews, and writes the sync state.
    pub fn apply_sync(&mut self, input: &ApplySyncInput) -> Result<ApplySyncResult, CoreError> {
        self.write(|tx| {
            exec_chunked(tx, "DELETE FROM pending_reviews WHERE client_id IN ({})", &input.accepted)?;
            // Cards with reviews still queued keep their local scheduling; the server returns
            // them again once those reviews are accepted.
            let skip = write::cards_with_pending_reviews(tx)?;
            if input.full {
                tx.execute_batch(
                    "DELETE FROM words; DELETE FROM word_tags; DELETE FROM examples;
                     DELETE FROM user_grammar; DELETE FROM grammar_examples; DELETE FROM grammar_points;",
                )?;
                if skip.is_empty() {
                    tx.execute("DELETE FROM cards", [])?;
                } else {
                    tx.execute(
                        "DELETE FROM cards WHERE id NOT IN (SELECT DISTINCT card_id FROM pending_reviews)",
                        [],
                    )?;
                }
            }
            write::write_words(tx, &input.words)?;
            write::write_examples(tx, &input.examples)?;
            write::write_grammar_points(tx, &input.grammar_points)?;
            write::write_user_grammar(tx, &input.user_grammar)?;
            write::write_grammar_examples(tx, &input.grammar_examples)?;
            write::write_cards(tx, &input.cards, Some(&skip))?;
            if input.full {
                write::drop_orphans(tx)?;
            }
            for (key, value) in &input.state {
                write::write_kv(tx, KvTable::SyncState, key, Some(value))?;
            }
            let skipped_card_ids = input.cards.iter().filter(|c| skip.contains(&c.id)).map(|c| c.id).collect();
            Ok(ApplySyncResult { skipped_card_ids })
        })
    }

    /// A sync state value (`keys::SINCE`, `keys::LAST_SYNC_AT`, ...).
    pub fn get_state(&self, key: &str) -> Result<Option<String>, CoreError> {
        self.get_kv(KvTable::SyncState, key)
    }

    /// Writes a sync state value (`None` deletes it).
    pub fn set_state(&mut self, key: &str, value: Option<&str>) -> Result<(), CoreError> {
        self.write(|tx| write::write_kv(tx, KvTable::SyncState, key, value))
    }

    /// A device-local UI preference (JSON text by convention). Prefs survive [`StoreConn::reset`].
    pub fn get_pref(&self, key: &str) -> Result<Option<String>, CoreError> {
        self.get_kv(KvTable::Prefs, key)
    }

    /// Writes a device-local UI preference (`None` deletes it).
    pub fn set_pref(&mut self, key: &str, value: Option<&str>) -> Result<(), CoreError> {
        self.write(|tx| write::write_kv(tx, KvTable::Prefs, key, value))
    }

    fn get_kv(&self, table: KvTable, key: &str) -> Result<Option<String>, CoreError> {
        self.read(|c| {
            c.query_row(&format!("SELECT value FROM {} WHERE key = ?1", table.name()), [key], |r| {
                r.get(0)
            })
            .optional()
        })
    }

    /// Deletes everything of the account (cache, review queue, history, sync state) for logout or
    /// an account switch. Device prefs are kept.
    pub fn reset(&mut self) -> Result<(), CoreError> {
        self.write(|tx| {
            tx.execute_batch(
                "DELETE FROM words; DELETE FROM word_tags; DELETE FROM examples; DELETE FROM cards;
                 DELETE FROM user_grammar; DELETE FROM grammar_points; DELETE FROM grammar_examples;
                 DELETE FROM pending_reviews; DELETE FROM review_history; DELETE FROM sync_state;",
            )
        })
    }

    /// Also deletes the device prefs (a full local wipe).
    pub fn reset_all(&mut self) -> Result<(), CoreError> {
        self.reset()?;
        self.write(|tx| tx.execute("DELETE FROM prefs", []).map(|_| ()))
    }
}

fn bad_value(col: usize, value: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        col,
        rusqlite::types::Type::Text,
        format!("unexpected value {value:?}").into(),
    )
}

fn rating_from_sql(v: i32, col: usize) -> rusqlite::Result<ReviewRating> {
    ReviewRating::from_i32(v).ok_or_else(|| bad_value(col, &v.to_string()))
}

// =============================================================================================
// Store: async, shareable handle
// =============================================================================================

/// `Send + Sync` handle to the local database, cheap to clone. Operations run on Tokio's
/// blocking pool under one mutex (inline when called outside a Tokio runtime).
#[derive(Clone)]
pub struct Store {
    inner: Arc<Mutex<StoreConn>>,
    path: Option<PathBuf>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store").field("path", &self.path).finish()
    }
}

impl Store {
    /// Opens (creating and migrating) the database file at `path`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, CoreError> {
        let path = path.as_ref().to_path_buf();
        let conn = StoreConn::open(&path)?;
        Ok(Store { inner: Arc::new(Mutex::new(conn)), path: Some(path) })
    }

    /// Opens `<data_dir>/kotoba.db`.
    pub fn open_in_dir(data_dir: impl AsRef<Path>) -> Result<Self, CoreError> {
        Self::open(data_dir.as_ref().join(DB_FILE_NAME))
    }

    /// A private in-memory database.
    pub fn open_in_memory() -> Result<Self, CoreError> {
        Ok(Store { inner: Arc::new(Mutex::new(StoreConn::open_in_memory()?)), path: None })
    }

    /// The database file (`None` for in-memory stores).
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn lock(inner: &Mutex<StoreConn>) -> MutexGuard<'_, StoreConn> {
        // A panic while holding the lock cannot leave SQLite half-written (open transactions roll
        // back on drop), so a poisoned lock is safe to reuse.
        inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Runs `f` with exclusive access to the connection on the current thread (blocking).
    pub fn call_blocking<T>(
        &self,
        f: impl FnOnce(&mut StoreConn) -> Result<T, CoreError>,
    ) -> Result<T, CoreError> {
        f(&mut Self::lock(&self.inner))
    }

    /// Runs `f` with exclusive access to the connection on Tokio's blocking pool. Use it to run
    /// several operations under one lock.
    pub async fn call<T, F>(&self, f: F) -> Result<T, CoreError>
    where
        T: Send + 'static,
        F: FnOnce(&mut StoreConn) -> Result<T, CoreError> + Send + 'static,
    {
        let inner = Arc::clone(&self.inner);
        if tokio::runtime::Handle::try_current().is_err() {
            return f(&mut Self::lock(&inner));
        }
        tokio::task::spawn_blocking(move || f(&mut Self::lock(&inner)))
            .await
            .map_err(|e| CoreError::Internal { reason: format!("store task failed: {e}") })?
    }

    // ---- async mirrors of the StoreConn operations ----------------------------------------------

    pub async fn upsert_words(&self, words: Vec<Word>) -> Result<(), CoreError> {
        self.call(move |s| s.upsert_words(&words)).await
    }
    pub async fn get_word(&self, id: i64) -> Result<Option<Word>, CoreError> {
        self.call(move |s| s.get_word(id)).await
    }
    pub async fn get_words_by_ids(&self, ids: Vec<i64>) -> Result<HashMap<i64, Word>, CoreError> {
        self.call(move |s| s.get_words_by_ids(&ids)).await
    }
    pub async fn list_words(&self, filter: LocalWordFilter) -> Result<Vec<Word>, CoreError> {
        self.call(move |s| s.list_words(&filter)).await
    }
    pub async fn list_tags(&self) -> Result<Vec<TagCount>, CoreError> {
        self.call(|s| s.list_tags()).await
    }
    pub async fn count_words_by_status(&self) -> Result<WordStatusCounts, CoreError> {
        self.call(|s| s.count_words_by_status()).await
    }
    pub async fn remove_word(&self, id: i64) -> Result<(), CoreError> {
        self.call(move |s| s.remove_word(id)).await
    }
    pub async fn get_word_detail(&self, id: i64) -> Result<Option<LocalWordDetail>, CoreError> {
        self.call(move |s| s.get_word_detail(id)).await
    }
    pub async fn upsert_examples(&self, examples: Vec<Example>) -> Result<(), CoreError> {
        self.call(move |s| s.upsert_examples(&examples)).await
    }
    pub async fn get_examples_for_words(
        &self,
        word_ids: Vec<i64>,
    ) -> Result<HashMap<i64, Vec<Example>>, CoreError> {
        self.call(move |s| s.get_examples_for_words(&word_ids)).await
    }
    pub async fn remove_example(&self, id: i64) -> Result<(), CoreError> {
        self.call(move |s| s.remove_example(id)).await
    }
    pub async fn upsert_cards(&self, cards: Vec<Card>) -> Result<(), CoreError> {
        self.call(move |s| s.upsert_cards(&cards)).await
    }
    pub async fn get_card(&self, id: i64) -> Result<Option<Card>, CoreError> {
        self.call(move |s| s.get_card(id)).await
    }
    pub async fn get_cards_by_ids(&self, ids: Vec<i64>) -> Result<HashMap<i64, Card>, CoreError> {
        self.call(move |s| s.get_cards_by_ids(&ids)).await
    }
    pub async fn get_cards_for_word(&self, word_id: i64) -> Result<Vec<Card>, CoreError> {
        self.call(move |s| s.get_cards_for_word(word_id)).await
    }
    pub async fn get_cards_for_user_grammar(
        &self,
        user_grammar_id: i64,
    ) -> Result<Vec<Card>, CoreError> {
        self.call(move |s| s.get_cards_for_user_grammar(user_grammar_id)).await
    }
    pub async fn query_cards(&self, query: CardQuery) -> Result<Vec<Card>, CoreError> {
        self.call(move |s| s.query_cards(&query)).await
    }
    pub async fn count_cards(&self, query: CardQuery) -> Result<i32, CoreError> {
        self.call(move |s| s.count_cards(&query)).await
    }
    pub async fn upsert_user_grammar(&self, rows: Vec<UserGrammar>) -> Result<(), CoreError> {
        self.call(move |s| s.upsert_user_grammar(&rows)).await
    }
    pub async fn upsert_grammar_points(&self, points: Vec<GrammarPoint>) -> Result<(), CoreError> {
        self.call(move |s| s.upsert_grammar_points(&points)).await
    }
    pub async fn upsert_grammar_examples(
        &self,
        rows: Vec<GrammarExample>,
    ) -> Result<(), CoreError> {
        self.call(move |s| s.upsert_grammar_examples(&rows)).await
    }
    pub async fn get_user_grammar(&self, id: i64) -> Result<Option<UserGrammar>, CoreError> {
        self.call(move |s| s.get_user_grammar(id)).await
    }
    pub async fn get_user_grammar_by_ids(
        &self,
        ids: Vec<i64>,
    ) -> Result<HashMap<i64, UserGrammar>, CoreError> {
        self.call(move |s| s.get_user_grammar_by_ids(&ids)).await
    }
    pub async fn get_user_grammar_for_point(
        &self,
        grammar_id: i64,
    ) -> Result<Option<UserGrammar>, CoreError> {
        self.call(move |s| s.get_user_grammar_for_point(grammar_id)).await
    }
    pub async fn get_grammar_point(&self, id: i64) -> Result<Option<GrammarPoint>, CoreError> {
        self.call(move |s| s.get_grammar_point(id)).await
    }
    pub async fn get_grammar_points_by_ids(
        &self,
        ids: Vec<i64>,
    ) -> Result<HashMap<i64, GrammarPoint>, CoreError> {
        self.call(move |s| s.get_grammar_points_by_ids(&ids)).await
    }
    pub async fn get_grammar_examples_for(
        &self,
        user_grammar_ids: Vec<i64>,
    ) -> Result<HashMap<i64, Vec<GrammarExample>>, CoreError> {
        self.call(move |s| s.get_grammar_examples_for(&user_grammar_ids)).await
    }
    pub async fn remove_user_grammar(&self, id: i64) -> Result<(), CoreError> {
        self.call(move |s| s.remove_user_grammar(id)).await
    }
    pub async fn apply_local_review(&self, review: LocalReview) -> Result<(), CoreError> {
        self.call(move |s| s.apply_local_review(&review)).await
    }
    pub async fn undo_local_review(
        &self,
        client_id: String,
        previous_card: Card,
    ) -> Result<bool, CoreError> {
        self.call(move |s| s.undo_local_review(&client_id, &previous_card)).await
    }
    pub async fn list_pending_reviews(
        &self,
        limit: Option<u32>,
    ) -> Result<Vec<PendingReview>, CoreError> {
        self.call(move |s| s.list_pending_reviews(limit)).await
    }
    pub async fn count_pending_reviews(&self) -> Result<i32, CoreError> {
        self.call(|s| s.count_pending_reviews()).await
    }
    pub async fn delete_pending_reviews(&self, client_ids: Vec<String>) -> Result<(), CoreError> {
        self.call(move |s| s.delete_pending_reviews(&client_ids)).await
    }
    pub async fn count_new_cards_reviewed_since(
        &self,
        since_ms: i64,
        subject: Option<CardSubject>,
    ) -> Result<i32, CoreError> {
        self.call(move |s| s.count_new_cards_reviewed_since(since_ms, subject)).await
    }
    pub async fn new_cards_today(&self, now_ms: i64, tz: Tz) -> Result<NewCardsToday, CoreError> {
        self.call(move |s| s.new_cards_today(now_ms, tz)).await
    }
    pub async fn list_history_since(
        &self,
        since_ms: i64,
    ) -> Result<Vec<ReviewHistoryEntry>, CoreError> {
        self.call(move |s| s.list_history_since(since_ms)).await
    }
    pub async fn count_history_since(&self, since_ms: i64) -> Result<i32, CoreError> {
        self.call(move |s| s.count_history_since(since_ms)).await
    }
    pub async fn local_stats(&self, days: u32, now_ms: i64, tz: Tz) -> Result<Stats, CoreError> {
        self.call(move |s| s.local_stats(days, now_ms, tz)).await
    }
    pub async fn apply_sync(&self, input: ApplySyncInput) -> Result<ApplySyncResult, CoreError> {
        self.call(move |s| s.apply_sync(&input)).await
    }
    pub async fn get_state(&self, key: String) -> Result<Option<String>, CoreError> {
        self.call(move |s| s.get_state(&key)).await
    }
    pub async fn set_state(&self, key: String, value: Option<String>) -> Result<(), CoreError> {
        self.call(move |s| s.set_state(&key, value.as_deref())).await
    }
    pub async fn get_pref(&self, key: String) -> Result<Option<String>, CoreError> {
        self.call(move |s| s.get_pref(&key)).await
    }
    pub async fn set_pref(&self, key: String, value: Option<String>) -> Result<(), CoreError> {
        self.call(move |s| s.set_pref(&key, value.as_deref())).await
    }
    pub async fn reset(&self) -> Result<(), CoreError> {
        self.call(|s| s.reset()).await
    }
    pub async fn reset_all(&self) -> Result<(), CoreError> {
        self.call(|s| s.reset_all()).await
    }
}

// Compile-time guarantee: the handle can be shared across threads and tasks.
const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Store>();
};
