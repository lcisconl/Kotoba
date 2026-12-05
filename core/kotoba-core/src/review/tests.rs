//! Review module tests: queue order, per-subject daily limits across a local midnight, grading /
//! requeue / undo persistence, and the card faces.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};

use super::*;
use crate::model::time::parse_iso_ms;
use crate::model::{
    CardState, CardType, GrammarSourceExample, GrammarText, JlptLevel, Meaning, MeaningSource, PosCategory,
    ReviewRating, ScheduleStatus, Span, WordStatus,
};
use crate::reader::ReaderTextSegment;
use crate::store::parse_time_zone;

fn t(iso: &str) -> i64 {
    parse_iso_ms(iso).unwrap()
}

fn tokyo() -> Tz {
    parse_time_zone("Asia/Tokyo").unwrap()
}

const LIMITS: ReviewLimits = ReviewLimits { daily_new_limit: 20, daily_new_grammar_limit: 5 };

fn word(id: i64, lemma: &str, reading: &str) -> Word {
    let t0 = t("2026-12-01T00:00:00.000Z");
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
        meaning: Meaning { source: MeaningSource::Tomoshi, zh: vec!["猫".into(), "猫咪".into()], pending: false },
        level: Some(JlptLevel::N5),
        level_estimated: false,
        difficulty_score: None,
        pitch: Some(vec![1]),
        created_at: t0,
        updated_at: t0,
        deleted_at: None,
    }
}

fn example(id: i64, word_id: i64, text: &str, surface: &str, start: u32, end: u32) -> Example {
    Example {
        id,
        word_id,
        text: text.into(),
        surface: surface.into(),
        start,
        end,
        translation: Some("我喜欢猫。".into()),
        translation_source: None,
        translation_pending: false,
        source_id: None,
        updated_at: 0,
        deleted_at: None,
    }
}

fn card(id: i64, word_id: Option<i64>, user_grammar_id: Option<i64>, card_type: CardType) -> Card {
    Card {
        id,
        card_type,
        word_id,
        user_grammar_id,
        due_at: t("2026-12-01T00:00:00.000Z"),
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
        updated_at: 0,
        deleted_at: None,
    }
}

/// A review-state card that was last reviewed 3 days before `due_at` and is due then.
fn due_card(mut c: Card, due_at: i64) -> Card {
    c.state = CardState::Review;
    c.schedule_status = ScheduleStatus::Review;
    c.due_at = due_at;
    c.last_review_at = Some(due_at - 3 * 86_400_000);
    c.stability = 3.0;
    c.difficulty = 5.0;
    c.scheduled_days = 3;
    c.reps = 2;
    c
}

fn user_grammar(id: i64, grammar_id: i64) -> UserGrammar {
    UserGrammar { id, grammar_id, status: WordStatus::Learning, note: Some("  ".into()), created_at: 0, updated_at: 0, deleted_at: None }
}

fn grammar_point(id: i64) -> GrammarPoint {
    GrammarPoint {
        id,
        level: JlptLevel::N3,
        pattern: "～ことだ".into(),
        romaji: None,
        meaning: GrammarText { zh: Some("应该".into()), en: Some("should".into()) },
        explanation: GrammarText::default(),
        formation: GrammarText { zh: None, en: Some("V-dict + ことだ".into()) },
        zh_pending: false,
        examples: vec![
            GrammarSourceExample { ja: "早く寝ることだ。".into(), en: Some("You should sleep early.".into()), spans: vec![] },
            GrammarSourceExample { ja: "毎日練習することだ。".into(), en: None, spans: vec![Span::new(6, 9)] },
        ],
        detectable: true,
        updated_at: 0,
    }
}

fn grammar_example(id: i64, ug: i64, spans: Vec<Span>) -> GrammarExample {
    GrammarExample {
        id,
        user_grammar_id: ug,
        text: "毎日運動することだ。".into(),
        spans,
        translation: None,
        translation_source: None,
        translation_pending: true,
        source_id: None,
        updated_at: 0,
        deleted_at: None,
    }
}

/// Words 1..=n_words with one recognition card each (card id = 100 + word id) and grammar rows
/// 1..=n_grammar (point id = 50 + row id) with one usage card each (card id = 200 + row id).
async fn seeded(n_words: i64, n_grammar: i64) -> Store {
    let store = Store::open_in_memory().unwrap();
    let words: Vec<Word> = (1..=n_words).map(|i| word(i, "猫", "ねこ")).collect();
    store.upsert_words(words).await.unwrap();
    store.upsert_examples(vec![example(1, 1, "猫が好きです。", "猫", 0, 1)]).await.unwrap();
    let mut cards: Vec<Card> = (1..=n_words).map(|i| card(100 + i, Some(i), None, CardType::Recognition)).collect();
    cards.extend((1..=n_grammar).map(|i| card(200 + i, None, Some(i), CardType::GrammarUsage)));
    store.upsert_cards(cards).await.unwrap();
    store.upsert_user_grammar((1..=n_grammar).map(|i| user_grammar(i, 50 + i)).collect()).await.unwrap();
    store.upsert_grammar_points((1..=n_grammar).map(|i| grammar_point(50 + i)).collect()).await.unwrap();
    store
}

struct FakeClock(Arc<AtomicI64>);

impl FakeClock {
    fn new(at: i64) -> Self {
        FakeClock(Arc::new(AtomicI64::new(at)))
    }
    fn clock(&self) -> Clock {
        let t = self.0.clone();
        Arc::new(move || t.load(Ordering::SeqCst))
    }
    fn set(&self, at: i64) {
        self.0.store(at, Ordering::SeqCst);
    }
}

#[test]
fn interleave_mixes_one_new_card_after_every_four_due() {
    let due: Vec<String> = (1..=9).map(|i| format!("d{i}")).collect();
    let fresh: Vec<String> = (1..=3).map(|i| format!("n{i}")).collect();
    assert_eq!(interleave(due, fresh), ["d1", "d2", "d3", "d4", "n1", "d5", "d6", "d7", "d8", "n2", "d9", "n3"]);
    assert_eq!(interleave(Vec::<i32>::new(), vec![1, 2]), [1, 2]);
}

#[tokio::test]
async fn counts_use_separate_word_and_grammar_budgets() {
    let store = seeded(3, 3).await;
    let now = t("2026-12-05T03:00:00.000Z");
    let limits = ReviewLimits { daily_new_limit: 2, daily_new_grammar_limit: 1 };
    let c = review_counts(&store, &CardFilter::default(), limits, now, tokyo()).await.unwrap();
    assert_eq!(c, ReviewCounts { due_count: 0, new_count: 3, new_introduced_today: 0 });
    // pos / tag describe words only: grammar cards drop out.
    let nouns = CardFilter { pos: Some(PosCategory::Noun), ..Default::default() };
    assert_eq!(review_counts(&store, &nouns, limits, now, tokyo()).await.unwrap().new_count, 2);
    let grammar = CardFilter { subject: Some(CardSubject::Grammar), ..Default::default() };
    assert_eq!(review_counts(&store, &grammar, limits, now, tokyo()).await.unwrap().new_count, 1);

    let q = load_queue(&store, &CardFilter::default(), limits, now, tokyo()).await.unwrap();
    let ids: Vec<i64> = q.new_cards.iter().map(|i| i.card().id).collect();
    assert_eq!(ids, [101, 102, 201], "word cards first, then grammar, each by id");
    assert!(matches!(&q.new_cards[2], ReviewItem::Grammar { point, .. } if point.id == 51));
}

#[tokio::test]
async fn daily_new_limit_resets_at_local_midnight() {
    let store = seeded(2, 0).await;
    let limits = ReviewLimits { daily_new_limit: 1, daily_new_grammar_limit: 5 };
    // 23:50 in Tokyo (14:50 UTC): the next UTC midnight is 9 hours away.
    let clock = FakeClock::new(t("2026-12-05T14:50:00.000Z"));
    let session =
        ReviewSession::start_with_clock(store.clone(), &CardFilter::default(), limits, tokyo(), None, clock.clock())
            .await
            .unwrap();
    let snap = session.snapshot();
    assert_eq!(snap.total, 1);
    assert_eq!(snap.counts.new_count, 1);
    session.rate(101, ReviewRating::Easy).await.unwrap();
    let c = review_counts(&store, &CardFilter::default(), limits, clock.0.load(Ordering::SeqCst), tokyo()).await.unwrap();
    assert_eq!((c.new_count, c.new_introduced_today), (0, 1));

    // 00:10 the next day in Tokyo (still the same UTC day): a fresh budget.
    let next = t("2026-12-05T15:10:00.000Z");
    let c = review_counts(&store, &CardFilter::default(), limits, next, tokyo()).await.unwrap();
    assert_eq!((c.new_count, c.new_introduced_today), (1, 0));
    let o = review_overview(&store, &CardFilter::default(), limits, next, tokyo()).await.unwrap();
    assert_eq!(o.reviewed_today, 0);
    assert!(o.has_cards);
    let o = review_overview(&store, &CardFilter::default(), limits, t("2026-12-05T14:55:00.000Z"), tokyo()).await.unwrap();
    assert_eq!(o.reviewed_today, 1);
}

#[tokio::test]
async fn session_grades_requeues_learning_cards_and_persists() {
    let store = seeded(2, 0).await;
    let now = t("2026-12-05T03:00:00.000Z");
    // Word 1's card is due (review state); word 2's card is new.
    store.upsert_cards(vec![due_card(card(101, Some(1), None, CardType::Recall), now - 60_000)]).await.unwrap();
    let clock = FakeClock::new(now);
    let notified = Arc::new(AtomicU32::new(0));
    let n = notified.clone();
    let notify: ReviewNotify = Arc::new(move || {
        n.fetch_add(1, Ordering::SeqCst);
    });
    let session =
        ReviewSession::start_with_clock(store.clone(), &CardFilter::default(), LIMITS, tokyo(), Some(notify), clock.clock())
            .await
            .unwrap();
    let s = session.snapshot();
    assert_eq!(s.status, ReviewSessionStatus::Active);
    assert_eq!(s.total, 2);
    assert_eq!(s.card.as_ref().unwrap().id, 101);
    assert_eq!(s.remaining, RemainingCounts { fresh: 1, learning: 0, review: 1 });
    assert_eq!(s.buttons.len(), 4);
    assert_eq!(s.buttons.iter().map(|b| b.rating).collect::<Vec<_>>(), crate::srs::RATINGS);
    assert!(!s.can_undo);

    clock.set(now + 7_000);
    let s = session.rate(101, ReviewRating::Good).await.unwrap();
    assert_eq!(s.card.as_ref().unwrap().id, 102);
    // A stale tap for the previous card changes nothing.
    assert_eq!(session.rate(101, ReviewRating::Again).await.unwrap(), s);

    // New card → Again: learning, due in 1 minute → back in this session. Nothing else is
    // queued, so it is shown right away.
    let s = session.rate(102, ReviewRating::Again).await.unwrap();
    assert_eq!(s.card.as_ref().unwrap().id, 102);
    assert_eq!(s.card.as_ref().unwrap().state, CardState::Learning);
    assert_eq!(s.remaining, RemainingCounts { fresh: 0, learning: 1, review: 0 });
    assert_eq!(s.buttons[2].label, "10分钟");
    clock.set(now + 70_000);
    let s = session.rate(102, ReviewRating::Good).await.unwrap();
    assert_eq!(s.card.as_ref().unwrap().learning_step, 1);
    let s = session.rate(102, ReviewRating::Good).await.unwrap();
    assert_eq!(s.status, ReviewSessionStatus::Finished);
    assert!(s.card.is_none() && s.face.is_none() && s.buttons.is_empty());
    assert_eq!(s.stats.reviewed, 4);
    assert_eq!(s.stats.again, 1);
    assert_eq!(s.stats.new_learned, 1);
    assert_eq!(s.stats.ratings, RatingCounts { again: 1, hard: 0, good: 3, easy: 0 });
    assert_eq!(s.stats.started_at, now);
    assert_eq!(s.later_due, 0);
    assert_eq!(notified.load(Ordering::SeqCst), 4);

    // Persisted: queue, history, card state.
    let pending = store.list_pending_reviews(None).await.unwrap();
    assert_eq!(pending.len(), 4);
    assert_eq!(pending[0].card_id, 101);
    assert_eq!(pending[0].duration_ms, Some(7_000));
    assert_eq!(pending[0].reviewed_at, now + 7_000);
    let history = store.list_history_since(0).await.unwrap();
    assert_eq!(history.iter().filter(|h| h.was_new).count(), 1);
    let stored = store.get_card(102).await.unwrap().unwrap();
    assert_eq!(stored.state, CardState::Review);
    assert_eq!(stored.reps, 3);
}

#[tokio::test]
async fn undo_restores_the_card_until_synced() {
    let store = seeded(2, 0).await;
    let now = t("2026-12-05T03:00:00.000Z");
    let clock = FakeClock::new(now);
    let session = ReviewSession::start_with_clock(store.clone(), &CardFilter::default(), LIMITS, tokyo(), None, clock.clock())
        .await
        .unwrap();
    let r = session.undo().await.unwrap();
    assert_eq!(r.outcome, UndoOutcome::Nothing);

    let before = store.get_card(101).await.unwrap().unwrap();
    let s = session.rate(101, ReviewRating::Again).await.unwrap();
    // 101 is requeued (due in 1 min) but 102 is still waiting in the main queue.
    assert_eq!(s.card.as_ref().unwrap().id, 102);
    assert!(s.can_undo);
    let r = session.undo().await.unwrap();
    assert_eq!(r.outcome, UndoOutcome::Ok);
    let s = r.snapshot;
    assert_eq!(s.card.as_ref().unwrap(), &before);
    assert_eq!(s.remaining, RemainingCounts { fresh: 2, learning: 0, review: 0 });
    assert_eq!(s.stats.reviewed, 0);
    assert_eq!(s.stats.ratings, RatingCounts::default());
    assert!(!s.can_undo);
    assert_eq!(store.get_card(101).await.unwrap().unwrap(), before);
    assert_eq!(store.count_pending_reviews().await.unwrap(), 0);
    assert!(store.list_history_since(0).await.unwrap().is_empty());

    // Once pushed, the rating stays.
    session.rate(101, ReviewRating::Good).await.unwrap();
    let ids: Vec<String> = store.list_pending_reviews(None).await.unwrap().into_iter().map(|r| r.client_id).collect();
    store.delete_pending_reviews(ids).await.unwrap();
    let r = session.undo().await.unwrap();
    assert_eq!(r.outcome, UndoOutcome::Synced);
    assert_eq!(r.snapshot.stats.reviewed, 1);
}

#[tokio::test]
async fn cards_without_their_word_are_skipped() {
    let store = seeded(1, 1).await;
    store.upsert_cards(vec![card(150, Some(99), None, CardType::Recognition)]).await.unwrap();
    let q = load_queue(&store, &CardFilter::default(), LIMITS, t("2026-12-05T03:00:00.000Z"), tokyo()).await.unwrap();
    let ids: Vec<i64> = q.new_cards.iter().map(|i| i.card().id).collect();
    assert_eq!(ids, [101, 201]);
}

#[tokio::test]
async fn empty_store_has_no_cards() {
    let store = Store::open_in_memory().unwrap();
    let o = review_overview(&store, &CardFilter::default(), LIMITS, t("2026-12-05T03:00:00.000Z"), tokyo()).await.unwrap();
    assert!(!o.has_cards);
    assert_eq!(o.counts, ReviewCounts::default());
    let s = ReviewSession::start(store, &CardFilter::default(), LIMITS, tokyo(), None).await.unwrap().snapshot();
    assert_eq!(s.status, ReviewSessionStatus::Finished);
}

fn segs(v: &[(&str, bool)]) -> Vec<ReaderTextSegment> {
    v.iter().map(|(t, hit)| ReaderTextSegment { text: (*t).into(), hit: *hit }).collect()
}

fn word_item(card_type: CardType, w: Word, examples: Vec<Example>) -> ReviewItem {
    ReviewItem::Word { card: card(1, Some(w.id), None, card_type), word: w, examples }
}

#[test]
fn word_face_blanks_the_word_in_its_example() {
    let w = word(1, "猫", "ねこ");
    let item = word_item(CardType::Recall, w.clone(), vec![example(1, 1, "猫が好きです。", "猫", 0, 1)]);
    let CardFace::Word { face } = card_face(&item) else { panic!() };
    assert_eq!(face.card_type, CardType::Recall);
    assert_eq!(face.meaning, "猫；猫咪");
    assert!(!face.meaning_pending);
    assert!(face.is_new);
    assert_eq!(face.ruby.len(), 1);
    assert_eq!(face.ruby[0].r.as_deref(), Some("ねこ"));
    let ex = face.example.unwrap();
    assert_eq!(ex.segments, segs(&[("猫", true), ("が好きです。", false)]));
    assert_eq!(ex.cloze_segments, segs(&[("＿＿", true), ("が好きです。", false)]));
    assert_eq!(ex.example_id, Some(1));
    assert_eq!(ex.translation.as_deref(), Some("我喜欢猫。"));

    // Offsets that do not spell the surface: blank the lemma wherever it occurs.
    let item = word_item(CardType::Recall, w.clone(), vec![example(1, 1, "猫と猫。", "猫", 1, 2)]);
    let CardFace::Word { face } = card_face(&item) else { panic!() };
    let ex = face.example.unwrap();
    assert_eq!(ex.segments, segs(&[("猫と猫。", false)]));
    assert_eq!(ex.cloze_segments, segs(&[("＿＿", true), ("と", false), ("＿＿", true), ("。", false)]));

    // A longer surface gets one blank per character.
    let w2 = word(2, "食べる", "たべる");
    let item = word_item(CardType::Recognition, w2, vec![example(2, 2, "ご飯を食べました。", "食べ", 3, 5)]);
    let CardFace::Word { face } = card_face(&item) else { panic!() };
    assert_eq!(face.ruby.len(), 2, "okurigana split: 食(た)べる");
    let ex = face.example.unwrap();
    assert_eq!(ex.cloze_segments, segs(&[("ご飯を", false), ("＿＿", true), ("ました。", false)]));
}

#[test]
fn word_meaning_prefers_the_custom_meaning() {
    let mut w = word(1, "猫", "ねこ");
    w.meaning.zh = (1..=6).map(|i| format!("义{i}")).collect();
    assert_eq!(word_meaning_text(&w, CARD_MEANING_MAX), "义1；义2；义3；义4");
    w.custom_meaning = Some("  小猫  ".into());
    assert_eq!(word_meaning_text(&w, CARD_MEANING_MAX), "小猫");
    w.custom_meaning = Some("   ".into());
    w.meaning.zh.clear();
    w.meaning.pending = true;
    let CardFace::Word { face } = card_face(&word_item(CardType::Recognition, w, vec![])) else { panic!() };
    assert_eq!(face.meaning, "");
    assert!(face.meaning_pending);
    assert!(face.example.is_none());
}

#[test]
fn grammar_face_picks_my_sentence_and_needs_spans_for_cloze() {
    let point = grammar_point(51);
    let grammar = user_grammar(1, 51);
    let mine = vec![grammar_example(1, 1, vec![]), grammar_example(2, 1, vec![Span::new(4, 9)])];
    let mut c = card(201, None, Some(1), CardType::GrammarUsage);
    let item = |c: &Card, examples: Vec<GrammarExample>| ReviewItem::Grammar {
        card: c.clone(),
        grammar: grammar.clone(),
        point: point.clone(),
        examples,
    };

    // Usage, reps 0: my first sentence (no spans needed).
    let CardFace::Grammar { face } = card_face(&item(&c, mine.clone())) else { panic!() };
    assert!(!face.cloze);
    assert_eq!(face.meaning, "应该");
    assert_eq!(face.formation, "V-dict + ことだ");
    assert!(face.ai_translated);
    assert_eq!(face.note, None, "blank notes are dropped");
    let s = face.sentence.unwrap();
    assert!(s.mine);
    assert!(s.translation_pending);
    assert_eq!(s.segments, segs(&[("毎日運動することだ。", false)]));

    // Usage, reps 1: rotates to my second sentence.
    c.reps = 1;
    let CardFace::Grammar { face } = card_face(&item(&c, mine.clone())) else { panic!() };
    assert_eq!(face.sentence.unwrap().segments, segs(&[("毎日運動", false), ("することだ", true), ("。", false)]));

    // Cloze: only sentences with spans; my only one with spans.
    c.card_type = CardType::GrammarCloze;
    c.reps = 0;
    let CardFace::Grammar { face } = card_face(&item(&c, mine)) else { panic!() };
    assert!(face.cloze);
    let s = face.sentence.unwrap();
    assert_eq!(s.cloze_segments, segs(&[("毎日運動", false), ("＿＿＿＿＿", true), ("。", false)]));

    // Cloze without my sentences: the published example with spans.
    let CardFace::Grammar { face } = card_face(&item(&c, vec![grammar_example(1, 1, vec![])])) else { panic!() };
    let s = face.sentence.unwrap();
    assert!(!s.mine);
    assert_eq!(s.text, "毎日練習することだ。");
    assert_eq!(s.translation, None);
    assert!(!s.translation_pending);

    // Nothing usable.
    let mut bare = point.clone();
    bare.examples.clear();
    bare.meaning.zh = None;
    let face = match card_face(&ReviewItem::Grammar { card: c, grammar, point: bare, examples: vec![] }) {
        CardFace::Grammar { face } => face,
        _ => panic!(),
    };
    assert!(face.sentence.is_none());
    assert_eq!(face.meaning, "should");
    assert!(!face.ai_translated);
}
