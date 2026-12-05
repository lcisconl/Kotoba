//! Row writers and JSON helpers. Writers take a `&Connection` and are always called inside a
//! transaction (a `Transaction` derefs to `Connection`). Rows with `deleted_at` set are removed
//! instead of stored, with their dependants.

use std::collections::HashSet;

use rusqlite::types::Type;
use rusqlite::{Connection, Row, ToSql, params, params_from_iter};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::model::{Card, Example, GrammarExample, GrammarPoint, UserGrammar, Word};

use super::types::{PendingReview, ReviewHistoryEntry};

/// Maximum ids bound in one `IN (...)` clause (below SQLite's variable limit).
pub(crate) const CHUNK: usize = 500;

/// Serializes a model row for the `data` column.
pub(crate) fn to_json<T: Serialize>(value: &T) -> rusqlite::Result<String> {
    serde_json::to_string(value).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))
}

/// Reads column `idx` (TEXT JSON) of `row` as a model type.
pub(crate) fn from_json_col<T: DeserializeOwned>(row: &Row<'_>, idx: usize) -> rusqlite::Result<T> {
    let raw: String = row.get(idx)?;
    serde_json::from_str(&raw)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(idx, Type::Text, Box::new(e)))
}

/// A cached server row: read from its JSON `data` column (plus exact columns where JSON text
/// could lose precision).
pub(crate) trait Cached: DeserializeOwned {
    /// Columns selected for [`Cached::from_row`] (unqualified).
    const COLS: &'static str = "data";

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        from_json_col(row, 0)
    }
}

impl Cached for Word {}
impl Cached for Example {}
impl Cached for UserGrammar {}
impl Cached for GrammarPoint {}
impl Cached for GrammarExample {}

/// FSRS memory state is also kept in REAL columns: serde_json's default float parser is not
/// guaranteed to round-trip every f64 bit-for-bit, and local scheduling must stay exact.
impl Cached for Card {
    const COLS: &'static str = "data, stability, difficulty";

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let mut card: Card = from_json_col(row, 0)?;
        card.stability = row.get(1)?;
        card.difficulty = row.get(2)?;
        Ok(card)
    }
}

/// `?, ?, ?` placeholder list for `IN` clauses.
pub(crate) fn placeholders(n: usize) -> String {
    let mut s = String::with_capacity(n * 3);
    for i in 0..n {
        if i > 0 {
            s.push_str(", ");
        }
        s.push('?');
    }
    s
}

/// Unique values in first-seen order.
pub(crate) fn dedup<T: Copy + Eq + std::hash::Hash>(items: &[T]) -> Vec<T> {
    let mut seen = HashSet::with_capacity(items.len());
    items.iter().copied().filter(|x| seen.insert(*x)).collect()
}

/// Runs `sql` (containing one `{}` for the placeholder list) for every chunk of `ids`.
pub(crate) fn exec_chunked<P: ToSql>(
    conn: &Connection,
    sql: &str,
    ids: &[P],
) -> rusqlite::Result<()> {
    for chunk in ids.chunks(CHUNK) {
        let stmt = sql.replace("{}", &placeholders(chunk.len()));
        conn.execute(&stmt, params_from_iter(chunk.iter()))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Words + examples
// ---------------------------------------------------------------------------------------------

/// Deletes a word with its tags, cards and examples.
pub(crate) fn delete_word_rows(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM words WHERE id = ?1", [id])?;
    conn.execute("DELETE FROM word_tags WHERE word_id = ?1", [id])?;
    conn.execute("DELETE FROM cards WHERE word_id = ?1", [id])?;
    conn.execute("DELETE FROM examples WHERE word_id = ?1", [id])?;
    Ok(())
}

pub(crate) fn write_words(conn: &Connection, words: &[Word]) -> rusqlite::Result<()> {
    let mut insert = conn.prepare_cached(
        "INSERT OR REPLACE INTO words
           (id, lemma, reading, pos, status, level, difficulty_score, created_at, updated_at, data)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
    )?;
    let mut clear_tags = conn.prepare_cached("DELETE FROM word_tags WHERE word_id = ?1")?;
    let mut add_tag =
        conn.prepare_cached("INSERT OR IGNORE INTO word_tags (word_id, tag) VALUES (?1, ?2)")?;
    for w in words {
        if w.deleted_at.is_some() {
            delete_word_rows(conn, w.id)?;
            continue;
        }
        insert.execute(params![
            w.id,
            w.lemma,
            w.reading,
            w.pos.as_str(),
            w.status.as_str(),
            w.level.map(|l| l.as_str()),
            w.difficulty_score,
            w.created_at,
            w.updated_at,
            to_json(w)?,
        ])?;
        clear_tags.execute([w.id])?;
        for tag in &w.tags {
            add_tag.execute(params![w.id, tag])?;
        }
    }
    Ok(())
}

pub(crate) fn write_examples(conn: &Connection, examples: &[Example]) -> rusqlite::Result<()> {
    let mut insert = conn.prepare_cached(
        "INSERT OR REPLACE INTO examples (id, word_id, source_id, updated_at, data) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for e in examples {
        if e.deleted_at.is_some() {
            conn.execute("DELETE FROM examples WHERE id = ?1", [e.id])?;
            continue;
        }
        insert.execute(params![e.id, e.word_id, e.source_id, e.updated_at, to_json(e)?])?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Grammar
// ---------------------------------------------------------------------------------------------

/// Deletes a library grammar row with its cards and examples.
pub(crate) fn delete_user_grammar_rows(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM user_grammar WHERE id = ?1", [id])?;
    conn.execute("DELETE FROM cards WHERE user_grammar_id = ?1", [id])?;
    conn.execute("DELETE FROM grammar_examples WHERE user_grammar_id = ?1", [id])?;
    Ok(())
}

pub(crate) fn write_user_grammar(conn: &Connection, rows: &[UserGrammar]) -> rusqlite::Result<()> {
    let mut insert = conn.prepare_cached(
        "INSERT OR REPLACE INTO user_grammar (id, grammar_id, status, updated_at, data) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for g in rows {
        if g.deleted_at.is_some() {
            delete_user_grammar_rows(conn, g.id)?;
            continue;
        }
        insert.execute(params![
            g.id,
            g.grammar_id,
            g.status.as_str(),
            g.updated_at,
            to_json(g)?
        ])?;
    }
    Ok(())
}

pub(crate) fn write_grammar_points(
    conn: &Connection,
    points: &[GrammarPoint],
) -> rusqlite::Result<()> {
    let mut insert = conn.prepare_cached(
        "INSERT OR REPLACE INTO grammar_points (id, level, updated_at, data) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for p in points {
        insert.execute(params![p.id, p.level.as_str(), p.updated_at, to_json(p)?])?;
    }
    Ok(())
}

pub(crate) fn write_grammar_examples(
    conn: &Connection,
    rows: &[GrammarExample],
) -> rusqlite::Result<()> {
    let mut insert = conn.prepare_cached(
        "INSERT OR REPLACE INTO grammar_examples (id, user_grammar_id, source_id, updated_at, data)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for e in rows {
        if e.deleted_at.is_some() {
            conn.execute("DELETE FROM grammar_examples WHERE id = ?1", [e.id])?;
            continue;
        }
        insert.execute(params![e.id, e.user_grammar_id, e.source_id, e.updated_at, to_json(e)?])?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Cards
// ---------------------------------------------------------------------------------------------

/// Upserts cards, skipping the ids in `skip` (cards with queued local reviews).
pub(crate) fn write_cards(
    conn: &Connection,
    cards: &[Card],
    skip: Option<&HashSet<i64>>,
) -> rusqlite::Result<()> {
    let mut insert = conn.prepare_cached(
        "INSERT OR REPLACE INTO cards
           (id, word_id, user_grammar_id, type, due_ms, state, suspended, stability, difficulty, updated_at, data)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
    )?;
    for c in cards {
        if skip.is_some_and(|s| s.contains(&c.id)) {
            continue;
        }
        if c.deleted_at.is_some() {
            conn.execute("DELETE FROM cards WHERE id = ?1", [c.id])?;
            continue;
        }
        insert.execute(params![
            c.id,
            c.word_id,
            c.user_grammar_id,
            c.card_type.as_str(),
            c.due_at,
            c.state.as_i32(),
            c.suspended,
            c.stability,
            c.difficulty,
            c.updated_at,
            to_json(c)?,
        ])?;
    }
    Ok(())
}

/// Ids of cards with at least one queued review.
pub(crate) fn cards_with_pending_reviews(conn: &Connection) -> rusqlite::Result<HashSet<i64>> {
    let mut stmt = conn.prepare_cached("SELECT DISTINCT card_id FROM pending_reviews")?;
    let ids =
        stmt.query_map([], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<HashSet<_>>>()?;
    Ok(ids)
}

/// After a full download: drops cached rows whose parent is gone (cards kept for their queued
/// reviews whose word / grammar row was deleted on the server, and examples / tags of missing
/// owners). Their queued reviews then reference a missing card and the sync engine drops them
/// once the server refuses them.
pub(crate) fn drop_orphans(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "DELETE FROM cards
           WHERE (word_id IS NOT NULL AND word_id NOT IN (SELECT id FROM words))
              OR (user_grammar_id IS NOT NULL AND user_grammar_id NOT IN (SELECT id FROM user_grammar));
         DELETE FROM examples WHERE word_id NOT IN (SELECT id FROM words);
         DELETE FROM word_tags WHERE word_id NOT IN (SELECT id FROM words);
         DELETE FROM grammar_examples WHERE user_grammar_id NOT IN (SELECT id FROM user_grammar);",
    )
}

// ---------------------------------------------------------------------------------------------
// Reviews + state
// ---------------------------------------------------------------------------------------------

/// Queues a review log at the end of the queue (replacing one with the same client id).
pub(crate) fn queue_review(conn: &Connection, review: &PendingReview) -> rusqlite::Result<()> {
    let seq: i64 =
        conn.query_row("SELECT COALESCE(MAX(seq), 0) + 1 FROM pending_reviews", [], |r| r.get(0))?;
    conn.execute(
        "INSERT OR REPLACE INTO pending_reviews (client_id, card_id, rating, reviewed_at_ms, duration_ms, seq)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![review.client_id, review.card_id, review.rating.as_i32(), review.reviewed_at, review.duration_ms, seq],
    )?;
    Ok(())
}

pub(crate) fn write_history(conn: &Connection, h: &ReviewHistoryEntry) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO review_history
           (client_id, card_id, word_id, user_grammar_id, subject, card_type, rating, reviewed_at_ms, was_new, duration_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            h.client_id,
            h.card_id,
            h.word_id,
            h.user_grammar_id,
            h.subject().as_str(),
            h.card_type.as_str(),
            h.rating.as_i32(),
            h.reviewed_at_ms,
            h.was_new,
            h.duration_ms,
        ],
    )?;
    Ok(())
}

/// Writes (or with `None` deletes) a key of `table` (`sync_state` or `prefs`).
pub(crate) fn write_kv(
    conn: &Connection,
    table: KvTable,
    key: &str,
    value: Option<&str>,
) -> rusqlite::Result<()> {
    match value {
        None => conn.execute(&format!("DELETE FROM {} WHERE key = ?1", table.name()), [key])?,
        Some(v) => conn.execute(
            &format!("INSERT OR REPLACE INTO {} (key, value) VALUES (?1, ?2)", table.name()),
            params![key, v],
        )?,
    };
    Ok(())
}

/// The two key-value tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KvTable {
    /// Sync state (`since`, `lastSyncAt`); cleared on logout.
    SyncState,
    /// Device-local UI preferences; survive logout.
    Prefs,
}

impl KvTable {
    pub(crate) fn name(self) -> &'static str {
        match self {
            KvTable::SyncState => "sync_state",
            KvTable::Prefs => "prefs",
        }
    }
}
