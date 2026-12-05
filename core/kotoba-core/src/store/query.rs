//! SQL builders for the card queries and the offline word list (port of `cardWhere`,
//! `cardQuerySql` and `listWords` of the Expo client's sqliteStore.ts).

use rusqlite::types::Value;

use crate::model::{JlptLevel, WordSort, WordStatus};

use super::types::{
    CardFilter, CardQuery, CardQueryKind, CardSubject, DEFAULT_WORD_PAGE, LocalWordFilter,
};
use super::write::placeholders;

/// Statuses reviewed when a filter does not say (`['learning']`).
pub const DEFAULT_WORD_STATUSES: [WordStatus; 1] = [WordStatus::Learning];

/// A built statement with its positional parameters.
#[derive(Debug)]
pub(crate) struct Sql {
    pub sql: String,
    pub params: Vec<Value>,
}

fn text(s: &str) -> Value {
    Value::Text(s.to_owned())
}

/// `column = ?`, or for `Beyond` "beyond or no level".
fn level_clause(level: JlptLevel, column: &str, params: &mut Vec<Value>) -> String {
    if level == JlptLevel::Beyond {
        format!("({column} = 'beyond' OR {column} IS NULL)")
    } else {
        params.push(text(level.as_str()));
        format!("{column} = ?")
    }
}

/// `column IN (...)`; an empty list never matches.
fn status_clause(statuses: &[WordStatus], column: &str, params: &mut Vec<Value>) -> String {
    if statuses.is_empty() {
        return "0".to_owned();
    }
    params.extend(statuses.iter().map(|s| text(s.as_str())));
    format!("{column} IN ({})", placeholders(statuses.len()))
}

fn card_where(f: &CardFilter, params: &mut Vec<Value>) -> Vec<String> {
    let mut clauses = vec!["c.suspended = 0".to_owned()];
    let statuses: &[WordStatus] = f.word_statuses.as_deref().unwrap_or(&DEFAULT_WORD_STATUSES);
    if let Some(types) = f.types.as_ref().filter(|t| !t.is_empty()) {
        clauses.push(format!("c.type IN ({})", placeholders(types.len())));
        params.extend(types.iter().map(|t| text(t.as_str())));
    }
    let mut subjects: Vec<String> = Vec::with_capacity(2);
    let allowed = f.subjects();
    if allowed.contains(&CardSubject::Word) {
        let mut w =
            vec!["c.word_id IS NOT NULL".to_owned(), status_clause(statuses, "w.status", params)];
        if let Some(pos) = f.pos {
            w.push("w.pos = ?".to_owned());
            params.push(text(pos.as_str()));
        }
        if let Some(level) = f.level {
            w.push(level_clause(level, "w.level", params));
        }
        if let Some(tag) = &f.tag {
            w.push(
                "EXISTS (SELECT 1 FROM word_tags t WHERE t.word_id = w.id AND t.tag = ?)"
                    .to_owned(),
            );
            params.push(text(tag));
        }
        if let Some(source_id) = f.source_id {
            w.push(
                "EXISTS (SELECT 1 FROM examples e WHERE e.word_id = w.id AND e.source_id = ?)"
                    .to_owned(),
            );
            params.push(Value::Integer(source_id));
        }
        subjects.push(format!("({})", w.join(" AND ")));
    }
    // pos/tag describe words, so they exclude grammar cards (`subjects()` applies that rule).
    if allowed.contains(&CardSubject::Grammar) {
        let mut g = vec![
            "c.user_grammar_id IS NOT NULL".to_owned(),
            status_clause(statuses, "g.status", params),
        ];
        if let Some(level) = f.level {
            g.push(level_clause(level, "gp.level", params));
        }
        if let Some(source_id) = f.source_id {
            g.push(
                "EXISTS (SELECT 1 FROM grammar_examples ge WHERE ge.user_grammar_id = g.id AND ge.source_id = ?)"
                    .to_owned(),
            );
            params.push(Value::Integer(source_id));
        }
        subjects.push(format!("({})", g.join(" AND ")));
    }
    clauses.push(if subjects.is_empty() {
        "0".to_owned()
    } else {
        format!("({})", subjects.join(" OR "))
    });
    clauses
}

/// Builds the card query; `count` selects `COUNT(*)` (no order, no limit) instead of the rows.
pub(crate) fn card_query(q: &CardQuery, count: bool) -> Sql {
    let mut params = Vec::new();
    let mut clauses = card_where(&q.filter, &mut params);
    let order = match q.kind {
        CardQueryKind::Due { due_before_ms } => {
            clauses.push("c.state != 0".to_owned());
            clauses.push("c.due_ms <= ?".to_owned());
            params.push(Value::Integer(due_before_ms));
            "c.due_ms ASC, c.id ASC"
        }
        CardQueryKind::New => {
            clauses.push("c.state = 0".to_owned());
            "c.id ASC"
        }
    };
    // Must match `Cached for Card` (data, stability, difficulty).
    let select = if count { "COUNT(*)" } else { "c.data, c.stability, c.difficulty" };
    let mut sql = format!(
        "SELECT {select} FROM cards c
           LEFT JOIN words w ON w.id = c.word_id
           LEFT JOIN user_grammar g ON g.id = c.user_grammar_id
           LEFT JOIN grammar_points gp ON gp.id = g.grammar_id
         WHERE {}",
        clauses.join(" AND ")
    );
    if !count {
        sql.push_str(" ORDER BY ");
        sql.push_str(order);
        if let Some(limit) = q.limit {
            sql.push_str(" LIMIT ?");
            params.push(Value::Integer(i64::from(limit)));
        }
    }
    Sql { sql, params }
}

/// Escapes `%`, `_` and `\` for a `LIKE ... ESCAPE '\'` pattern.
fn like_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for ch in s.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Builds the offline word list query.
pub(crate) fn word_list(f: &LocalWordFilter) -> Sql {
    let mut clauses: Vec<String> = Vec::new();
    let mut params = Vec::new();
    if let Some(pos) = f.pos {
        clauses.push("w.pos = ?".to_owned());
        params.push(text(pos.as_str()));
    }
    if let Some(level) = f.level {
        clauses.push(level_clause(level, "w.level", &mut params));
    }
    if let Some(status) = f.status {
        clauses.push("w.status = ?".to_owned());
        params.push(text(status.as_str()));
    }
    if let Some(tag) = &f.tag {
        clauses.push(
            "EXISTS (SELECT 1 FROM word_tags t WHERE t.word_id = w.id AND t.tag = ?)".to_owned(),
        );
        params.push(text(tag));
    }
    if let Some(source_id) = f.source_id {
        clauses.push(
            "EXISTS (SELECT 1 FROM examples e WHERE e.word_id = w.id AND e.source_id = ?)"
                .to_owned(),
        );
        params.push(Value::Integer(source_id));
    }
    if let Some(q) = f.q.as_deref().filter(|q| !q.is_empty()) {
        clauses.push("(w.lemma LIKE ? ESCAPE '\\' OR w.reading LIKE ? ESCAPE '\\')".to_owned());
        let pattern = format!("%{}%", like_escape(q));
        params.push(Value::Text(pattern.clone()));
        params.push(Value::Text(pattern));
    }
    let order = match f.sort.unwrap_or(WordSort::Recent) {
        WordSort::Kana => "w.reading ASC, w.id ASC",
        WordSort::Difficulty => "COALESCE(w.difficulty_score, 101) ASC, w.reading ASC, w.id ASC",
        WordSort::Recent => "w.created_at DESC, w.id DESC",
    };
    let filter =
        if clauses.is_empty() { String::new() } else { format!("WHERE {}", clauses.join(" AND ")) };
    let sql = format!("SELECT w.data FROM words w {filter} ORDER BY {order} LIMIT ? OFFSET ?");
    params.push(Value::Integer(i64::from(f.limit.unwrap_or(DEFAULT_WORD_PAGE))));
    params.push(Value::Integer(i64::from(f.offset.unwrap_or(0))));
    Sql { sql, params }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_like_wildcards() {
        assert_eq!(like_escape("a%b_c\\d"), "a\\%b\\_c\\\\d");
        assert_eq!(like_escape("食べる"), "食べる");
    }

    #[test]
    fn pos_excludes_grammar_branch() {
        let f = CardFilter { pos: Some(crate::model::PosCategory::Verb), ..Default::default() };
        let q = card_query(&CardQuery::new_cards(f, None), true);
        assert!(!q.sql.contains("user_grammar_id IS NOT NULL"));
    }
}
