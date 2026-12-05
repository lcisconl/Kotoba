//! Offline tests of the sync engine and session against a wiremock server: full first sync,
//! incremental `since`, partial accept + orphaned reviews, coalescing of concurrent calls, and
//! the account-switch wipe.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kotoba_core::api::ApiClient;
use kotoba_core::events::EventHub;
use kotoba_core::model::time::now_ms;
use kotoba_core::model::*;
use kotoba_core::session::{SecureStore, SecureTokenStore, Session, SessionStatus};
use kotoba_core::store::{LocalReview, ReviewHistoryEntry, Store, keys};
use kotoba_core::sync::{SyncEngine, SyncOutcome, SyncPhase};
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

#[derive(Default)]
struct MapSecure(Mutex<HashMap<String, String>>);

impl SecureStore for MapSecure {
    fn get(&self, key: String) -> Option<String> {
        self.0.lock().unwrap().get(&key).cloned()
    }
    fn set(&self, key: String, value: String) {
        self.0.lock().unwrap().insert(key, value);
    }
    fn delete(&self, key: String) {
        self.0.lock().unwrap().remove(&key);
    }
}

fn fixture(name: &str) -> Value {
    let raw = std::fs::read_to_string(format!("{}/tests/fixtures/api/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    serde_json::from_str(&raw).unwrap()
}

struct Env {
    store: Store,
    session: Session,
    engine: SyncEngine,
}

async fn signed_in(server: &MockServer) -> Env {
    let tokens = Arc::new(SecureTokenStore::new(Arc::new(MapSecure::default())));
    let api = ApiClient::new(Some(&server.uri()), "Asia/Tokyo", tokens).unwrap();
    let store = Store::open_in_memory().unwrap();
    let hub = EventHub::new();
    let session = Session::new(api.clone(), store.clone(), hub.clone(), "test device".into());
    let mut auth = fixture("auth_result.json");
    auth["accessTokenExpiresAt"] = json!(time::format_iso_ms(now_ms() + 3_600_000));
    Mock::given(method("POST")).and(path("/api/auth/login")).respond_with(ResponseTemplate::new(200).set_body_json(auth)).mount(server).await;
    session.login(&server.uri(), "alice", "password-1").await.unwrap();
    let engine = SyncEngine::new(api, store.clone(), session.clone(), hub);
    Env { store, session, engine }
}

/// A sync response with the given accepted ids and server time, the rest from the fixture.
fn sync_response(accepted: &[String], server_time: &str, full: bool) -> Value {
    let mut v = fixture("sync_full.json");
    v["accepted"] = json!(accepted);
    v["serverTime"] = json!(server_time);
    if !full {
        for k in ["words", "examples", "cards", "userGrammar", "grammarExamples", "grammarPoints"] {
            v[k] = json!([]);
        }
    }
    v
}

#[tokio::test]
async fn first_sync_is_full_and_stores_since() {
    let server = MockServer::start().await;
    let env = signed_in(&server).await;
    assert_eq!(env.session.state().status, SessionStatus::SignedIn);
    let bodies = Arc::new(Mutex::new(Vec::<Value>::new()));
    let seen = bodies.clone();
    Mock::given(method("POST"))
        .and(path("/api/sync"))
        .respond_with(move |req: &Request| {
            let body: Value = serde_json::from_slice(&req.body).unwrap();
            let first = seen.lock().unwrap().is_empty();
            seen.lock().unwrap().push(body);
            ResponseTemplate::new(200).set_body_json(sync_response(&[], if first { "2026-12-05T04:00:00.000Z" } else { "2026-12-05T05:00:00.000Z" }, first))
        })
        .mount(&server)
        .await;

    let outcome = env.engine.sync_now(false).await;
    let SyncOutcome::Ok { pulled_cards, pulled_words, .. } = outcome else { panic!("{outcome:?}") };
    let full = fixture("sync_full.json");
    assert_eq!(pulled_cards as usize, full["cards"].as_array().unwrap().len());
    assert_eq!(pulled_words as usize, full["words"].as_array().unwrap().len());
    let since = env.store.get_state(keys::SINCE.into()).await.unwrap().unwrap();
    assert_eq!(since.parse::<i64>().unwrap(), time::parse_iso_ms("2026-12-05T04:00:00.000Z").unwrap());
    assert_eq!(env.engine.status().phase, SyncPhase::Idle);
    assert!(env.engine.status().last_sync_at.is_some());

    // Second sync is incremental: `since` is the previous serverTime, the device id is stable.
    env.engine.sync_now(false).await;
    let bodies = bodies.lock().unwrap().clone();
    assert_eq!(bodies[0]["since"], Value::Null);
    assert_eq!(bodies[1]["since"], json!("2026-12-05T04:00:00.000Z"));
    assert_eq!(bodies[0]["deviceId"], bodies[1]["deviceId"]);
    // Incremental responses do not wipe the cache.
    let cards = env.store.query_cards(kotoba_core::store::CardQuery::new_cards(Default::default(), None)).await.unwrap().len()
        + env.store.query_cards(kotoba_core::store::CardQuery::due(Default::default(), i64::MAX / 2, None)).await.unwrap().len();
    assert!(cards > 0);
}

#[tokio::test]
async fn accepted_reviews_leave_the_queue_and_orphans_are_dropped() {
    let server = MockServer::start().await;
    let env = signed_in(&server).await;
    let accepted = Arc::new(Mutex::new(Vec::<String>::new()));
    let acc = accepted.clone();
    Mock::given(method("POST"))
        .and(path("/api/sync"))
        .respond_with(move |_req: &Request| {
            ResponseTemplate::new(200).set_body_json(sync_response(&acc.lock().unwrap(), "2026-12-05T04:00:00.000Z", false))
        })
        .mount(&server)
        .await;
    // Seed cards with a full response first.
    Mock::given(method("POST")).and(path("/api/sync")).respond_with(ResponseTemplate::new(200).set_body_json(sync_response(&[], "2026-12-05T03:00:00.000Z", true))).up_to_n_times(1).with_priority(1).mount(&server).await;
    env.engine.sync_now(false).await;

    let cards: Vec<Card> = serde_json::from_value(fixture("sync_full.json")["cards"].clone()).unwrap();
    assert!(cards.len() >= 2);
    let review = |card: &Card, id: &str| LocalReview {
        card: card.clone(),
        review: SyncReview { client_id: id.into(), card_id: card.id, rating: ReviewRating::Good, reviewed_at: now_ms(), duration_ms: Some(1200) },
        history: ReviewHistoryEntry {
            client_id: id.into(),
            card_id: card.id,
            word_id: card.word_id,
            user_grammar_id: card.user_grammar_id,
            card_type: card.card_type,
            rating: ReviewRating::Good,
            reviewed_at_ms: now_ms(),
            was_new: true,
            duration_ms: Some(1200),
        },
    };
    env.store.apply_local_review(review(&cards[0], "aaaaaaaa-0000-4000-8000-000000000001")).await.unwrap();
    env.store.apply_local_review(review(&cards[1], "aaaaaaaa-0000-4000-8000-000000000002")).await.unwrap();
    // The second card disappears locally (deleted on the server): its review can never be accepted.
    let mut gone = cards[1].clone();
    gone.deleted_at = Some(now_ms());
    env.store.call(move |c| { c.upsert_cards(&[gone]) }).await.unwrap();
    assert_eq!(env.engine.refresh_pending_count().await, 2);

    *accepted.lock().unwrap() = vec!["aaaaaaaa-0000-4000-8000-000000000001".into()];
    let outcome = env.engine.sync_now(false).await;
    assert!(matches!(outcome, SyncOutcome::Ok { pushed: 1, .. }), "{outcome:?}");
    assert_eq!(env.store.count_pending_reviews().await.unwrap(), 0);
    assert_eq!(env.engine.status().pending_count, 0);
}

#[tokio::test]
async fn concurrent_calls_coalesce_into_one_extra_pass() {
    let server = MockServer::start().await;
    let env = signed_in(&server).await;
    let calls = Arc::new(AtomicU32::new(0));
    let c = calls.clone();
    Mock::given(method("POST"))
        .and(path("/api/sync"))
        .respond_with(move |_req: &Request| {
            c.fetch_add(1, Ordering::SeqCst);
            ResponseTemplate::new(200).set_body_json(sync_response(&[], "2026-12-05T04:00:00.000Z", false)).set_delay(Duration::from_millis(300))
        })
        .mount(&server)
        .await;
    let e1 = env.engine.clone();
    let first = tokio::spawn(async move { e1.sync_now(false).await });
    tokio::time::sleep(Duration::from_millis(80)).await;
    let (e2, e3) = (env.engine.clone(), env.engine.clone());
    let second = tokio::spawn(async move { e2.sync_now(false).await });
    let third = tokio::spawn(async move { e3.sync_now(false).await });
    for h in [first, second, third] {
        assert!(matches!(h.await.unwrap(), SyncOutcome::Ok { .. }));
    }
    assert_eq!(calls.load(Ordering::SeqCst), 2, "one pass in flight + one pass for both waiters");
}

#[tokio::test]
async fn offline_sync_reports_offline_and_skips_when_signed_out() {
    let server = MockServer::start().await;
    let env = signed_in(&server).await;
    // Nothing listens on port 9 (discard): the connection is refused.
    env.session.set_server_url("http://127.0.0.1:9").await.unwrap();
    let outcome = env.engine.sync_now(false).await;
    assert!(matches!(outcome, SyncOutcome::Error { offline: true, .. }), "{outcome:?}");
    assert_eq!(env.engine.status().phase, SyncPhase::Offline);

    env.session.logout().await.unwrap();
    assert_eq!(env.session.state().status, SessionStatus::SignedOut);
    assert!(matches!(env.engine.sync_now(false).await, SyncOutcome::Skipped { .. }));
}

#[tokio::test]
async fn a_different_account_wipes_local_data() {
    let server = MockServer::start().await;
    let env = signed_in(&server).await;
    env.store.set_state(keys::SINCE.into(), Some("123".into())).await.unwrap();
    // Same account again: data kept.
    env.session.logout().await.unwrap();
    env.session.login(&server.uri(), "alice", "password-1").await.unwrap();
    assert_eq!(env.store.get_state(keys::SINCE.into()).await.unwrap().as_deref(), Some("123"));
    // Another user id: wiped.
    let mut other = fixture("auth_result.json");
    other["accessTokenExpiresAt"] = json!(time::format_iso_ms(now_ms() + 3_600_000));
    other["user"]["id"] = json!(other["user"]["id"].as_i64().unwrap() + 1000);
    server.reset().await;
    Mock::given(method("POST")).and(path("/api/auth/login")).respond_with(ResponseTemplate::new(200).set_body_json(other)).mount(&server).await;
    env.session.logout().await.ok();
    env.session.login(&server.uri(), "bob", "password-2").await.unwrap();
    assert_eq!(env.store.get_state(keys::SINCE.into()).await.unwrap(), None);
}
