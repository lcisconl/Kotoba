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

/// Mounts login + sync on `server` and signs `core` in there (a server / account switch).
async fn login_to(core: &KotobaCore, server: &MockServer) {
    let mut auth = fixture("auth_result.json");
    auth["accessTokenExpiresAt"] = json!(format_iso_ms(now_ms() + 3_600_000));
    Mock::given(method("POST")).and(path("/api/auth/login")).respond_with(ResponseTemplate::new(200).set_body_json(auth)).mount(server).await;
    Mock::given(method("POST")).and(path("/api/sync")).respond_with(ResponseTemplate::new(200).set_body_json(fixture("sync_full.json"))).mount(server).await;
    core.login(server.uri(), "bob".into(), "password-1".into()).await.unwrap();
}

#[tokio::test]
async fn offline_word_list_fallback_only_answers_the_first_page() {
    let env = signed_in_and_synced().await;
    go_offline(&env).await;
    let first = env.core.list_words(WordsQuery::default()).await.unwrap();
    assert!(first.offline && !first.items.is_empty());
    // A load-more page must not append the local rows to the server pages already shown.
    let more = env.core.list_words(WordsQuery { cursor: Some("30".into()), ..Default::default() }).await;
    assert!(matches!(more, Err(CoreError::Network { .. })), "{more:?}");
}

#[tokio::test]
async fn a_failed_status_follow_up_still_announces_the_added_word() {
    let env = signed_in_and_synced().await;
    let mut word = fixture("sync_full.json")["words"][0].clone();
    word["id"] = json!(4343);
    word["status"] = json!("learning");
    Mock::given(method("POST")).and(path("/api/words")).respond_with(ResponseTemplate::new(201).set_body_json(word)).mount(&env.server).await;
    Mock::given(method("PATCH")).and(path("/api/words/4343")).respond_with(ResponseTemplate::new(503)).mount(&env.server).await;
    let before = env.events.count(|e| matches!(e, CoreEvent::LibraryChanged));
    let body = crate::model::AddWord {
        lemma: "犬".into(),
        reading: "いぬ".into(),
        pos: crate::model::PosCategory::Noun,
        verb_class: None,
        suru: Some(false),
        jmdict_id: None,
        sentence: None,
        tags: None,
        card_types: None,
    };
    let res = env.core.add_word_with_status(body, crate::model::WordStatus::Known).await;
    assert!(matches!(res, Err(CoreError::Server { status: 503, .. })), "{res:?}");
    assert!(env.events.count(|e| matches!(e, CoreEvent::LibraryChanged)) > before, "the add was announced");
    assert!(env.core.store.get_word(4343).await.unwrap().is_some(), "the added word is cached");
}

#[tokio::test]
async fn cached_audio_never_waits_for_the_voice_list() {
    let env = signed_in_and_synced().await;
    Mock::given(method("GET"))
        .and(path("/api/tts/voices"))
        .respond_with(ResponseTemplate::new(503).set_delay(Duration::from_millis(1500)))
        .mount(&env.server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/tts/word/7"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![1u8; 64]))
        .mount(&env.server)
        .await;
    let target = crate::media::AudioTarget::Word { word_id: 7, text: "猫".into(), reading: Some("ねこ".into()) };
    for _ in 0..2 {
        let started = std::time::Instant::now();
        let file = env.core.audio_file(target.clone()).await.unwrap();
        assert!(started.elapsed() < Duration::from_millis(1000), "audio delayed by /tts/voices: {:?}", started.elapsed());
        assert_eq!(file.credit, None, "no list known yet");
    }
}

#[tokio::test]
async fn clear_audio_cache_keeps_images() {
    let env = signed_in_and_synced().await;
    Mock::given(method("GET"))
        .and(path("/api/tts/word/7"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![1u8; 64]))
        .mount(&env.server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/sources/12/image"))
        .respond_with(ResponseTemplate::new(200).insert_header("content-type", "image/png").set_body_bytes(b"picture".to_vec()))
        .mount(&env.server)
        .await;
    let target = crate::media::AudioTarget::Word { word_id: 7, text: "猫".into(), reading: Some("ねこ".into()) };
    env.core.audio_file(target).await.unwrap();
    env.core.source_image(12).await.unwrap();
    let before = env.core.cache_usage();
    assert_eq!(before.audio_bytes, 64);
    assert_eq!(before.image_bytes, 7);
    env.core.clear_audio_cache().unwrap();
    let after = env.core.cache_usage();
    assert_eq!(after.audio_bytes, 0);
    assert_eq!(after.image_bytes, 7, "images are kept");
}

#[tokio::test]
async fn voices_are_cached_per_server_and_used_for_credits() {
    let env = signed_in_and_synced().await;
    Mock::given(method("GET"))
        .and(path("/api/tts/voices"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("tts_voices.json")))
        .expect(1)
        .mount(&env.server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/tts/word/7"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![1u8; 64]))
        .mount(&env.server)
        .await;
    let first = env.core.list_voices().await.unwrap();
    assert_eq!(first.len(), 3);
    assert_eq!(env.core.list_voices().await.unwrap(), first, "served from the cache");
    let target = crate::media::AudioTarget::Word { word_id: 7, text: "猫".into(), reading: Some("ねこ".into()) };
    assert_eq!(env.core.audio_file(target).await.unwrap().credit.as_deref(), Some("VOICEVOX:ずんだもん"));

    // Another server: its own list, never the previous server's.
    let other = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/tts/voices"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([{"id": 3, "speaker": "春日部つむぎ", "style": "ノーマル"}])))
        .mount(&other)
        .await;
    login_to(&env.core, &other).await;
    let voices = env.core.list_voices().await.unwrap();
    assert_eq!(voices.len(), 1);
    assert_eq!(voices[0].speaker, "春日部つむぎ");

    // Offline on that server: the last list of that server.
    drop(other);
    assert_eq!(env.core.voices.known().await.unwrap()[0].speaker, "春日部つむぎ");
}

#[tokio::test]
async fn source_images_are_not_shared_between_servers() {
    let env = signed_in_and_synced().await;
    Mock::given(method("GET"))
        .and(path("/api/sources/12/image"))
        .respond_with(ResponseTemplate::new(200).insert_header("content-type", "image/png").set_body_bytes(b"server-one".to_vec()))
        .mount(&env.server)
        .await;
    let a = env.core.source_image(12).await.unwrap();
    assert_eq!(std::fs::read(&a).unwrap(), b"server-one");

    let other = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/sources/12/image"))
        .respond_with(ResponseTemplate::new(200).insert_header("content-type", "image/png").set_body_bytes(b"server-two".to_vec()))
        .mount(&other)
        .await;
    login_to(&env.core, &other).await;
    let b = env.core.source_image(12).await.unwrap();
    assert_ne!(a, b);
    assert_eq!(std::fs::read(&b).unwrap(), b"server-two");
    // Both live under the one images directory (cache size / clear cover them).
    assert_eq!(env.core.cache_usage().image_bytes, 20);
    env.core.clear_cache().unwrap();
    assert_eq!(env.core.cache_usage().image_bytes, 0);
}

#[tokio::test]
async fn works_list_import_and_part_position() {
    let env = signed_in_and_synced().await;
    let summary = json!({
        "id": 2, "title": "魔法使いの夜", "createdAt": "2026-12-06T01:02:03.000Z", "charCount": 571241,
        "partCount": 3, "readyCount": 2, "chapterCount": 2, "lastSourceId": 141, "lastIndex": 1, "difficulty": null
    });
    let detail = json!({
        "work": summary,
        "parts": [
            {"sourceId": 140, "index": 0, "chapter": "序章", "title": "序章", "charCount": 3900, "ready": true, "difficulty": null},
            {"sourceId": 141, "index": 1, "chapter": "第一章", "title": "第一章 (1/2)", "charCount": 4100, "ready": true, "difficulty": null},
            {"sourceId": 142, "index": 2, "chapter": "第一章", "title": "第一章 (2/2)", "charCount": 2000, "ready": false, "difficulty": null}
        ]
    });
    Mock::given(method("GET"))
        .and(path("/api/works"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": [summary], "nextCursor": null})))
        .mount(&env.server)
        .await;
    Mock::given(method("GET")).and(path("/api/works/2")).respond_with(ResponseTemplate::new(200).set_body_json(detail.clone())).mount(&env.server).await;
    Mock::given(method("POST")).and(path("/api/works")).respond_with(ResponseTemplate::new(201).set_body_json(detail.clone())).mount(&env.server).await;
    Mock::given(method("DELETE")).and(path("/api/works/2")).respond_with(ResponseTemplate::new(204)).mount(&env.server).await;
    let mut part = fixture("analyze_text.json");
    let mut source = fixture("sources.json")["items"][0].clone();
    source["id"] = json!(141);
    source["type"] = json!("text");
    part["source"] = source;
    part["work"] = json!({"id": 2, "title": "魔法使いの夜", "chapter": "第一章", "index": 1, "count": 3, "prevSourceId": 140, "nextSourceId": 142});
    Mock::given(method("GET")).and(path("/api/sources/141")).respond_with(ResponseTemplate::new(200).set_body_json(part)).mount(&env.server).await;

    let page = env.core.list_works(None).await.unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].last_source_id, Some(141));
    let toc = env.core.get_work(2).await.unwrap();
    assert_eq!(toc.parts.len(), 3);
    assert!(!toc.parts[2].ready);

    let before = env.events.count(|e| matches!(e, CoreEvent::LibraryChanged));
    let imported = env.core.import_work_file("第一章\n本文".as_bytes().to_vec(), Some("mahoyo.txt".into()), None).await.unwrap();
    assert_eq!(imported.work.id, 2);
    env.core.import_work_text("本文".into(), Some(" 魔法使いの夜 ".into())).await.unwrap();
    assert_eq!(env.events.count(|e| matches!(e, CoreEvent::LibraryChanged)), before + 2);
    let posts: Vec<_> =
        env.server.received_requests().await.unwrap().into_iter().filter(|r| r.method.as_str() == "POST" && r.url.path() == "/api/works").collect();
    assert_eq!(posts.len(), 2);
    let ct = posts[0].headers.get("content-type").unwrap().to_str().unwrap().to_owned();
    assert!(ct.starts_with("multipart/form-data"), "{ct}");
    let body: Value = serde_json::from_slice(&posts[1].body).unwrap();
    assert_eq!(body, json!({"title": "魔法使いの夜", "text": "本文"}));

    // Local validation, with user-facing texts.
    let empty = env.core.import_work_text("  \n".into(), None).await.unwrap_err();
    assert_eq!(empty.user_message(), "文本不能为空");
    let big = env.core.import_work_file(vec![b'a'; crate::model::limits::WORK_FILE_MAX_BYTES + 1], None, None).await.unwrap_err();
    assert_eq!(big.user_message(), "文件不能超过 12 MB");

    let reader = env.core.open_source(141).await.unwrap();
    let pos = reader.summary().work.unwrap();
    assert_eq!((pos.index, pos.count, pos.prev_source_id, pos.next_source_id), (1, 3, Some(140), Some(142)));

    env.core.delete_work(2).await.unwrap();
}
