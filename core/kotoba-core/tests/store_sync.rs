//! Applies the captured full `/sync` response (tests/fixtures/api/sync_full.json) to a file
//! database through the public async store API, then exercises the review queries on it.

use std::path::PathBuf;

use kotoba_core::model::time::parse_iso_ms;
use kotoba_core::model::*;
use kotoba_core::store::*;

fn sync_full() -> SyncResponse {
    let path: PathBuf =
        [env!("CARGO_MANIFEST_DIR"), "tests", "fixtures", "api", "sync_full.json"].iter().collect();
    let text = std::fs::read_to_string(&path).expect("read sync_full.json");
    serde_json::from_str(&text).expect("parse sync_full.json")
}

#[tokio::test]
async fn full_sync_fixture_round_trip() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = Store::open_in_dir(dir.path()).expect("open store");
    let response = sync_full();
    let server_time = response.server_time.to_string();
    let input = ApplySyncInput::from_response(
        response.clone(),
        true,
        vec![
            (keys::SINCE.into(), server_time.clone()),
            (keys::LAST_SYNC_AT.into(), "2026-12-05T06:39:04.000Z".into()),
        ],
    );
    let result = store.apply_sync(input).await.expect("apply sync");
    assert!(result.skipped_card_ids.is_empty());
    assert_eq!(store.get_state(keys::SINCE.into()).await.unwrap(), Some(server_time));

    // Every row comes back exactly as the server sent it.
    let detail = store.get_word_detail(1337).await.unwrap().expect("word 1337");
    assert_eq!(detail.word, response.words[0]);
    assert_eq!(detail.examples, response.examples);
    assert_eq!(detail.cards, response.cards[..2].to_vec());
    assert_eq!(store.get_user_grammar(275).await.unwrap(), Some(response.user_grammar[0].clone()));
    assert_eq!(
        store.get_grammar_point(276).await.unwrap(),
        Some(response.grammar_points[0].clone())
    );
    let ge = store.get_grammar_examples_for(vec![275]).await.unwrap();
    assert_eq!(ge.get(&275).cloned(), Some(response.grammar_examples.clone()));

    // Review queries: two new word cards + one new grammar card.
    let all_new =
        store.query_cards(CardQuery::new_cards(CardFilter::default(), None)).await.unwrap();
    assert_eq!(all_new.iter().map(|c| c.id).collect::<Vec<_>>(), vec![5, 6, 20]);
    let grammar_n3 = CardFilter { level: Some(JlptLevel::N3), ..Default::default() };
    assert_eq!(store.count_cards(CardQuery::new_cards(grammar_n3, None)).await.unwrap(), 1);
    let from_source = CardFilter { source_id: Some(3), ..Default::default() };
    assert_eq!(store.count_cards(CardQuery::new_cards(from_source, None)).await.unwrap(), 2);
    let now = parse_iso_ms("2026-12-05T06:40:00.000Z").unwrap();
    assert_eq!(
        store.count_cards(CardQuery::due(CardFilter::default(), now, None)).await.unwrap(),
        0
    );

    // Offline word list.
    let words = store
        .list_words(LocalWordFilter {
            level: Some(JlptLevel::Beyond),
            q: Some("案内".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(words.len(), 1);
    assert_eq!(store.count_words_by_status().await.unwrap().learning, 1);

    // Grade the grammar card offline, then a second full sync keeps its local state.
    let card = all_new[2].clone();
    let mut graded = card.clone();
    graded.state = CardState::Learning;
    graded.schedule_status = ScheduleStatus::Learning;
    graded.reps = 1;
    graded.due_at = now + 600_000;
    graded.last_review_at = Some(now);
    let review = LocalReview {
        card: graded.clone(),
        review: SyncReview {
            client_id: "8e0c7a52-1b0c-4a0e-9d8c-0f1b2c3d4e5f".into(),
            card_id: card.id,
            rating: ReviewRating::Good,
            reviewed_at: now,
            duration_ms: Some(3000),
        },
        history: ReviewHistoryEntry {
            client_id: "8e0c7a52-1b0c-4a0e-9d8c-0f1b2c3d4e5f".into(),
            card_id: card.id,
            word_id: None,
            user_grammar_id: card.user_grammar_id,
            card_type: card.card_type,
            rating: ReviewRating::Good,
            reviewed_at_ms: now,
            was_new: true,
            duration_ms: Some(3000),
        },
    };
    store.apply_local_review(review).await.unwrap();
    let tz = parse_time_zone("Asia/Shanghai").unwrap();
    assert_eq!(
        store.new_cards_today(now, tz).await.unwrap(),
        NewCardsToday { word: 0, grammar: 1 }
    );

    let again =
        store.apply_sync(ApplySyncInput::from_response(sync_full(), true, vec![])).await.unwrap();
    assert_eq!(again.skipped_card_ids, vec![20]);
    assert_eq!(store.get_card(20).await.unwrap(), Some(graded));
    assert_eq!(store.count_pending_reviews().await.unwrap(), 1);

    // Logout wipes the account data.
    store.reset().await.unwrap();
    assert_eq!(store.get_word(1337).await.unwrap(), None);
    assert_eq!(store.count_pending_reviews().await.unwrap(), 0);
}
