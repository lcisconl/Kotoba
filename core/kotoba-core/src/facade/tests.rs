//! Facade tests against a wiremock server: login + first sync, offline fallbacks of the
//! library / word detail / stats screens, the review filter preference and listener events.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;
use crate::model::time::format_iso_ms;
use crate::model::{CardType, JlptLevel, ReviewRating, WordsQuery};
use crate::review::ReviewSessionStatus;
use crate::store::{CardFilter, CardSubject};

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

#[derive(Default)]
struct Events(Mutex<Vec<CoreEvent>>);

impl CoreListener for Events {
    fn on_event(&self, event: CoreEvent) {
        self.0.lock().unwrap().push(event);
    }
}

impl Events {
    fn count(&self, f: impl Fn(&CoreEvent) -> bool) -> usize {
        self.0.lock().unwrap().iter().filter(|e| f(e)).count()
    }
}

fn fixture(name: &str) -> Value {
    let raw = std::fs::read_to_string(format!("{}/tests/fixtures/api/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    serde_json::from_str(&raw).unwrap()
}

struct Env {
    core: Arc<KotobaCore>,
    server: MockServer,
    events: Arc<Events>,
    _dir: tempfile::TempDir,
}

async fn signed_in_and_synced() -> Env {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    let config = CoreConfig {
        data_dir: dir.path().to_string_lossy().into_owned(),
        device_name: "test".into(),
        platform: "android".into(),
        time_zone: "Asia/Tokyo".into(),
    };
    let core = KotobaCore::with_store(config, Arc::new(MapSecure::default()), Store::open_in_memory().unwrap()).unwrap();
    let events = Arc::new(Events::default());
    core.set_listener(Some(events.clone()));
    let mut auth = fixture("auth_result.json");
    auth["accessTokenExpiresAt"] = json!(format_iso_ms(now_ms() + 3_600_000));
    Mock::given(method("POST")).and(path("/api/auth/login")).respond_with(ResponseTemplate::new(200).set_body_json(auth)).mount(&server).await;
    Mock::given(method("POST")).and(path("/api/sync")).respond_with(ResponseTemplate::new(200).set_body_json(fixture("sync_full.json"))).mount(&server).await;
    let state = core.login(server.uri(), "alice".into(), "password-1".into()).await.unwrap();
    assert_eq!(state.status, crate::session::SessionStatus::SignedIn);
    // The background sync started by login and this one coalesce.
    assert!(matches!(core.sync_now(false).await, SyncOutcome::Ok { .. }));
    Env { core, server, events, _dir: dir }
}

async fn go_offline(env: &Env) {
    env.core.session.set_server_url("http://127.0.0.1:9").await.unwrap();
}

#[tokio::test]
async fn library_word_detail_and_stats_fall_back_offline() {
    let env = signed_in_and_synced().await;
    let word_id = fixture("sync_full.json")["words"][0]["id"].as_i64().unwrap();
    go_offline(&env).await;

    let page = env.core.list_words(WordsQuery::default()).await.unwrap();
    assert!(page.offline);
    assert_eq!(page.next_cursor, None);
    assert!(page.items.iter().any(|w| w.id == word_id));

    let detail = env.core.word_detail(word_id).await.unwrap();
    assert!(detail.read_only);
    assert!(detail.lookup.is_none());
    assert_eq!(detail.cards.len(), 2);

    let stats = env.core.stats(7).await.unwrap();
    assert!(stats.offline);
    assert_eq!(stats.stats.daily.len(), 7);
    assert_eq!(stats.streak, 0);

    // Not cached anywhere: the network error comes through.
    assert!(matches!(env.core.word_detail(999_999).await, Err(CoreError::Network { .. })));
}

#[tokio::test]
async fn review_session_through_the_facade_notifies_the_ui() {
    let env = signed_in_and_synced().await;
    let overview = env.core.review_overview(CardFilter::default()).await.unwrap();
    assert!(overview.has_cards);
    assert_eq!(overview.counts.new_count, 3, "two word cards + one grammar card");
    assert_eq!(overview.limits.daily_new_limit, env.core.settings().daily_new_limit);

    let session = env.core.start_review(CardFilter::default()).await.unwrap();
    let snap = session.snapshot();
    assert_eq!(snap.status, ReviewSessionStatus::Active);
    let card_id = snap.card.unwrap().id;
    session.rate(card_id, ReviewRating::Good).await.unwrap();
    for _ in 0..50 {
        if env.core.sync_status().pending_count == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(env.core.sync_status().pending_count, 1);
    assert!(env.events.count(|e| matches!(e, CoreEvent::ReviewDataChanged)) > 0);
    assert!(env.events.count(|e| matches!(e, CoreEvent::SessionChanged { .. })) > 0);
    let after = env.core.review_overview(CardFilter::default()).await.unwrap();
    assert_eq!(after.reviewed_today, 1);
    assert_eq!(after.counts.new_introduced_today, 1);
}

#[tokio::test]
async fn review_filter_is_stored_in_the_expo_shape() {
    let env = signed_in_and_synced().await;
    assert_eq!(env.core.review_filter().await.unwrap(), CardFilter::default());
    let filter = CardFilter {
        subject: Some(CardSubject::Grammar),
        level: Some(JlptLevel::N3),
        types: Some(vec![CardType::GrammarCloze]),
        ..Default::default()
    };
    env.core.set_review_filter(filter.clone()).await.unwrap();
    assert_eq!(env.core.review_filter().await.unwrap(), filter);
    let raw = env.core.store.get_pref("review.filter".into()).await.unwrap().unwrap();
    assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(), json!({"subject": "grammar", "level": "N3", "types": ["grammar_cloze"]}));
    assert_eq!(super::review::review_filter_count(&filter), 3);
    // UI prefs are namespaced away from the core's own prefs.
    env.core.set_pref("review.autoplay".into(), Some("true".into())).await.unwrap();
    assert_eq!(env.core.get_pref("review.autoplay".into()).await.unwrap().as_deref(), Some("true"));
    assert_eq!(env.core.store.get_pref("review.autoplay".into()).await.unwrap(), None);
}

#[tokio::test]
async fn adding_a_word_caches_it_and_announces_the_change() {
    let env = signed_in_and_synced().await;
    let mut word = fixture("sync_full.json")["words"][0].clone();
    word["id"] = json!(4242);
    word["lemma"] = json!("猫");
    Mock::given(method("POST")).and(path("/api/words")).respond_with(ResponseTemplate::new(201).set_body_json(word)).mount(&env.server).await;
    let mut known = fixture("sync_full.json")["words"][0].clone();
    known["id"] = json!(4242);
    known["status"] = json!("known");
    Mock::given(method("PATCH")).and(path("/api/words/4242")).respond_with(ResponseTemplate::new(200).set_body_json(known)).mount(&env.server).await;
    let body = crate::model::AddWord {
        lemma: "猫".into(),
        reading: "ねこ".into(),
        pos: crate::model::PosCategory::Noun,
        verb_class: None,
        suru: Some(false),
        jmdict_id: None,
        sentence: None,
        tags: None,
        card_types: None,
    };
    let w = env.core.add_word_with_status(body, crate::model::WordStatus::Known).await.unwrap();
    assert_eq!(w.status, crate::model::WordStatus::Known);
    assert_eq!(env.core.store.get_word(4242).await.unwrap().unwrap().status, crate::model::WordStatus::Known);
    assert!(env.events.count(|e| matches!(e, CoreEvent::LibraryChanged)) > 0);
}
