//! Unit tests of the store (file databases in temp dirs, plus in-memory ones).

use super::*;
use crate::model::time::parse_iso_ms;
use crate::model::{
    CardState, CardType, GrammarText, JlptLevel, Meaning, MeaningSource, PosCategory,
    ScheduleStatus, Span, SyncReview, WordSort, WordStatus,
};

const T0: i64 = 1_796_400_000_000; // 2026-12-04T15:20:00Z

fn mem() -> StoreConn {
    StoreConn::open_in_memory().expect("open in-memory store")
}

fn word(id: i64, lemma: &str, reading: &str) -> Word {
    Word {
        id,
        lemma: lemma.into(),
        reading: reading.into(),
        pos: PosCategory::Noun,
        verb_class: None,
        suru: false,
        jmdict_id: None,
        status: WordStatus::Learning,
        tags: vec![],
        custom_meaning: None,
        mnemonic: None,
        meaning: Meaning {
            source: MeaningSource::Tomoshi,
            zh: vec!["意思".into()],
            pending: false,
        },
        level: Some(JlptLevel::N3),
        level_estimated: false,
        difficulty_score: Some(50.0),
        pitch: None,
        created_at: T0 + id,
        updated_at: T0 + id,
        deleted_at: None,
    }
}

fn example(id: i64, word_id: i64, source_id: Option<i64>) -> Example {
    Example {
        id,
        word_id,
        text: "猫が好きです。".into(),
        surface: "猫".into(),
        start: 0,
        end: 1,
        translation: None,
        translation_source: None,
        translation_pending: false,
        source_id,
        updated_at: T0,
        deleted_at: None,
    }
}

fn card(id: i64, word_id: Option<i64>, user_grammar_id: Option<i64>, card_type: CardType) -> Card {
    Card {
        id,
        card_type,
        word_id,
        user_grammar_id,
        due_at: T0,
        last_review_at: None,
        stability: 0.0,
        difficulty: 0.0,
        state: CardState::New,
        schedule_status: ScheduleStatus::New,
        learning_step: 0,
        scheduled_days: 0,
        reps: 0,
        lapses: 0,
        suspended: false,
        updated_at: T0,
        deleted_at: None,
    }
}

fn word_card(id: i64, word_id: i64) -> Card {
    card(id, Some(word_id), None, CardType::Recognition)
}

fn grammar_card(id: i64, ug: i64) -> Card {
    card(id, None, Some(ug), CardType::GrammarUsage)
}

fn due(mut c: Card, due_at: i64) -> Card {
    c.state = CardState::Review;
    c.schedule_status = ScheduleStatus::Review;
    c.due_at = due_at;
    c.reps = 1;
    c
}

fn user_grammar(id: i64, grammar_id: i64) -> UserGrammar {
    UserGrammar {
        id,
        grammar_id,
        status: WordStatus::Learning,
        note: None,
        created_at: T0,
        updated_at: T0,
        deleted_at: None,
    }
}

fn grammar_point(id: i64, level: JlptLevel) -> GrammarPoint {
    GrammarPoint {
        id,
        level,
        pattern: "～ことだ".into(),
        romaji: None,
        meaning: GrammarText { zh: Some("应该".into()), en: None },
        explanation: GrammarText::default(),
        formation: GrammarText::default(),
        zh_pending: false,
        examples: vec![],
        detectable: true,
        updated_at: T0,
    }
}

fn grammar_example(id: i64, ug: i64, source_id: Option<i64>) -> GrammarExample {
    GrammarExample {
        id,
        user_grammar_id: ug,
        text: "毎日運動することだ。".into(),
        spans: vec![Span { start: 6, end: 9 }],
        translation: None,
        translation_source: None,
        translation_pending: false,
        source_id,
        updated_at: T0,
        deleted_at: None,
    }
}

fn local_review(
    c: &Card,
    client_id: &str,
    at: i64,
    rating: ReviewRating,
    was_new: bool,
) -> LocalReview {
    let mut next = c.clone();
    next.state = CardState::Learning;
    next.schedule_status = ScheduleStatus::Learning;
    next.due_at = at + 600_000;
    next.last_review_at = Some(at);
    next.reps += 1;
    LocalReview {
        card: next,
        review: SyncReview {
            client_id: client_id.into(),
            card_id: c.id,
            rating,
            reviewed_at: at,
            duration_ms: Some(4200),
        },
        history: ReviewHistoryEntry {
            client_id: client_id.into(),
            card_id: c.id,
            word_id: c.word_id,
            user_grammar_id: c.user_grammar_id,
            card_type: c.card_type,
            rating,
            reviewed_at_ms: at,
            was_new,
            duration_ms: Some(4200),
        },
    }
}

fn ids<T>(rows: &[T], id: impl Fn(&T) -> i64) -> Vec<i64> {
    rows.iter().map(id).collect()
}

fn card_ids(rows: &[Card]) -> Vec<i64> {
    ids(rows, |c| c.id)
}

fn word_ids(rows: &[Word]) -> Vec<i64> {
    ids(rows, |w| w.id)
}

fn new_q(filter: CardFilter) -> CardQuery {
    CardQuery::new_cards(filter, None)
}

fn due_q(filter: CardFilter, before: i64) -> CardQuery {
    CardQuery::due(filter, before, None)
}

// =============================================================================================
// Schema
// =============================================================================================

#[test]
fn file_database_uses_wal_and_schema_version() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join(DB_FILE_NAME);
    {
        let mut s = StoreConn::open(&path).unwrap();
        s.upsert_words(&[word(1, "猫", "ねこ")]).unwrap();
        let mode: String = s.conn.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
        assert_eq!(mode.to_lowercase(), "wal");
        let v: i32 = s.conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, SCHEMA_VERSION);
    }
    // Reopening keeps the data and does not re-run migrations.
    let s = StoreConn::open(&path).unwrap();
    assert_eq!(s.get_word(1).unwrap().map(|w| w.lemma), Some("猫".to_string()));
}

#[test]
fn newer_schema_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DB_FILE_NAME);
    {
        let c = Connection::open(&path).unwrap();
        c.execute_batch("PRAGMA user_version = 99").unwrap();
    }
    match StoreConn::open(&path) {
        Err(CoreError::Storage { reason }) => assert!(reason.contains("v99"), "{reason}"),
        other => panic!("expected storage error, got {other:?}"),
    }
}

#[test]
fn corrupt_json_is_a_storage_error_not_a_panic() {
    let mut s = mem();
    s.upsert_words(&[word(1, "猫", "ねこ")]).unwrap();
    s.conn.execute("UPDATE words SET data = '{broken' WHERE id = 1", []).unwrap();
    assert!(matches!(s.get_word(1), Err(CoreError::Storage { .. })));
}

// =============================================================================================
// Words
// =============================================================================================

#[test]
fn word_round_trip_and_soft_delete_cascades() {
    let mut s = mem();
    let mut w = word(1, "猫", "ねこ");
    w.tags = vec!["animal".into(), "animal".into(), "pet".into()];
    w.pitch = Some(vec![1]);
    s.upsert_words(&[w.clone(), word(2, "犬", "いぬ")]).unwrap();
    s.upsert_examples(&[example(10, 1, Some(5)), example(11, 2, None)]).unwrap();
    s.upsert_cards(&[word_card(100, 1), word_card(101, 2)]).unwrap();

    assert_eq!(s.get_word(1).unwrap(), Some(w.clone()));
    assert_eq!(s.get_word(99).unwrap(), None);
    let tags = s.list_tags().unwrap();
    assert_eq!(
        tags,
        vec![TagCount { tag: "animal".into(), count: 1 }, TagCount { tag: "pet".into(), count: 1 }]
    );

    let mut gone = w.clone();
    gone.deleted_at = Some(T0 + 5);
    s.upsert_words(&[gone]).unwrap();
    assert_eq!(s.get_word(1).unwrap(), None);
    assert!(s.get_cards_for_word(1).unwrap().is_empty());
    assert!(s.get_examples_for_words(&[1]).unwrap().is_empty());
    assert!(s.list_tags().unwrap().is_empty());
    // The other word is untouched.
    assert_eq!(s.get_cards_for_word(2).unwrap().len(), 1);
}

#[test]
fn retagging_replaces_tags() {
    let mut s = mem();
    let mut w = word(1, "猫", "ねこ");
    w.tags = vec!["a".into()];
    s.upsert_words(std::slice::from_ref(&w)).unwrap();
    w.tags = vec!["b".into()];
    s.upsert_words(&[w]).unwrap();
    assert_eq!(s.list_tags().unwrap(), vec![TagCount { tag: "b".into(), count: 1 }]);
}

#[test]
fn remove_word_cascades() {
    let mut s = mem();
    s.upsert_words(&[word(1, "猫", "ねこ")]).unwrap();
    s.upsert_examples(&[example(10, 1, None)]).unwrap();
    s.upsert_cards(&[word_card(100, 1)]).unwrap();
    s.remove_word(1).unwrap();
    assert_eq!(s.get_word(1).unwrap(), None);
    assert_eq!(s.get_card(100).unwrap(), None);
    assert!(s.get_examples_for_words(&[1]).unwrap().is_empty());
}

#[test]
fn words_by_ids_and_detail() {
    let mut s = mem();
    s.upsert_words(&[word(1, "猫", "ねこ"), word(2, "犬", "いぬ")]).unwrap();
    s.upsert_examples(&[example(12, 1, None), example(10, 1, None)]).unwrap();
    s.upsert_cards(&[word_card(101, 1), word_card(100, 1)]).unwrap();
    let map = s.get_words_by_ids(&[1, 2, 2, 3]).unwrap();
    assert_eq!(map.len(), 2);
    assert_eq!(map[&2].lemma, "犬");
    assert!(s.get_words_by_ids(&[]).unwrap().is_empty());

    let d = s.get_word_detail(1).unwrap().unwrap();
    assert_eq!(ids(&d.examples, |e| e.id), vec![10, 12]);
    assert_eq!(card_ids(&d.cards), vec![100, 101]);
    assert!(s.get_word_detail(3).unwrap().is_none());
}

#[test]
fn many_ids_are_chunked() {
    let mut s = mem();
    let words: Vec<Word> = (1..=1200).map(|i| word(i, "語", "ご")).collect();
    s.upsert_words(&words).unwrap();
    let all: Vec<i64> = (1..=1300).collect();
    assert_eq!(s.get_words_by_ids(&all).unwrap().len(), 1200);
    let examples: Vec<Example> = (1..=1200).map(|i| example(i, i, None)).collect();
    s.upsert_examples(&examples).unwrap();
    assert_eq!(s.get_examples_for_words(&all).unwrap().len(), 1200);
}

#[test]
fn list_words_filters() {
    let mut s = mem();
    let mut a = word(1, "食べる", "たべる");
    a.pos = PosCategory::Verb;
    a.tags = vec!["food".into()];
    let mut b = word(2, "猫", "ねこ");
    b.level = None;
    b.status = WordStatus::Known;
    let mut c = word(3, "最高", "さいこう");
    c.level = Some(JlptLevel::Beyond);
    let mut d = word(4, "100%ジュース", "ひゃくぱーせんとじゅーす");
    d.level = Some(JlptLevel::N5);
    let mut e = word(5, "Tシャツ", "てぃーしゃつ");
    e.status = WordStatus::Ignored;
    s.upsert_words(&[a, b, c, d, e]).unwrap();
    s.upsert_examples(&[example(10, 3, Some(7)), example(11, 1, Some(8))]).unwrap();

    let list = |f: LocalWordFilter| word_ids(&s.list_words(&f).unwrap());
    assert_eq!(list(LocalWordFilter::default()), vec![5, 4, 3, 2, 1]);
    assert_eq!(
        list(LocalWordFilter { pos: Some(PosCategory::Verb), ..Default::default() }),
        vec![1]
    );
    // 'beyond' also matches words without a level.
    assert_eq!(
        list(LocalWordFilter { level: Some(JlptLevel::Beyond), ..Default::default() }),
        vec![3, 2]
    );
    assert_eq!(list(LocalWordFilter { level: Some(JlptLevel::N5), ..Default::default() }), vec![4]);
    assert_eq!(
        list(LocalWordFilter { status: Some(WordStatus::Known), ..Default::default() }),
        vec![2]
    );
    assert_eq!(list(LocalWordFilter { tag: Some("food".into()), ..Default::default() }), vec![1]);
    assert_eq!(list(LocalWordFilter { source_id: Some(7), ..Default::default() }), vec![3]);
    // Substring on lemma or reading.
    assert_eq!(list(LocalWordFilter { q: Some("べ".into()), ..Default::default() }), vec![1]);
    assert_eq!(list(LocalWordFilter { q: Some("ねこ".into()), ..Default::default() }), vec![2]);
    // ASCII case-insensitive, wildcards literal.
    assert_eq!(list(LocalWordFilter { q: Some("t".into()), ..Default::default() }), vec![5]);
    assert_eq!(list(LocalWordFilter { q: Some("%".into()), ..Default::default() }), vec![4]);
    assert_eq!(
        list(LocalWordFilter { q: Some("_".into()), ..Default::default() }),
        Vec::<i64>::new()
    );
    assert_eq!(list(LocalWordFilter { q: Some(String::new()), ..Default::default() }).len(), 5);
    // Combined.
    assert_eq!(
        list(LocalWordFilter {
            level: Some(JlptLevel::Beyond),
            status: Some(WordStatus::Learning),
            ..Default::default()
        }),
        vec![3]
    );
}

#[test]
fn list_words_sorts_and_pages() {
    let mut s = mem();
    let mut a = word(1, "雨", "あめ");
    a.difficulty_score = Some(80.0);
    let mut b = word(2, "空", "そら");
    b.difficulty_score = None; // sorts as 101: last
    let mut c = word(3, "海", "うみ");
    c.difficulty_score = Some(10.0);
    let mut d = word(4, "風", "かぜ");
    d.difficulty_score = Some(80.0);
    s.upsert_words(&[a, b, c, d]).unwrap();

    let list = |f: LocalWordFilter| word_ids(&s.list_words(&f).unwrap());
    assert_eq!(
        list(LocalWordFilter { sort: Some(WordSort::Recent), ..Default::default() }),
        vec![4, 3, 2, 1]
    );
    assert_eq!(
        list(LocalWordFilter { sort: Some(WordSort::Kana), ..Default::default() }),
        vec![1, 3, 4, 2]
    );
    // Ties on difficulty by reading (あめ < かぜ).
    assert_eq!(
        list(LocalWordFilter { sort: Some(WordSort::Difficulty), ..Default::default() }),
        vec![3, 1, 4, 2]
    );
    assert_eq!(
        list(LocalWordFilter {
            sort: Some(WordSort::Kana),
            limit: Some(2),
            offset: Some(1),
            ..Default::default()
        }),
        vec![3, 4]
    );
    assert_eq!(list(LocalWordFilter { offset: Some(10), ..Default::default() }), Vec::<i64>::new());
}

#[test]
fn default_page_is_fifty() {
    let mut s = mem();
    let words: Vec<Word> = (1..=60).map(|i| word(i, "語", "ご")).collect();
    s.upsert_words(&words).unwrap();
    assert_eq!(s.list_words(&LocalWordFilter::default()).unwrap().len(), 50);
}

#[test]
fn tags_and_status_counts() {
    let mut s = mem();
    let mut a = word(1, "a", "a");
    a.tags = vec!["x".into(), "y".into()];
    let mut b = word(2, "b", "b");
    b.tags = vec!["y".into()];
    b.status = WordStatus::Known;
    let mut c = word(3, "c", "c");
    c.tags = vec!["w".into()];
    c.status = WordStatus::Ignored;
    s.upsert_words(&[a, b, c]).unwrap();
    let tags = s.list_tags().unwrap();
    assert_eq!(ids(&tags, |t| i64::from(t.count)), vec![2, 1, 1]);
    assert_eq!(tags.iter().map(|t| t.tag.as_str()).collect::<Vec<_>>(), vec!["y", "w", "x"]);
    let counts = s.count_words_by_status().unwrap();
    assert_eq!(counts, WordStatusCounts { learning: 1, known: 1, ignored: 1 });
    assert_eq!(counts.total(), 3);
}

// =============================================================================================
// Examples
// =============================================================================================

#[test]
fn examples_grouped_oldest_first_and_removable() {
    let mut s = mem();
    s.upsert_examples(&[example(3, 1, None), example(1, 1, None), example(2, 2, None)]).unwrap();
    let map = s.get_examples_for_words(&[1, 2, 9]).unwrap();
    assert_eq!(ids(&map[&1], |e| e.id), vec![1, 3]);
    assert_eq!(ids(&map[&2], |e| e.id), vec![2]);
    assert!(!map.contains_key(&9));
    s.remove_example(1).unwrap();
    let mut gone = example(3, 1, None);
    gone.deleted_at = Some(T0);
    s.upsert_examples(&[gone]).unwrap();
    assert!(s.get_examples_for_words(&[1]).unwrap().is_empty());
}

// =============================================================================================
// Card queries
// =============================================================================================

/// Words 1 (learning, verb, N3, tag t, source 7), 2 (known), 3 (learning, no level), grammar
/// rows 50 (N2 point, source 7) and 51 (no cached point), with new and due cards.
fn card_fixture() -> StoreConn {
    let mut s = mem();
    let mut w1 = word(1, "食べる", "たべる");
    w1.pos = PosCategory::Verb;
    w1.tags = vec!["t".into()];
    let mut w2 = word(2, "猫", "ねこ");
    w2.status = WordStatus::Known;
    let mut w3 = word(3, "最高", "さいこう");
    w3.level = None;
    s.upsert_words(&[w1, w2, w3]).unwrap();
    s.upsert_examples(&[example(10, 1, Some(7))]).unwrap();
    s.upsert_grammar_points(&[grammar_point(500, JlptLevel::N2)]).unwrap();
    s.upsert_user_grammar(&[user_grammar(50, 500), user_grammar(51, 501)]).unwrap();
    s.upsert_grammar_examples(&[grammar_example(60, 50, Some(7))]).unwrap();
    let mut suspended = word_card(104, 1);
    suspended.suspended = true;
    let mut recall = word_card(105, 1);
    recall.card_type = CardType::Recall;
    s.upsert_cards(&[
        word_card(101, 1),
        word_card(102, 2),
        word_card(103, 3),
        suspended,
        recall,
        grammar_card(201, 50),
        grammar_card(202, 51),
        due(word_card(301, 1), T0 + 3_000),
        due(word_card(302, 3), T0 + 1_000),
        due(word_card(303, 2), T0),
        due(grammar_card(304, 50), T0 + 2_000),
        due(word_card(305, 1), T0 + 1_000),
        due(word_card(306, 1), T0 + 999_999),
    ])
    .unwrap();
    s
}

#[test]
fn new_cards_default_filter() {
    let s = card_fixture();
    // learning words + learning grammar, suspended and known excluded, by id.
    assert_eq!(
        card_ids(&s.query_cards(&new_q(CardFilter::default())).unwrap()),
        vec![101, 103, 105, 201, 202]
    );
    assert_eq!(s.count_cards(&new_q(CardFilter::default())).unwrap(), 5);
    let limited = CardQuery::new_cards(CardFilter::default(), Some(2));
    assert_eq!(card_ids(&s.query_cards(&limited).unwrap()), vec![101, 103]);
    assert_eq!(s.count_cards(&limited).unwrap(), 5, "count ignores the limit");
    assert!(
        s.query_cards(&CardQuery::new_cards(CardFilter::default(), Some(0))).unwrap().is_empty()
    );
}

#[test]
fn due_cards_order_and_cutoff() {
    let s = card_fixture();
    let q = due_q(CardFilter::default(), T0 + 5_000);
    // Earliest first, ties by id; known word 2 and the far-future card excluded.
    assert_eq!(card_ids(&s.query_cards(&q).unwrap()), vec![302, 305, 304, 301]);
    assert_eq!(s.count_cards(&q).unwrap(), 4);
    // Inclusive cutoff.
    assert_eq!(
        card_ids(&s.query_cards(&due_q(CardFilter::default(), T0 + 1_000)).unwrap()),
        vec![302, 305]
    );
    let limited = CardQuery::due(CardFilter::default(), T0 + 5_000, Some(1));
    assert_eq!(card_ids(&s.query_cards(&limited).unwrap()), vec![302]);
}

#[test]
fn card_filter_subject_pos_tag() {
    let s = card_fixture();
    let q = |f: CardFilter| card_ids(&s.query_cards(&new_q(f)).unwrap());
    assert_eq!(
        q(CardFilter { subject: Some(CardSubject::Word), ..Default::default() }),
        vec![101, 103, 105]
    );
    assert_eq!(
        q(CardFilter { subject: Some(CardSubject::Grammar), ..Default::default() }),
        vec![201, 202]
    );
    // pos/tag only describe words, so they exclude grammar cards.
    assert_eq!(
        q(CardFilter { pos: Some(PosCategory::Verb), ..Default::default() }),
        vec![101, 105]
    );
    assert_eq!(q(CardFilter { tag: Some("t".into()), ..Default::default() }), vec![101, 105]);
    // Grammar subject + pos = nothing.
    assert_eq!(
        q(CardFilter {
            subject: Some(CardSubject::Grammar),
            pos: Some(PosCategory::Verb),
            ..Default::default()
        }),
        Vec::<i64>::new()
    );
    assert_eq!(
        CardFilter {
            subject: Some(CardSubject::Grammar),
            tag: Some("t".into()),
            ..Default::default()
        }
        .subjects(),
        vec![]
    );
}

#[test]
fn card_filter_level_and_source() {
    let s = card_fixture();
    let q = |f: CardFilter| card_ids(&s.query_cards(&new_q(f)).unwrap());
    assert_eq!(q(CardFilter { level: Some(JlptLevel::N3), ..Default::default() }), vec![101, 105]);
    assert_eq!(q(CardFilter { level: Some(JlptLevel::N2), ..Default::default() }), vec![201]);
    // 'beyond' matches words without a level and grammar whose point is not cached.
    assert_eq!(
        q(CardFilter { level: Some(JlptLevel::Beyond), ..Default::default() }),
        vec![103, 202]
    );
    assert_eq!(q(CardFilter { source_id: Some(7), ..Default::default() }), vec![101, 105, 201]);
    assert_eq!(q(CardFilter { source_id: Some(8), ..Default::default() }), Vec::<i64>::new());
}

#[test]
fn card_filter_types_and_statuses() {
    let s = card_fixture();
    let q = |f: CardFilter| card_ids(&s.query_cards(&new_q(f)).unwrap());
    assert_eq!(
        q(CardFilter { types: Some(vec![CardType::Recall]), ..Default::default() }),
        vec![105]
    );
    assert_eq!(
        q(CardFilter {
            types: Some(vec![CardType::Recognition, CardType::GrammarUsage]),
            ..Default::default()
        }),
        vec![101, 103, 201, 202]
    );
    // Empty types = all.
    assert_eq!(q(CardFilter { types: Some(vec![]), ..Default::default() }).len(), 5);
    assert_eq!(
        q(CardFilter { word_statuses: Some(vec![WordStatus::Known]), ..Default::default() }),
        vec![102]
    );
    assert_eq!(
        q(CardFilter {
            word_statuses: Some(vec![WordStatus::Known, WordStatus::Learning]),
            ..Default::default()
        }),
        vec![101, 102, 103, 105, 201, 202]
    );
    // Empty statuses match nothing.
    assert_eq!(
        q(CardFilter { word_statuses: Some(vec![]), ..Default::default() }),
        Vec::<i64>::new()
    );
}

#[test]
fn grammar_status_filters_grammar_cards() {
    let mut s = card_fixture();
    let mut known = user_grammar(51, 501);
    known.status = WordStatus::Known;
    s.upsert_user_grammar(&[known]).unwrap();
    let q = new_q(CardFilter { subject: Some(CardSubject::Grammar), ..Default::default() });
    assert_eq!(card_ids(&s.query_cards(&q).unwrap()), vec![201]);
}

#[test]
fn cards_of_missing_parents_never_match() {
    let mut s = mem();
    s.upsert_cards(&[word_card(1, 99), grammar_card(2, 98)]).unwrap();
    assert!(s.query_cards(&new_q(CardFilter::default())).unwrap().is_empty());
    assert_eq!(s.get_card(1).unwrap().map(|c| c.id), Some(1));
}

#[test]
fn card_round_trip_and_lookup() {
    let mut s = mem();
    let mut c = due(word_card(1, 5), T0 + 7);
    c.stability = 3.173_400_000_000_001;
    c.difficulty = 5.282_434_422_319_04;
    c.last_review_at = Some(T0 - 1);
    s.upsert_cards(&[c.clone(), grammar_card(2, 9)]).unwrap();
    assert_eq!(s.get_card(1).unwrap(), Some(c.clone()));
    assert_eq!(s.get_cards_by_ids(&[1, 2, 3]).unwrap().len(), 2);
    assert_eq!(card_ids(&s.get_cards_for_user_grammar(9).unwrap()), vec![2]);
    c.deleted_at = Some(T0);
    s.upsert_cards(&[c]).unwrap();
    assert_eq!(s.get_card(1).unwrap(), None);
}

// =============================================================================================
// Grammar
// =============================================================================================

#[test]
fn grammar_rows_and_cascades() {
    let mut s = mem();
    s.upsert_grammar_points(&[
        grammar_point(500, JlptLevel::N3),
        grammar_point(501, JlptLevel::N1),
    ])
    .unwrap();
    s.upsert_user_grammar(&[user_grammar(50, 500), user_grammar(51, 501)]).unwrap();
    s.upsert_grammar_examples(&[
        grammar_example(62, 50, None),
        grammar_example(61, 50, Some(3)),
        grammar_example(63, 51, None),
    ])
    .unwrap();
    s.upsert_cards(&[grammar_card(201, 50), grammar_card(202, 51)]).unwrap();

    assert_eq!(s.get_user_grammar(50).unwrap(), Some(user_grammar(50, 500)));
    assert_eq!(s.get_user_grammar_for_point(501).unwrap().map(|g| g.id), Some(51));
    assert_eq!(s.get_user_grammar_by_ids(&[50, 51, 52]).unwrap().len(), 2);
    assert_eq!(s.get_grammar_point(500).unwrap(), Some(grammar_point(500, JlptLevel::N3)));
    assert_eq!(s.get_grammar_points_by_ids(&[500, 999]).unwrap().len(), 1);
    let ex = s.get_grammar_examples_for(&[50, 51]).unwrap();
    assert_eq!(ids(&ex[&50], |e| e.id), vec![61, 62]);
    assert_eq!(ex[&50][0].spans, vec![Span { start: 6, end: 9 }]);

    s.remove_user_grammar(50).unwrap();
    assert_eq!(s.get_user_grammar(50).unwrap(), None);
    assert_eq!(s.get_card(201).unwrap(), None);
    assert!(!s.get_grammar_examples_for(&[50]).unwrap().contains_key(&50));
    // Catalog entries stay.
    assert!(s.get_grammar_point(500).unwrap().is_some());

    let mut gone = user_grammar(51, 501);
    gone.deleted_at = Some(T0);
    s.upsert_user_grammar(&[gone]).unwrap();
    assert_eq!(s.get_card(202).unwrap(), None);
    assert!(s.get_grammar_examples_for(&[51]).unwrap().is_empty());

    let mut ge = grammar_example(70, 52, None);
    s.upsert_grammar_examples(std::slice::from_ref(&ge)).unwrap();
    ge.deleted_at = Some(T0);
    s.upsert_grammar_examples(&[ge]).unwrap();
    assert!(s.get_grammar_examples_for(&[52]).unwrap().is_empty());
}

// =============================================================================================
// Local reviews + history
// =============================================================================================

#[test]
fn apply_local_review_is_atomic() {
    let mut s = mem();
    s.upsert_words(&[word(1, "猫", "ねこ")]).unwrap();
    let c = word_card(100, 1);
    s.upsert_cards(std::slice::from_ref(&c)).unwrap();
    let r = local_review(&c, "c-1", T0 + 10, ReviewRating::Good, true);
    s.apply_local_review(&r).unwrap();

    assert_eq!(s.get_card(100).unwrap(), Some(r.card.clone()));
    assert_eq!(s.list_pending_reviews(None).unwrap(), vec![r.review.clone()]);
    assert_eq!(s.list_history_since(0).unwrap(), vec![r.history.clone()]);
    assert_eq!(s.count_pending_reviews().unwrap(), 1);

    // Mismatched ids are refused and nothing is written.
    let mut bad = local_review(&c, "c-2", T0 + 20, ReviewRating::Good, false);
    bad.review.card_id = 999;
    assert!(matches!(s.apply_local_review(&bad), Err(CoreError::InvalidInput { .. })));
    let mut bad = local_review(&c, "c-3", T0 + 20, ReviewRating::Good, false);
    bad.history.client_id = "other".into();
    assert!(matches!(s.apply_local_review(&bad), Err(CoreError::InvalidInput { .. })));
    assert_eq!(s.count_pending_reviews().unwrap(), 1);
}

#[test]
fn failed_transaction_rolls_back() {
    let mut s = mem();
    let c = word_card(100, 1);
    s.upsert_cards(std::slice::from_ref(&c)).unwrap();
    // Make the history insert fail: drop the table behind the store's back.
    s.conn.execute_batch("DROP TABLE review_history").unwrap();
    let r = local_review(&c, "c-1", T0, ReviewRating::Good, true);
    assert!(matches!(s.apply_local_review(&r), Err(CoreError::Storage { .. })));
    assert_eq!(s.get_card(100).unwrap(), Some(c), "card write rolled back");
    assert_eq!(s.count_pending_reviews().unwrap(), 0, "queue write rolled back");
}

#[test]
fn undo_local_review() {
    let mut s = mem();
    let c = word_card(100, 1);
    s.upsert_cards(std::slice::from_ref(&c)).unwrap();
    s.apply_local_review(&local_review(&c, "c-1", T0, ReviewRating::Again, true)).unwrap();
    assert!(s.undo_local_review("c-1", &c).unwrap());
    assert_eq!(s.get_card(100).unwrap(), Some(c.clone()));
    assert_eq!(s.count_pending_reviews().unwrap(), 0);
    assert!(s.list_history_since(0).unwrap().is_empty());
    // Already synced (not queued): nothing changes.
    s.apply_local_review(&local_review(&c, "c-2", T0, ReviewRating::Good, true)).unwrap();
    s.delete_pending_reviews(&["c-2".into()]).unwrap();
    let after = s.get_card(100).unwrap();
    assert!(!s.undo_local_review("c-2", &c).unwrap());
    assert_eq!(s.get_card(100).unwrap(), after);
    assert_eq!(s.list_history_since(0).unwrap().len(), 1);
}

#[test]
fn pending_queue_order_limit_delete() {
    let mut s = mem();
    let c = word_card(100, 1);
    s.upsert_cards(std::slice::from_ref(&c)).unwrap();
    for (i, id) in ["b", "a", "c"].iter().enumerate() {
        s.apply_local_review(&local_review(&c, id, T0 + i as i64, ReviewRating::Good, false))
            .unwrap();
    }
    let all = s.list_pending_reviews(None).unwrap();
    assert_eq!(all.iter().map(|p| p.client_id.as_str()).collect::<Vec<_>>(), vec!["b", "a", "c"]);
    assert_eq!(all[0].duration_ms, Some(4200));
    assert_eq!(s.list_pending_reviews(Some(2)).unwrap().len(), 2);
    assert!(s.list_pending_reviews(Some(0)).unwrap().is_empty());
    s.delete_pending_reviews(&["a".into(), "zzz".into()]).unwrap();
    s.delete_pending_reviews(&[]).unwrap();
    let left = s.list_pending_reviews(None).unwrap();
    assert_eq!(left.iter().map(|p| p.client_id.as_str()).collect::<Vec<_>>(), vec!["b", "c"]);
    // Re-queueing a client id moves it to the end.
    s.apply_local_review(&local_review(&c, "b", T0 + 9, ReviewRating::Easy, false)).unwrap();
    let left = s.list_pending_reviews(None).unwrap();
    assert_eq!(left.iter().map(|p| p.client_id.as_str()).collect::<Vec<_>>(), vec!["c", "b"]);
    assert_eq!(left[1].rating, ReviewRating::Easy);
}

#[test]
fn new_card_counts_are_distinct_and_per_subject() {
    let mut s = mem();
    let w = word_card(100, 1);
    let w2 = word_card(101, 2);
    let g = grammar_card(200, 50);
    s.upsert_cards(&[w.clone(), w2.clone(), g.clone()]).unwrap();
    s.apply_local_review(&local_review(&w, "1", T0, ReviewRating::Again, true)).unwrap();
    // Same card again while still "new" in history terms: counted once.
    s.apply_local_review(&local_review(&w, "2", T0 + 60_000, ReviewRating::Good, true)).unwrap();
    s.apply_local_review(&local_review(&w2, "3", T0 - 1, ReviewRating::Good, true)).unwrap();
    s.apply_local_review(&local_review(&g, "4", T0 + 5, ReviewRating::Good, true)).unwrap();
    s.apply_local_review(&local_review(&w2, "5", T0 + 5, ReviewRating::Good, false)).unwrap();

    assert_eq!(s.count_new_cards_reviewed_since(T0, None).unwrap(), 2);
    assert_eq!(s.count_new_cards_reviewed_since(T0, Some(CardSubject::Word)).unwrap(), 1);
    assert_eq!(s.count_new_cards_reviewed_since(T0, Some(CardSubject::Grammar)).unwrap(), 1);
    assert_eq!(s.count_new_cards_reviewed_since(T0 - 1, Some(CardSubject::Word)).unwrap(), 2);
    assert_eq!(s.count_history_since(T0).unwrap(), 4);

    let hist = s.list_history_since(T0).unwrap();
    assert_eq!(
        hist.iter().map(|h| h.client_id.as_str()).collect::<Vec<_>>(),
        vec!["1", "4", "5", "2"]
    );
    let gh = hist.iter().find(|h| h.client_id == "4").unwrap();
    assert_eq!(
        (gh.word_id, gh.user_grammar_id, gh.subject()),
        (None, Some(50), CardSubject::Grammar)
    );
}

#[test]
fn new_cards_today_uses_the_user_day() {
    let mut s = mem();
    let tz = parse_time_zone("Asia/Shanghai").unwrap();
    let ms = |iso: &str| parse_iso_ms(iso).unwrap();
    let a = word_card(1, 1);
    let b = word_card(2, 2);
    let g = grammar_card(3, 50);
    s.upsert_cards(&[a.clone(), b.clone(), g.clone()]).unwrap();
    // 23:30 local on Dec 4 (yesterday), 00:30 local on Dec 5, and a grammar card at 09:00.
    s.apply_local_review(&local_review(
        &a,
        "a",
        ms("2026-12-04T15:30:00.000Z"),
        ReviewRating::Good,
        true,
    ))
    .unwrap();
    s.apply_local_review(&local_review(
        &b,
        "b",
        ms("2026-12-04T16:30:00.000Z"),
        ReviewRating::Good,
        true,
    ))
    .unwrap();
    s.apply_local_review(&local_review(
        &g,
        "g",
        ms("2026-12-05T01:00:00.000Z"),
        ReviewRating::Good,
        true,
    ))
    .unwrap();
    let now = ms("2026-12-05T03:00:00.000Z");
    let today = s.new_cards_today(now, tz).unwrap();
    assert_eq!(today, NewCardsToday { word: 1, grammar: 1 });
    assert_eq!(today.total(), 2);
    // In UTC all three are on Dec 4/5 differently: Dec 5 UTC starts after all reviews but g.
    let utc = s.new_cards_today(now, chrono_tz::UTC).unwrap();
    assert_eq!(utc, NewCardsToday { word: 0, grammar: 1 });
}

#[test]
fn local_stats_buckets_by_local_day() {
    let mut s = mem();
    let tz = parse_time_zone("Asia/Tokyo").unwrap();
    let ms = |iso: &str| parse_iso_ms(iso).unwrap();
    let mut known = word(2, "犬", "いぬ");
    known.status = WordStatus::Known;
    s.upsert_words(&[word(1, "猫", "ねこ"), known]).unwrap();
    let c = word_card(1, 1);
    s.upsert_cards(std::slice::from_ref(&c)).unwrap();
    // Tokyo dates: Dec 3 (old, outside a 2-day range), Dec 4 x2, Dec 5 x1.
    s.apply_local_review(&local_review(
        &c,
        "0",
        ms("2026-12-02T16:00:00.000Z"),
        ReviewRating::Good,
        true,
    ))
    .unwrap();
    s.apply_local_review(&local_review(
        &c,
        "1",
        ms("2026-12-03T15:00:00.000Z"),
        ReviewRating::Again,
        true,
    ))
    .unwrap();
    s.apply_local_review(&local_review(
        &c,
        "2",
        ms("2026-12-04T14:59:59.000Z"),
        ReviewRating::Good,
        false,
    ))
    .unwrap();
    s.apply_local_review(&local_review(
        &c,
        "3",
        ms("2026-12-04T15:00:00.000Z"),
        ReviewRating::Hard,
        false,
    ))
    .unwrap();
    let now = ms("2026-12-05T03:00:00.000Z");

    let stats = s.local_stats(2, now, tz).unwrap();
    assert_eq!(stats.daily.len(), 2);
    assert_eq!(stats.daily[0].date, "2026-12-04");
    assert_eq!((stats.daily[0].reviews, stats.daily[0].again, stats.daily[0].new_cards), (2, 1, 1));
    assert_eq!(stats.daily[1].date, "2026-12-05");
    assert_eq!((stats.daily[1].reviews, stats.daily[1].again, stats.daily[1].new_cards), (1, 0, 0));
    assert!((stats.retention - 2.0 / 3.0).abs() < 1e-12);
    assert_eq!((stats.total_words, stats.learning, stats.known), (2, 1, 1));

    let week = s.local_stats(7, now, tz).unwrap();
    assert_eq!(week.daily.len(), 7);
    assert_eq!(week.daily[6].date, "2026-12-05");
    assert_eq!(week.daily.iter().map(|d| d.reviews).sum::<i32>(), 4);

    let empty = mem().local_stats(0, now, tz).unwrap();
    assert_eq!(empty.daily.len(), 1, "days are clamped to at least 1");
    assert_eq!(empty.retention, 0.0);
}

// =============================================================================================
// Sync
// =============================================================================================

fn state(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

#[test]
fn incremental_sync_upserts_and_soft_deletes() {
    let mut s = mem();
    s.upsert_words(&[word(1, "猫", "ねこ"), word(2, "犬", "いぬ")]).unwrap();
    s.upsert_cards(&[word_card(100, 1), word_card(200, 2)]).unwrap();
    let mut w2 = word(2, "犬", "いぬ");
    w2.deleted_at = Some(T0 + 50);
    let mut changed = word(1, "猫", "ねこ");
    changed.status = WordStatus::Known;
    let input = ApplySyncInput {
        words: vec![changed, w2, word(3, "鳥", "とり")],
        examples: vec![example(30, 3, Some(1))],
        cards: vec![word_card(300, 3)],
        grammar_points: vec![grammar_point(500, JlptLevel::N4)],
        user_grammar: vec![user_grammar(50, 500)],
        grammar_examples: vec![grammar_example(60, 50, None)],
        state: state(&[
            (keys::SINCE, "1796400000000"),
            (keys::LAST_SYNC_AT, "2026-12-05T00:00:00.000Z"),
        ]),
        ..Default::default()
    };
    let res = s.apply_sync(&input).unwrap();
    assert!(res.skipped_card_ids.is_empty());
    assert_eq!(s.get_word(1).unwrap().map(|w| w.status), Some(WordStatus::Known));
    assert_eq!(s.get_word(2).unwrap(), None);
    assert_eq!(s.get_card(200).unwrap(), None, "soft-deleted word removes its cards");
    assert!(s.get_card(100).unwrap().is_some(), "incremental sync keeps unchanged rows");
    assert!(s.get_card(300).unwrap().is_some());
    assert!(s.get_user_grammar(50).unwrap().is_some());
    assert_eq!(s.get_state(keys::SINCE).unwrap().as_deref(), Some("1796400000000"));
    assert_eq!(
        s.get_state(keys::LAST_SYNC_AT).unwrap().as_deref(),
        Some("2026-12-05T00:00:00.000Z")
    );
}

#[test]
fn sync_keeps_local_scheduling_of_cards_with_queued_reviews() {
    let mut s = mem();
    s.upsert_words(&[word(1, "猫", "ねこ")]).unwrap();
    let a = word_card(100, 1);
    let b = word_card(101, 1);
    s.upsert_cards(&[a.clone(), b.clone()]).unwrap();
    let ra = local_review(&a, "ra", T0, ReviewRating::Good, true);
    let rb = local_review(&b, "rb", T0, ReviewRating::Good, true);
    s.apply_local_review(&ra).unwrap();
    s.apply_local_review(&rb).unwrap();

    // The server accepted "ra" only and returns both cards in server state.
    let mut server_a = due(a.clone(), T0 + 86_400_000);
    server_a.reps = 7;
    let server_b = due(b.clone(), T0 + 86_400_000);
    let res = s
        .apply_sync(&ApplySyncInput {
            accepted: vec!["ra".into()],
            cards: vec![server_a.clone(), server_b],
            ..Default::default()
        })
        .unwrap();
    assert_eq!(res.skipped_card_ids, vec![101]);
    assert_eq!(s.get_card(100).unwrap(), Some(server_a));
    assert_eq!(s.get_card(101).unwrap(), Some(rb.card.clone()), "local scheduling kept");
    assert_eq!(s.list_pending_reviews(None).unwrap(), vec![rb.review.clone()]);
    // A queued card the server deleted stays until its review is resolved.
    let mut deleted_b = b.clone();
    deleted_b.deleted_at = Some(T0);
    let res =
        s.apply_sync(&ApplySyncInput { cards: vec![deleted_b], ..Default::default() }).unwrap();
    assert_eq!(res.skipped_card_ids, vec![101]);
    assert!(s.get_card(101).unwrap().is_some());
}

#[test]
fn full_sync_replaces_cache_but_keeps_queued_cards() {
    let mut s = mem();
    s.upsert_words(&[word(1, "猫", "ねこ"), word(2, "犬", "いぬ"), word(9, "古", "ふる")]).unwrap();
    s.upsert_examples(&[example(90, 9, None)]).unwrap();
    s.upsert_user_grammar(&[user_grammar(59, 599)]).unwrap();
    s.upsert_grammar_points(&[grammar_point(599, JlptLevel::N5)]).unwrap();
    let a = word_card(100, 1);
    let orphan = word_card(200, 2);
    let stale = word_card(900, 9);
    s.upsert_cards(&[a.clone(), orphan.clone(), stale]).unwrap();
    let ra = local_review(&a, "ra", T0, ReviewRating::Good, true);
    s.apply_local_review(&ra).unwrap();
    s.apply_local_review(&local_review(&orphan, "ro", T0, ReviewRating::Good, true)).unwrap();
    s.set_state(keys::SINCE, Some("1")).unwrap();
    s.set_pref("library.sort", Some("\"kana\"")).unwrap();

    // Full download: word 1 (with its server card 100) and word 3; word 2 and 9 are gone.
    let res = s
        .apply_sync(&ApplySyncInput {
            full: true,
            words: vec![word(1, "猫", "ねこ"), word(3, "鳥", "とり")],
            cards: vec![word_card(100, 1), word_card(300, 3)],
            state: state(&[(keys::SINCE, "2")]),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(res.skipped_card_ids, vec![100]);
    assert_eq!(s.get_card(100).unwrap(), Some(ra.card.clone()), "queued card keeps local state");
    assert!(s.get_card(300).unwrap().is_some());
    assert_eq!(s.get_card(900).unwrap(), None, "stale card replaced");
    assert_eq!(
        s.get_card(200).unwrap(),
        None,
        "queued card of a word deleted on the server is dropped"
    );
    assert_eq!(s.get_word(9).unwrap(), None);
    assert!(s.get_examples_for_words(&[9]).unwrap().is_empty());
    assert_eq!(s.get_user_grammar(59).unwrap(), None);
    assert_eq!(s.get_grammar_point(599).unwrap(), None);
    // Queue untouched (the engine drops "ro" once the server refuses it for a missing card).
    assert_eq!(s.count_pending_reviews().unwrap(), 2);
    assert_eq!(s.get_state(keys::SINCE).unwrap().as_deref(), Some("2"));
    assert_eq!(s.get_pref("library.sort").unwrap().as_deref(), Some("\"kana\""));
}

#[test]
fn full_sync_without_queue_clears_all_cards() {
    let mut s = mem();
    s.upsert_cards(&[word_card(1, 1), grammar_card(2, 5)]).unwrap();
    s.apply_sync(&ApplySyncInput { full: true, ..Default::default() }).unwrap();
    assert_eq!(s.get_cards_by_ids(&[1, 2]).unwrap().len(), 0);
}

#[test]
fn accepted_reviews_are_removed_in_chunks() {
    let mut s = mem();
    let c = word_card(1, 1);
    s.upsert_cards(std::slice::from_ref(&c)).unwrap();
    let mut accepted = Vec::new();
    for i in 0..1100 {
        let id = format!("id-{i}");
        s.apply_local_review(&local_review(&c, &id, T0 + i, ReviewRating::Good, false)).unwrap();
        accepted.push(id);
    }
    accepted.truncate(1050);
    s.apply_sync(&ApplySyncInput { accepted, ..Default::default() }).unwrap();
    assert_eq!(s.count_pending_reviews().unwrap(), 50);
    assert_eq!(s.list_pending_reviews(Some(1)).unwrap()[0].client_id, "id-1050");
}

#[test]
fn state_and_prefs_kv() {
    let mut s = mem();
    assert_eq!(s.get_state("x").unwrap(), None);
    s.set_state("x", Some("1")).unwrap();
    s.set_state("x", Some("2")).unwrap();
    assert_eq!(s.get_state("x").unwrap().as_deref(), Some("2"));
    s.set_state("x", None).unwrap();
    assert_eq!(s.get_state("x").unwrap(), None);
    s.set_pref("x", Some("p")).unwrap();
    assert_eq!(s.get_state("x").unwrap(), None, "prefs and state are separate");
    assert_eq!(s.get_pref("x").unwrap().as_deref(), Some("p"));
}

#[test]
fn reset_clears_account_data_but_keeps_prefs() {
    let mut s = card_fixture();
    let c = word_card(101, 1);
    s.apply_local_review(&local_review(&c, "r", T0, ReviewRating::Good, true)).unwrap();
    s.set_state(keys::SINCE, Some("1")).unwrap();
    s.set_pref("review.filters", Some("{}")).unwrap();
    s.reset().unwrap();
    assert!(s.list_words(&LocalWordFilter::default()).unwrap().is_empty());
    assert_eq!(s.count_cards(&new_q(CardFilter::default())).unwrap(), 0);
    assert_eq!(s.get_card(101).unwrap(), None);
    assert_eq!(s.count_pending_reviews().unwrap(), 0);
    assert!(s.list_history_since(0).unwrap().is_empty());
    assert_eq!(s.get_state(keys::SINCE).unwrap(), None);
    assert!(s.get_grammar_point(500).unwrap().is_none());
    assert!(s.get_grammar_examples_for(&[50]).unwrap().is_empty());
    assert!(s.list_tags().unwrap().is_empty());
    assert_eq!(s.get_pref("review.filters").unwrap().as_deref(), Some("{}"));
    s.reset_all().unwrap();
    assert_eq!(s.get_pref("review.filters").unwrap(), None);
}

#[test]
fn from_response_maps_every_list() {
    let json = r#"{"serverTime":"2026-12-05T06:39:03.618Z","accepted":["a"],"settings":{},
        "words":[],"examples":[],"cards":[],"userGrammar":[],"grammarExamples":[],"grammarPoints":[]}"#;
    let resp: crate::model::SyncResponse = serde_json::from_str(json).unwrap();
    let input = ApplySyncInput::from_response(resp, true, state(&[(keys::SINCE, "x")]));
    assert!(input.full);
    assert_eq!(input.accepted, vec!["a".to_string()]);
    assert_eq!(input.state.len(), 1);
}

// =============================================================================================
// Async handle
// =============================================================================================

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn async_store_is_shareable() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_dir(dir.path()).unwrap();
    assert_eq!(store.path(), Some(dir.path().join(DB_FILE_NAME).as_path()));
    store.upsert_words(vec![word(1, "猫", "ねこ")]).await.unwrap();
    store.upsert_cards(vec![word_card(1, 1)]).await.unwrap();

    let mut tasks = Vec::new();
    for i in 0..32 {
        let store = store.clone();
        tasks.push(tokio::spawn(async move {
            let c = word_card(1, 1);
            store
                .apply_local_review(local_review(
                    &c,
                    &format!("c{i}"),
                    T0 + i,
                    ReviewRating::Good,
                    false,
                ))
                .await
        }));
    }
    for t in tasks {
        t.await.unwrap().unwrap();
    }
    assert_eq!(store.count_pending_reviews().await.unwrap(), 32);
    let counted = store
        .call(|s| {
            let n = s.count_pending_reviews()?;
            let h = s.count_history_since(0)?;
            Ok((n, h))
        })
        .await
        .unwrap();
    assert_eq!(counted, (32, 32));
    // The card was graded: no longer new, due again later.
    assert_eq!(store.count_cards(new_q(CardFilter::default())).await.unwrap(), 0);
    assert_eq!(store.count_cards(due_q(CardFilter::default(), T0 + 3_600_000)).await.unwrap(), 1);
    store.reset().await.unwrap();
    assert_eq!(store.get_word(1).await.unwrap(), None);
}

#[test]
fn async_call_works_without_runtime() {
    let store = Store::open_in_memory().unwrap();
    let fut = store.set_state("k".into(), Some("v".into()));
    // Drive the future without Tokio: `call` runs inline when no runtime is present.
    let out = futures::executor::block_on(fut);
    assert!(out.is_ok());
    assert_eq!(store.call_blocking(|s| s.get_state("k")).unwrap().as_deref(), Some("v"));
}
