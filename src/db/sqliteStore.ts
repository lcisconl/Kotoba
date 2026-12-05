import type { Card, Example, GrammarExample, GrammarPoint, LibraryWordStatus, UserGrammar, Word } from '@/api/types';
import { chunks, openSqlite, parseJson, placeholders, writeTransaction, type Db } from '@/db/database';
import type {
  ApplySyncInput,
  ApplySyncResult,
  CardFilter,
  CardSubject,
  CardQuery,
  LocalStore,
  LocalWordFilter,
  PendingReview,
  ReviewHistoryEntry,
} from '@/db/types';

type DataRow = { data: string };
type SqlParam = string | number | null;

const DEFAULT_WORD_STATUSES: readonly LibraryWordStatus[] = ['learning'];

// ---------------------------------------------------------------------------------------------
// Row writers (run inside a transaction)
// ---------------------------------------------------------------------------------------------

async function deleteWordRows(d: Db, id: number): Promise<void> {
  await d.runAsync('DELETE FROM words WHERE id = ?', id);
  await d.runAsync('DELETE FROM word_tags WHERE word_id = ?', id);
  await d.runAsync('DELETE FROM cards WHERE word_id = ?', id);
  await d.runAsync('DELETE FROM examples WHERE word_id = ?', id);
}

async function writeWords(d: Db, words: readonly Word[]): Promise<void> {
  for (const w of words) {
    if (w.deletedAt) {
      await deleteWordRows(d, w.id);
      continue;
    }
    await d.runAsync(
      `INSERT OR REPLACE INTO words (id, lemma, reading, pos, status, level, difficulty_score, created_at, updated_at, data)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
      w.id,
      w.lemma,
      w.reading,
      w.pos,
      w.status,
      w.level,
      w.difficultyScore,
      w.createdAt,
      w.updatedAt,
      JSON.stringify(w),
    );
    await d.runAsync('DELETE FROM word_tags WHERE word_id = ?', w.id);
    for (const tag of new Set(w.tags)) {
      await d.runAsync('INSERT OR IGNORE INTO word_tags (word_id, tag) VALUES (?, ?)', w.id, tag);
    }
  }
}

async function writeExamples(d: Db, examples: readonly Example[]): Promise<void> {
  for (const e of examples) {
    if (e.deletedAt) {
      await d.runAsync('DELETE FROM examples WHERE id = ?', e.id);
      continue;
    }
    await d.runAsync(
      'INSERT OR REPLACE INTO examples (id, word_id, source_id, updated_at, data) VALUES (?, ?, ?, ?, ?)',
      e.id,
      e.wordId,
      e.sourceId,
      e.updatedAt,
      JSON.stringify(e),
    );
  }
}

async function deleteUserGrammarRows(d: Db, id: number): Promise<void> {
  await d.runAsync('DELETE FROM user_grammar WHERE id = ?', id);
  await d.runAsync('DELETE FROM cards WHERE user_grammar_id = ?', id);
  await d.runAsync('DELETE FROM grammar_examples WHERE user_grammar_id = ?', id);
}

async function writeUserGrammar(d: Db, rows: readonly UserGrammar[]): Promise<void> {
  for (const g of rows) {
    if (g.deletedAt) {
      await deleteUserGrammarRows(d, g.id);
      continue;
    }
    await d.runAsync(
      'INSERT OR REPLACE INTO user_grammar (id, grammar_id, status, updated_at, data) VALUES (?, ?, ?, ?, ?)',
      g.id,
      g.grammarId,
      g.status,
      g.updatedAt,
      JSON.stringify(g),
    );
  }
}

async function writeGrammarPoints(d: Db, points: readonly GrammarPoint[]): Promise<void> {
  for (const p of points) {
    await d.runAsync('INSERT OR REPLACE INTO grammar_points (id, level, updated_at, data) VALUES (?, ?, ?, ?)', p.id, p.level, p.updatedAt, JSON.stringify(p));
  }
}

async function writeGrammarExamples(d: Db, rows: readonly GrammarExample[]): Promise<void> {
  for (const e of rows) {
    if (e.deletedAt) {
      await d.runAsync('DELETE FROM grammar_examples WHERE id = ?', e.id);
      continue;
    }
    await d.runAsync(
      'INSERT OR REPLACE INTO grammar_examples (id, user_grammar_id, source_id, updated_at, data) VALUES (?, ?, ?, ?, ?)',
      e.id,
      e.userGrammarId,
      e.sourceId,
      e.updatedAt,
      JSON.stringify(e),
    );
  }
}

async function writeCards(d: Db, cards: readonly Card[], skip?: ReadonlySet<number>): Promise<void> {
  for (const c of cards) {
    if (skip?.has(c.id)) continue;
    if (c.deletedAt) {
      await d.runAsync('DELETE FROM cards WHERE id = ?', c.id);
      continue;
    }
    const dueMs = Date.parse(c.dueAt);
    await d.runAsync(
      'INSERT OR REPLACE INTO cards (id, word_id, user_grammar_id, type, due_ms, state, suspended, updated_at, data) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)',
      c.id,
      c.wordId ?? null,
      c.userGrammarId ?? null,
      c.type,
      Number.isNaN(dueMs) ? 0 : dueMs,
      c.state,
      c.suspended ? 1 : 0,
      c.updatedAt,
      JSON.stringify(c),
    );
  }
}

async function writeState(d: Db, key: string, value: string | null): Promise<void> {
  if (value == null) await d.runAsync('DELETE FROM sync_state WHERE key = ?', key);
  else await d.runAsync('INSERT OR REPLACE INTO sync_state (key, value) VALUES (?, ?)', key, value);
}

// ---------------------------------------------------------------------------------------------
// Query builders
// ---------------------------------------------------------------------------------------------

function levelClause(level: string, column: string, params: SqlParam[]): string {
  if (level === 'beyond') return `(${column} = 'beyond' OR ${column} IS NULL)`;
  params.push(level);
  return `${column} = ?`;
}

function cardWhere(q: CardFilter, params: SqlParam[]): string[] {
  const where: string[] = ['c.suspended = 0'];
  const statuses = q.wordStatuses ?? DEFAULT_WORD_STATUSES;
  if (q.types && q.types.length > 0) {
    where.push(`c.type IN (${placeholders(q.types.length)})`);
    params.push(...q.types);
  }
  const subjects: string[] = [];
  if (q.subject !== 'grammar') {
    const w = ['c.word_id IS NOT NULL', `w.status IN (${placeholders(statuses.length)})`];
    params.push(...statuses);
    if (q.pos) {
      w.push('w.pos = ?');
      params.push(q.pos);
    }
    if (q.level) w.push(levelClause(q.level, 'w.level', params));
    if (q.tag) {
      w.push('EXISTS (SELECT 1 FROM word_tags t WHERE t.word_id = w.id AND t.tag = ?)');
      params.push(q.tag);
    }
    if (q.sourceId != null) {
      w.push('EXISTS (SELECT 1 FROM examples e WHERE e.word_id = w.id AND e.source_id = ?)');
      params.push(q.sourceId);
    }
    subjects.push(`(${w.join(' AND ')})`);
  }
  // pos/tag describe words, so they exclude grammar cards.
  if (q.subject !== 'word' && !q.pos && !q.tag) {
    const g = ['c.user_grammar_id IS NOT NULL', `g.status IN (${placeholders(statuses.length)})`];
    params.push(...statuses);
    if (q.level) g.push(levelClause(q.level, 'gp.level', params));
    if (q.sourceId != null) {
      g.push('EXISTS (SELECT 1 FROM grammar_examples ge WHERE ge.user_grammar_id = g.id AND ge.source_id = ?)');
      params.push(q.sourceId);
    }
    subjects.push(`(${g.join(' AND ')})`);
  }
  where.push(subjects.length > 0 ? `(${subjects.join(' OR ')})` : '0');
  return where;
}

function cardQuerySql(q: CardQuery, select: string): { sql: string; params: SqlParam[] } {
  const params: SqlParam[] = [];
  const where = cardWhere(q, params);
  let order: string;
  if (q.kind === 'due') {
    where.push('c.state != 0', 'c.due_ms <= ?');
    params.push(q.dueBeforeMs);
    order = 'c.due_ms ASC, c.id ASC';
  } else {
    where.push('c.state = 0');
    order = 'c.id ASC';
  }
  let sql = `SELECT ${select} FROM cards c
    LEFT JOIN words w ON w.id = c.word_id
    LEFT JOIN user_grammar g ON g.id = c.user_grammar_id
    LEFT JOIN grammar_points gp ON gp.id = g.grammar_id
    WHERE ${where.join(' AND ')}`;
  if (select !== 'COUNT(*) AS n') {
    sql += ` ORDER BY ${order}`;
    if (q.limit != null) {
      sql += ' LIMIT ?';
      params.push(q.limit);
    }
  }
  return { sql, params };
}

// ---------------------------------------------------------------------------------------------
// Store
// ---------------------------------------------------------------------------------------------

type HistoryRow = {
  client_id: string;
  card_id: number;
  word_id: number;
  subject: CardSubject;
  card_type: ReviewHistoryEntry['cardType'];
  rating: ReviewHistoryEntry['rating'];
  reviewed_at_ms: number;
  was_new: number;
  duration_ms: number | null;
};

type PendingRow = {
  client_id: string;
  card_id: number;
  rating: PendingReview['rating'];
  reviewed_at: string;
  duration_ms: number | null;
};

function toPending(r: PendingRow): PendingReview {
  const p: PendingReview = { clientId: r.client_id, cardId: r.card_id, rating: r.rating, reviewedAt: r.reviewed_at };
  if (r.duration_ms != null) p.durationMs = r.duration_ms;
  return p;
}

/** Opens SQLite and returns the store (rejects when SQLite cannot run here). */
export async function createSqliteStore(): Promise<LocalStore> {
  const db = await openSqlite();

  const store: LocalStore = {
    kind: 'sqlite',

    async upsertWords(words) {
      if (words.length === 0) return;
      await writeTransaction((d) => writeWords(d, words));
    },

    async getWord(id) {
      const row = await db.getFirstAsync<DataRow>('SELECT data FROM words WHERE id = ?', id);
      return row ? parseJson<Word>(row.data) : null;
    },

    async getWordsByIds(ids) {
      const map = new Map<number, Word>();
      for (const chunk of chunks([...new Set(ids)])) {
        const rows = await db.getAllAsync<DataRow>(`SELECT data FROM words WHERE id IN (${placeholders(chunk.length)})`, chunk);
        for (const r of rows) {
          const w = parseJson<Word>(r.data);
          map.set(w.id, w);
        }
      }
      return map;
    },

    async listWords(filter: LocalWordFilter = {}) {
      const where: string[] = [];
      const params: SqlParam[] = [];
      if (filter.pos) {
        where.push('w.pos = ?');
        params.push(filter.pos);
      }
      if (filter.level) where.push(levelClause(filter.level, 'w.level', params));
      if (filter.status) {
        where.push('w.status = ?');
        params.push(filter.status);
      }
      if (filter.tag) {
        where.push('EXISTS (SELECT 1 FROM word_tags t WHERE t.word_id = w.id AND t.tag = ?)');
        params.push(filter.tag);
      }
      if (filter.sourceId != null) {
        where.push('EXISTS (SELECT 1 FROM examples e WHERE e.word_id = w.id AND e.source_id = ?)');
        params.push(filter.sourceId);
      }
      if (filter.q) {
        where.push('(w.lemma LIKE ? OR w.reading LIKE ?)');
        params.push(`%${filter.q}%`, `%${filter.q}%`);
      }
      const order =
        filter.sort === 'kana'
          ? 'w.reading ASC, w.id ASC'
          : filter.sort === 'difficulty'
            ? 'COALESCE(w.difficulty_score, 101) ASC, w.reading ASC'
            : 'w.created_at DESC, w.id DESC';
      const sql = `SELECT w.data FROM words w ${where.length ? `WHERE ${where.join(' AND ')}` : ''} ORDER BY ${order} LIMIT ? OFFSET ?`;
      params.push(filter.limit ?? 50, filter.offset ?? 0);
      const rows = await db.getAllAsync<DataRow>(sql, params);
      return rows.map((r) => parseJson<Word>(r.data));
    },

    async listTags() {
      return db.getAllAsync<{ tag: string; count: number }>(
        'SELECT tag, COUNT(*) AS count FROM word_tags GROUP BY tag ORDER BY count DESC, tag ASC',
      );
    },

    async countWordsByStatus() {
      const rows = await db.getAllAsync<{ status: LibraryWordStatus; n: number }>('SELECT status, COUNT(*) AS n FROM words GROUP BY status');
      const result: Record<LibraryWordStatus, number> = { learning: 0, known: 0, ignored: 0 };
      for (const r of rows) result[r.status] = r.n;
      return result;
    },

    async removeWord(id) {
      await writeTransaction((d) => deleteWordRows(d, id));
    },

    async upsertExamples(examples) {
      if (examples.length === 0) return;
      await writeTransaction((d) => writeExamples(d, examples));
    },

    async getExamplesForWords(wordIds) {
      const map = new Map<number, Example[]>();
      for (const chunk of chunks([...new Set(wordIds)])) {
        const rows = await db.getAllAsync<DataRow>(
          `SELECT data FROM examples WHERE word_id IN (${placeholders(chunk.length)}) ORDER BY id ASC`,
          chunk,
        );
        for (const r of rows) {
          const e = parseJson<Example>(r.data);
          const list = map.get(e.wordId);
          if (list) list.push(e);
          else map.set(e.wordId, [e]);
        }
      }
      return map;
    },

    async removeExample(id) {
      await writeTransaction(async (d) => {
        await d.runAsync('DELETE FROM examples WHERE id = ?', id);
      });
    },

    async upsertCards(cards) {
      if (cards.length === 0) return;
      await writeTransaction((d) => writeCards(d, cards));
    },

    async getCard(id) {
      const row = await db.getFirstAsync<DataRow>('SELECT data FROM cards WHERE id = ?', id);
      return row ? parseJson<Card>(row.data) : null;
    },

    async getCardsForWord(wordId) {
      const rows = await db.getAllAsync<DataRow>('SELECT data FROM cards WHERE word_id = ? ORDER BY id ASC', wordId);
      return rows.map((r) => parseJson<Card>(r.data));
    },

    async queryCards(query) {
      const { sql, params } = cardQuerySql(query, 'c.data AS data');
      const rows = await db.getAllAsync<DataRow>(sql, params);
      return rows.map((r) => parseJson<Card>(r.data));
    },

    async countCards(query) {
      const { sql, params } = cardQuerySql(query, 'COUNT(*) AS n');
      const row = await db.getFirstAsync<{ n: number }>(sql, params);
      return row?.n ?? 0;
    },

    async upsertUserGrammar(rows) {
      if (rows.length === 0) return;
      await writeTransaction((d) => writeUserGrammar(d, rows));
    },

    async upsertGrammarPoints(points) {
      if (points.length === 0) return;
      await writeTransaction((d) => writeGrammarPoints(d, points));
    },

    async upsertGrammarExamples(rows) {
      if (rows.length === 0) return;
      await writeTransaction((d) => writeGrammarExamples(d, rows));
    },

    async getUserGrammarByIds(ids) {
      const map = new Map<number, UserGrammar>();
      for (const chunk of chunks([...new Set(ids)])) {
        const rows = await db.getAllAsync<DataRow>(`SELECT data FROM user_grammar WHERE id IN (${placeholders(chunk.length)})`, chunk);
        for (const r of rows) {
          const g = parseJson<UserGrammar>(r.data);
          map.set(g.id, g);
        }
      }
      return map;
    },

    async getGrammarPointsByIds(ids) {
      const map = new Map<number, GrammarPoint>();
      for (const chunk of chunks([...new Set(ids)])) {
        const rows = await db.getAllAsync<DataRow>(`SELECT data FROM grammar_points WHERE id IN (${placeholders(chunk.length)})`, chunk);
        for (const r of rows) {
          const p = parseJson<GrammarPoint>(r.data);
          map.set(p.id, p);
        }
      }
      return map;
    },

    async getGrammarExamplesFor(userGrammarIds) {
      const map = new Map<number, GrammarExample[]>();
      for (const chunk of chunks([...new Set(userGrammarIds)])) {
        const rows = await db.getAllAsync<DataRow>(
          `SELECT data FROM grammar_examples WHERE user_grammar_id IN (${placeholders(chunk.length)}) ORDER BY id ASC`,
          chunk,
        );
        for (const r of rows) {
          const e = parseJson<GrammarExample>(r.data);
          const list = map.get(e.userGrammarId);
          if (list) list.push(e);
          else map.set(e.userGrammarId, [e]);
        }
      }
      return map;
    },

    async removeUserGrammar(id) {
      await writeTransaction((d) => deleteUserGrammarRows(d, id));
    },

    async applyLocalReview({ card, review, history }) {
      await writeTransaction(async (d) => {
        await writeCards(d, [card]);
        const seqRow = await d.getFirstAsync<{ seq: number | null }>('SELECT MAX(seq) AS seq FROM pending_reviews');
        await d.runAsync(
          'INSERT OR REPLACE INTO pending_reviews (client_id, card_id, rating, reviewed_at, duration_ms, seq) VALUES (?, ?, ?, ?, ?, ?)',
          review.clientId,
          review.cardId,
          review.rating,
          review.reviewedAt,
          review.durationMs ?? null,
          (seqRow?.seq ?? 0) + 1,
        );
        await d.runAsync(
          `INSERT OR REPLACE INTO review_history (client_id, card_id, word_id, card_type, rating, reviewed_at_ms, was_new, duration_ms, subject)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)`,
          history.clientId,
          history.cardId,
          history.wordId ?? 0,
          history.cardType,
          history.rating,
          history.reviewedAtMs,
          history.wasNew ? 1 : 0,
          history.durationMs,
          history.wordId == null ? 'grammar' : 'word',
        );
      });
    },

    async undoLocalReview({ clientId, previousCard }) {
      return writeTransaction(async (d) => {
        const row = await d.getFirstAsync<{ client_id: string }>('SELECT client_id FROM pending_reviews WHERE client_id = ?', clientId);
        if (!row) return false;
        await d.runAsync('DELETE FROM pending_reviews WHERE client_id = ?', clientId);
        await d.runAsync('DELETE FROM review_history WHERE client_id = ?', clientId);
        await writeCards(d, [previousCard]);
        return true;
      });
    },

    async listPendingReviews(limit) {
      const rows = await db.getAllAsync<PendingRow>(
        `SELECT client_id, card_id, rating, reviewed_at, duration_ms FROM pending_reviews ORDER BY seq ASC${limit != null ? ' LIMIT ?' : ''}`,
        limit != null ? [limit] : [],
      );
      return rows.map(toPending);
    },

    async countPendingReviews() {
      const row = await db.getFirstAsync<{ n: number }>('SELECT COUNT(*) AS n FROM pending_reviews');
      return row?.n ?? 0;
    },

    async deletePendingReviews(clientIds) {
      if (clientIds.length === 0) return;
      await writeTransaction(async (d) => {
        for (const chunk of chunks([...clientIds])) {
          await d.runAsync(`DELETE FROM pending_reviews WHERE client_id IN (${placeholders(chunk.length)})`, chunk);
        }
      });
    },

    async countNewCardsReviewedSince(sinceMs, subject) {
      const row = await db.getFirstAsync<{ n: number }>(
        `SELECT COUNT(DISTINCT card_id) AS n FROM review_history WHERE was_new = 1 AND reviewed_at_ms >= ?${subject ? ' AND subject = ?' : ''}`,
        subject ? [sinceMs, subject] : [sinceMs],
      );
      return row?.n ?? 0;
    },

    async listHistorySince(sinceMs) {
      const rows = await db.getAllAsync<HistoryRow>(
        'SELECT * FROM review_history WHERE reviewed_at_ms >= ? ORDER BY reviewed_at_ms ASC',
        sinceMs,
      );
      return rows.map((r) => ({
        clientId: r.client_id,
        cardId: r.card_id,
        wordId: r.subject === 'grammar' ? null : r.word_id,
        cardType: r.card_type,
        rating: r.rating,
        reviewedAtMs: r.reviewed_at_ms,
        wasNew: r.was_new === 1,
        durationMs: r.duration_ms,
      }));
    },

    async applySync(input: ApplySyncInput): Promise<ApplySyncResult> {
      return writeTransaction(async (d) => {
        for (const chunk of chunks([...input.accepted])) {
          await d.runAsync(`DELETE FROM pending_reviews WHERE client_id IN (${placeholders(chunk.length)})`, chunk);
        }
        // Cards with reviews still queued keep their local scheduling; the server returns them
        // again once those reviews are accepted.
        const pendingRows = await d.getAllAsync<{ card_id: number }>('SELECT DISTINCT card_id FROM pending_reviews');
        const skip = new Set(pendingRows.map((r) => r.card_id));
        if (input.full) {
          await d.execAsync(
            'DELETE FROM words; DELETE FROM word_tags; DELETE FROM examples; DELETE FROM user_grammar; DELETE FROM grammar_examples; DELETE FROM grammar_points;',
          );
          if (skip.size > 0) {
            await d.runAsync(`DELETE FROM cards WHERE id NOT IN (${placeholders(skip.size)})`, [...skip]);
          } else {
            await d.execAsync('DELETE FROM cards;');
          }
        }
        await writeWords(d, input.words);
        await writeExamples(d, input.examples);
        await writeGrammarPoints(d, input.grammarPoints ?? []);
        await writeUserGrammar(d, input.userGrammar ?? []);
        await writeGrammarExamples(d, input.grammarExamples ?? []);
        await writeCards(d, input.cards, skip);
        for (const [key, value] of Object.entries(input.state)) await writeState(d, key, value);
        return { skippedCardIds: input.cards.filter((c) => skip.has(c.id)).map((c) => c.id) };
      });
    },

    async getState(key) {
      const row = await db.getFirstAsync<{ value: string }>('SELECT value FROM sync_state WHERE key = ?', key);
      return row?.value ?? null;
    },

    async setState(key, value) {
      await writeTransaction((d) => writeState(d, key, value));
    },

    async reset() {
      await writeTransaction(async (d) => {
        await d.execAsync(`
          DELETE FROM words;
          DELETE FROM word_tags;
          DELETE FROM examples;
          DELETE FROM cards;
          DELETE FROM user_grammar;
          DELETE FROM grammar_points;
          DELETE FROM grammar_examples;
          DELETE FROM pending_reviews;
          DELETE FROM review_history;
          DELETE FROM sync_state;
        `);
      });
    },
  };

  return store;
}
