//! Schema, migrations (`PRAGMA user_version`) and connection setup.
//!
//! Each cached server row keeps its full JSON in a `data` column (the model type serialized with
//! serde, i.e. the wire shape) plus the few columns queries filter or sort on. Instants are
//! INTEGER Unix milliseconds.
//!
//! There are no declared foreign keys on purpose: a full download keeps cards that still have
//! queued reviews while it replaces their words, and rows of one `/sync` response arrive in
//! server order. Referential sanity is kept by the writers instead: deleting a word deletes its
//! tags, cards and examples; deleting a library grammar row deletes its cards and examples; a
//! full download drops rows whose parent did not come back (see `write::drop_orphans`).

use rusqlite::{Connection, OptionalExtension};

/// Current schema version (`PRAGMA user_version`).
pub const SCHEMA_VERSION: i32 = 1;

/// Migrations by target version; `MIGRATIONS[i]` upgrades to version `i + 1`.
const MIGRATIONS: &[&str] = &[
    // v1: initial native schema (the Expo client's v3 schema with INTEGER instants, a nullable
    // history word id + user grammar id, and a separate table for device prefs).
    r#"
    CREATE TABLE words (
      id INTEGER PRIMARY KEY NOT NULL,
      lemma TEXT NOT NULL,
      reading TEXT NOT NULL,
      pos TEXT NOT NULL,
      status TEXT NOT NULL,
      level TEXT,
      difficulty_score REAL,
      created_at INTEGER NOT NULL,
      updated_at INTEGER NOT NULL,
      data TEXT NOT NULL
    );
    CREATE INDEX idx_words_status ON words(status);
    CREATE INDEX idx_words_pos ON words(pos);
    CREATE INDEX idx_words_level ON words(level);
    CREATE INDEX idx_words_created ON words(created_at);

    CREATE TABLE word_tags (
      word_id INTEGER NOT NULL,
      tag TEXT NOT NULL,
      PRIMARY KEY (word_id, tag)
    ) WITHOUT ROWID;
    CREATE INDEX idx_word_tags_tag ON word_tags(tag);

    CREATE TABLE examples (
      id INTEGER PRIMARY KEY NOT NULL,
      word_id INTEGER NOT NULL,
      source_id INTEGER,
      updated_at INTEGER NOT NULL,
      data TEXT NOT NULL
    );
    CREATE INDEX idx_examples_word ON examples(word_id);
    CREATE INDEX idx_examples_source ON examples(source_id);

    CREATE TABLE cards (
      id INTEGER PRIMARY KEY NOT NULL,
      word_id INTEGER,
      user_grammar_id INTEGER,
      type TEXT NOT NULL,
      due_ms INTEGER NOT NULL,
      state INTEGER NOT NULL,
      suspended INTEGER NOT NULL DEFAULT 0,
      stability REAL NOT NULL,
      difficulty REAL NOT NULL,
      updated_at INTEGER NOT NULL,
      data TEXT NOT NULL
    );
    CREATE INDEX idx_cards_due ON cards(state, due_ms);
    CREATE INDEX idx_cards_word ON cards(word_id);
    CREATE INDEX idx_cards_grammar ON cards(user_grammar_id);

    CREATE TABLE user_grammar (
      id INTEGER PRIMARY KEY NOT NULL,
      grammar_id INTEGER NOT NULL,
      status TEXT NOT NULL,
      updated_at INTEGER NOT NULL,
      data TEXT NOT NULL
    );
    CREATE INDEX idx_user_grammar_point ON user_grammar(grammar_id);

    CREATE TABLE grammar_points (
      id INTEGER PRIMARY KEY NOT NULL,
      level TEXT NOT NULL,
      updated_at INTEGER NOT NULL,
      data TEXT NOT NULL
    );

    CREATE TABLE grammar_examples (
      id INTEGER PRIMARY KEY NOT NULL,
      user_grammar_id INTEGER NOT NULL,
      source_id INTEGER,
      updated_at INTEGER NOT NULL,
      data TEXT NOT NULL
    );
    CREATE INDEX idx_grammar_examples_owner ON grammar_examples(user_grammar_id);

    CREATE TABLE pending_reviews (
      client_id TEXT PRIMARY KEY NOT NULL,
      card_id INTEGER NOT NULL,
      rating INTEGER NOT NULL,
      reviewed_at_ms INTEGER NOT NULL,
      duration_ms INTEGER,
      seq INTEGER NOT NULL
    );
    CREATE INDEX idx_pending_reviews_card ON pending_reviews(card_id);
    CREATE INDEX idx_pending_reviews_seq ON pending_reviews(seq);

    CREATE TABLE review_history (
      client_id TEXT PRIMARY KEY NOT NULL,
      card_id INTEGER NOT NULL,
      word_id INTEGER,
      user_grammar_id INTEGER,
      subject TEXT NOT NULL,
      card_type TEXT NOT NULL,
      rating INTEGER NOT NULL,
      reviewed_at_ms INTEGER NOT NULL,
      was_new INTEGER NOT NULL,
      duration_ms INTEGER
    );
    CREATE INDEX idx_review_history_time ON review_history(reviewed_at_ms);

    CREATE TABLE sync_state (
      key TEXT PRIMARY KEY NOT NULL,
      value TEXT NOT NULL
    );

    CREATE TABLE prefs (
      key TEXT PRIMARY KEY NOT NULL,
      value TEXT NOT NULL
    );
    "#,
];

/// Sets the connection pragmas (WAL for file databases, busy timeout, foreign keys on for any
/// future declared keys).
pub(crate) fn configure(conn: &Connection) -> rusqlite::Result<()> {
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    // `journal_mode` returns a row; in-memory databases answer "memory".
    let _mode: Option<String> =
        conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0)).optional()?;
    conn.execute_batch("PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;")?;
    Ok(())
}

/// Error raised by [`migrate`].
#[derive(Debug)]
pub(crate) enum MigrateError {
    /// The database was written by a newer app version.
    TooNew(i32),
    Sql(rusqlite::Error),
}

impl From<rusqlite::Error> for MigrateError {
    fn from(e: rusqlite::Error) -> Self {
        MigrateError::Sql(e)
    }
}

/// Upgrades the schema to [`SCHEMA_VERSION`] in one transaction.
pub(crate) fn migrate(conn: &mut Connection) -> Result<(), MigrateError> {
    let current: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if current > SCHEMA_VERSION {
        return Err(MigrateError::TooNew(current));
    }
    if current == SCHEMA_VERSION {
        return Ok(());
    }
    let tx = conn.transaction()?;
    let start = usize::try_from(current).unwrap_or(0);
    for sql in MIGRATIONS.iter().skip(start) {
        tx.execute_batch(sql)?;
    }
    tx.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}"))?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_count_matches_version() {
        assert_eq!(MIGRATIONS.len(), SCHEMA_VERSION as usize);
    }
}
