import * as SQLite from 'expo-sqlite';
import { Platform } from 'react-native';

/**
 * SQLite connection (expo-sqlite) + migrations. App code should use the repository facade in
 * '@/db' instead of this module.
 *
 * - `openSqlite()` opens the database once and runs migrations.
 * - `writeTransaction()` serialises transactions on the single connection.
 * - On web, expo-sqlite needs SharedArrayBuffer, i.e. a cross-origin isolated page (COOP/COEP
 *   headers, secure context). When unavailable `openSqlite()` rejects and '@/db' falls back to
 *   the in-memory store.
 */

export const DB_NAME = 'kotoba.db';
export const SCHEMA_VERSION = 3;

export type Db = SQLite.SQLiteDatabase;

let dbPromise: Promise<Db> | null = null;
let writeChain: Promise<unknown> = Promise.resolve();

const MIGRATIONS: Record<number, string> = {
  1: `
    CREATE TABLE IF NOT EXISTS words (
      id INTEGER PRIMARY KEY NOT NULL,
      lemma TEXT NOT NULL,
      reading TEXT NOT NULL,
      pos TEXT NOT NULL,
      status TEXT NOT NULL,
      level TEXT,
      difficulty_score REAL,
      created_at TEXT NOT NULL,
      updated_at TEXT NOT NULL,
      data TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_words_status ON words(status);
    CREATE INDEX IF NOT EXISTS idx_words_pos ON words(pos);
    CREATE INDEX IF NOT EXISTS idx_words_level ON words(level);

    CREATE TABLE IF NOT EXISTS word_tags (
      word_id INTEGER NOT NULL,
      tag TEXT NOT NULL,
      PRIMARY KEY (word_id, tag)
    );
    CREATE INDEX IF NOT EXISTS idx_word_tags_tag ON word_tags(tag);

    CREATE TABLE IF NOT EXISTS examples (
      id INTEGER PRIMARY KEY NOT NULL,
      word_id INTEGER NOT NULL,
      source_id INTEGER,
      updated_at TEXT NOT NULL,
      data TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_examples_word ON examples(word_id);
    CREATE INDEX IF NOT EXISTS idx_examples_source ON examples(source_id);

    CREATE TABLE IF NOT EXISTS cards (
      id INTEGER PRIMARY KEY NOT NULL,
      word_id INTEGER NOT NULL,
      type TEXT NOT NULL,
      due_ms INTEGER NOT NULL,
      state INTEGER NOT NULL,
      suspended INTEGER NOT NULL DEFAULT 0,
      updated_at TEXT NOT NULL,
      data TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_cards_due ON cards(state, due_ms);
    CREATE INDEX IF NOT EXISTS idx_cards_word ON cards(word_id);

    CREATE TABLE IF NOT EXISTS pending_reviews (
      client_id TEXT PRIMARY KEY NOT NULL,
      card_id INTEGER NOT NULL,
      rating INTEGER NOT NULL,
      reviewed_at TEXT NOT NULL,
      duration_ms INTEGER,
      seq INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_pending_reviews_card ON pending_reviews(card_id);
    CREATE INDEX IF NOT EXISTS idx_pending_reviews_seq ON pending_reviews(seq);

    CREATE TABLE IF NOT EXISTS review_history (
      client_id TEXT PRIMARY KEY NOT NULL,
      card_id INTEGER NOT NULL,
      word_id INTEGER NOT NULL,
      card_type TEXT NOT NULL,
      rating INTEGER NOT NULL,
      reviewed_at_ms INTEGER NOT NULL,
      was_new INTEGER NOT NULL,
      duration_ms INTEGER
    );
    CREATE INDEX IF NOT EXISTS idx_review_history_time ON review_history(reviewed_at_ms);

    CREATE TABLE IF NOT EXISTS sync_state (
      key TEXT PRIMARY KEY NOT NULL,
      value TEXT NOT NULL
    );
  `,
  // v2: cards moved to the ts-fsrs 6.0.1 shape (dueAt, lastReviewAt, learningStep,
  // scheduleStatus). Cached cards in the old shape are dropped and the next sync downloads
  // everything again. Pending reviews are kept: they only reference card ids.
  2: `
    DELETE FROM cards;
    DELETE FROM sync_state WHERE key = 'since';
  `,
  // v3: grammar. Cards belong to a word or to a library grammar point (word_id becomes nullable,
  // so the cached cards are rebuilt by a full download); the history records which kind it was.
  3: `
    DROP TABLE IF EXISTS cards;
    CREATE TABLE cards (
      id INTEGER PRIMARY KEY NOT NULL,
      word_id INTEGER,
      user_grammar_id INTEGER,
      type TEXT NOT NULL,
      due_ms INTEGER NOT NULL,
      state INTEGER NOT NULL,
      suspended INTEGER NOT NULL DEFAULT 0,
      updated_at TEXT NOT NULL,
      data TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_cards_due ON cards(state, due_ms);
    CREATE INDEX IF NOT EXISTS idx_cards_word ON cards(word_id);
    CREATE INDEX IF NOT EXISTS idx_cards_grammar ON cards(user_grammar_id);

    CREATE TABLE IF NOT EXISTS user_grammar (
      id INTEGER PRIMARY KEY NOT NULL,
      grammar_id INTEGER NOT NULL,
      status TEXT NOT NULL,
      updated_at TEXT NOT NULL,
      data TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_user_grammar_point ON user_grammar(grammar_id);

    CREATE TABLE IF NOT EXISTS grammar_points (
      id INTEGER PRIMARY KEY NOT NULL,
      level TEXT NOT NULL,
      updated_at TEXT NOT NULL,
      data TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS grammar_examples (
      id INTEGER PRIMARY KEY NOT NULL,
      user_grammar_id INTEGER NOT NULL,
      source_id INTEGER,
      updated_at TEXT NOT NULL,
      data TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_grammar_examples_owner ON grammar_examples(user_grammar_id);

    ALTER TABLE review_history ADD COLUMN subject TEXT NOT NULL DEFAULT 'word';
    DELETE FROM sync_state WHERE key = 'since';
  `,
};

async function migrate(db: Db): Promise<void> {
  const row = await db.getFirstAsync<{ user_version: number }>('PRAGMA user_version');
  const current = row?.user_version ?? 0;
  if (current > SCHEMA_VERSION) {
    throw new Error(`Local database schema v${current} is newer than this app (v${SCHEMA_VERSION})`);
  }
  if (current === SCHEMA_VERSION) return;
  await db.withTransactionAsync(async () => {
    for (let v = current + 1; v <= SCHEMA_VERSION; v++) {
      const sql = MIGRATIONS[v];
      if (sql) await db.execAsync(sql);
    }
    await db.execAsync(`PRAGMA user_version = ${SCHEMA_VERSION}`);
  });
}

function sharedArrayBufferAvailable(): boolean {
  return typeof SharedArrayBuffer !== 'undefined';
}

async function open(): Promise<Db> {
  if (Platform.OS === 'web' && !sharedArrayBufferAvailable()) {
    throw new Error('db_unavailable');
  }
  const db = await SQLite.openDatabaseAsync(DB_NAME);
  if (Platform.OS !== 'web') {
    await db.execAsync('PRAGMA journal_mode = WAL;');
  }
  await migrate(db);
  return db;
}

/** Opens (once) and returns the migrated database. Rejects when SQLite is unavailable. */
export function openSqlite(): Promise<Db> {
  if (!dbPromise) {
    dbPromise = open().catch((e: unknown) => {
      dbPromise = null;
      throw e;
    });
  }
  return dbPromise;
}

/**
 * Runs `fn` inside a transaction. Transactions are queued so that only one is open at a time.
 * Never call writeTransaction from inside another writeTransaction (it would deadlock).
 */
export function writeTransaction<T>(fn: (db: Db) => Promise<T>): Promise<T> {
  const run = async (): Promise<T> => {
    const db = await openSqlite();
    let result: { value: T } | null = null;
    await db.withTransactionAsync(async () => {
      result = { value: await fn(db) };
    });
    if (!result) throw new Error('transaction produced no result');
    return (result as { value: T }).value;
  };
  const p = writeChain.then(run, run);
  writeChain = p.catch(() => undefined);
  return p;
}

/** JSON.parse with a typed result; used for the `data` columns. */
export function parseJson<T>(raw: string): T {
  return JSON.parse(raw) as T;
}

/** `?, ?, ?` placeholder list for IN clauses. */
export function placeholders(n: number): string {
  return Array.from({ length: n }, () => '?').join(', ');
}

/** Splits ids into chunks below SQLite's bound-variable limit. */
export function chunks<T>(items: readonly T[], size = 500): T[][] {
  const out: T[][] = [];
  for (let i = 0; i < items.length; i += size) out.push(items.slice(i, i + size));
  return out;
}
