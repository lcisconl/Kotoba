//! Offline tests of `kotoba_core::api` against a wiremock server: headers, token refresh
//! (proactive, reactive, single-flight, retry once, rejection), error mapping, multipart upload,
//! binary bodies and the polling helpers.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use kotoba_core::CoreError;
use kotoba_core::api::{
    ApiClient, AuthEvents, CancelToken, ImageUpload, MemoryTokenStore, PollOptions, TokenStore, Tokens,
};
use kotoba_core::model::time::{format_iso_ms, now_ms};
use kotoba_core::model::*;
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

// ---------------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------------

#[derive(Default)]
struct Events {
    lost: AtomicU32,
    users: AtomicU32,
}

impl AuthEvents for Events {
    fn on_auth_lost(&self) {
        self.lost.fetch_add(1, Ordering::SeqCst);
    }
    fn on_user_updated(&self, _user: &User) {
        self.users.fetch_add(1, Ordering::SeqCst);
    }
}

struct Fixture {
    api: ApiClient,
    store: Arc<MemoryTokenStore>,
    events: Arc<Events>,
}

fn tokens(access: &str, expires_in_ms: Option<i64>, refresh: &str) -> Tokens {
    Tokens {
        access_token: Some(access.into()),
        access_token_expires_at: expires_in_ms.map(|d| now_ms() + d),
        refresh_token: refresh.into(),
    }
}

fn fixture(server: &MockServer, initial: Option<Tokens>) -> Fixture {
    let store = Arc::new(MemoryTokenStore::new(initial));
    let api = ApiClient::new(Some(&server.uri()), "Europe/Berlin", store.clone()).unwrap();
    let events = Arc::new(Events::default());
    api.set_auth_events(Some(events.clone()));
    Fixture { api, store, events }
}

fn user_json() -> Value {
    serde_json::from_str(include_str!("fixtures/api/me.json")).unwrap()
}

fn auth_json(access: &str, refresh: &str) -> Value {
    json!({
        "accessToken": access,
        "accessTokenExpiresAt": format_iso_ms(now_ms() + 15 * 60 * 1000),
        "refreshToken": refresh,
        "user": user_json(),
    })
}

fn problem(status: u16, code: &str, title: &str) -> ResponseTemplate {
    ResponseTemplate::new(status)
        .insert_header("content-type", "application/problem+json; charset=utf-8")
        .set_body_string(json!({"title": title, "status": status, "code": code}).to_string())
}

fn ok_json(v: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(v)
}

fn bearer(token: &str) -> wiremock::matchers::HeaderExactMatcher {
    header("authorization", format!("Bearer {token}").as_str())
}

fn word_json(id: i64) -> Value {
    json!({
        "id": id, "lemma": "食べる", "reading": "たべる", "pos": "verb", "verbClass": "ichidan",
        "suru": false, "jmdictId": 1358280, "status": "learning", "tags": [], "customMeaning": null,
        "mnemonic": null, "meaning": {"source": "tomoshi", "zh": ["吃"], "pending": false},
        "level": "N5", "levelEstimated": false, "difficultyScore": 3.0, "pitch": [2],
        "createdAt": "2026-12-05T06:39:27.629Z", "updatedAt": "2026-12-05T06:39:27.629Z", "deletedAt": null
    })
}

fn server_error(e: CoreError) -> (u16, Option<String>, String, Option<String>) {
    match e {
        CoreError::Server { status, code, title, detail } => (status, code, title, detail),
        other => panic!("expected CoreError::Server, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------------
// Headers & URLs
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn sends_bearer_accept_and_timezone() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/me"))
        .and(bearer("acc1"))
        .and(header("x-timezone", "Europe/Berlin"))
        .and(|r: &Request| {
            r.headers.get("accept").and_then(|v| v.to_str().ok()) == Some("application/json, application/problem+json")
        })
        .respond_with(ok_json(user_json()))
        .expect(1)
        .mount(&server)
        .await;
    let f = fixture(&server, Some(tokens("acc1", Some(10 * 60_000), "r1")));
    let me = f.api.me().await.unwrap();
    assert_eq!(me.username, "admin");
    assert_eq!(me.settings.my_level, Some(JlptLevel::N2));
}

#[tokio::test]
async fn base_url_with_api_suffix_and_query_encoding() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/words"))
        .and(query_param("q", "食べる"))
        .and(query_param("sourceId", "5"))
        .and(query_param("sort", "kana"))
        .and(|r: &Request| !r.url.query().unwrap_or("").contains("level"))
        .respond_with(ok_json(json!({"items": [word_json(1)], "nextCursor": "abc"})))
        .expect(1)
        .mount(&server)
        .await;
    let store = Arc::new(MemoryTokenStore::new(Some(tokens("acc1", None, "r1"))));
    let api = ApiClient::new(Some(&format!("{}/api/", server.uri())), "", store).unwrap();
    assert_eq!(api.time_zone(), "Asia/Tokyo");
    let page = api
        .list_words(&WordsQuery {
            q: Some("食べる".into()),
            source_id: Some(5),
            sort: Some(WordSort::Kana),
            tag: Some(String::new()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.next_cursor.as_deref(), Some("abc"));
}

#[tokio::test]
async fn auth_endpoints_send_no_bearer_and_store_tokens() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/auth/login"))
        .and(body_json(json!({"username": "alice", "password": "pw-12345678", "deviceName": "Pixel"})))
        .and(|r: &Request| !r.headers.contains_key("authorization"))
        .respond_with(ok_json(auth_json("acc1", "r1")))
        .expect(1)
        .mount(&server)
        .await;
    let f = fixture(&server, None);
    assert!(!f.api.has_session().unwrap());
    let result = f.api.login("alice", "pw-12345678", "Pixel").await.unwrap();
    assert_eq!(result.user.username, "admin");
    let stored = f.store.load().unwrap().unwrap();
    assert_eq!(stored.access_token.as_deref(), Some("acc1"));
    assert_eq!(stored.refresh_token, "r1");
    assert!(f.api.has_session().unwrap());
    assert_eq!(f.events.users.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn wrong_password_is_a_server_error_without_refresh() {
    let server = MockServer::start().await;
    Mock::given(path("/api/auth/login"))
        .respond_with(problem(401, "invalid_credentials", "用户名或密码错误"))
        .mount(&server)
        .await;
    Mock::given(path("/api/auth/refresh")).respond_with(ok_json(auth_json("x", "y"))).expect(0).mount(&server).await;
    let f = fixture(&server, None);
    let (status, code, title, _) = server_error(f.api.login("alice", "wrong-password", "Pixel").await.unwrap_err());
    assert_eq!((status, code.as_deref(), title.as_str()), (401, Some("invalid_credentials"), "用户名或密码错误"));
    assert!(f.store.load().unwrap().is_none());
}

#[tokio::test]
async fn logout_revokes_and_clears_even_when_the_server_fails() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/auth/logout"))
        .and(body_json(json!({"refreshToken": "r1"})))
        .respond_with(ResponseTemplate::new(503))
        .expect(1)
        .mount(&server)
        .await;
    let f = fixture(&server, Some(tokens("acc1", None, "r1")));
    f.api.logout().await.unwrap();
    assert!(f.store.load().unwrap().is_none());
    assert_eq!(f.events.lost.load(Ordering::SeqCst), 0);
}

// ---------------------------------------------------------------------------------------------
// Token refresh
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn refreshes_proactively_before_expiry() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/auth/refresh"))
        .and(body_json(json!({"refreshToken": "r1"})))
        .respond_with(ok_json(auth_json("acc2", "r2")))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/api/me")).and(bearer("acc1")).respond_with(ok_json(user_json())).expect(0).mount(&server).await;
    Mock::given(path("/api/me")).and(bearer("acc2")).respond_with(ok_json(user_json())).expect(2).mount(&server).await;
    // Expires in 10 s: inside the 30 s margin.
    let f = fixture(&server, Some(tokens("acc1", Some(10_000), "r1")));
    f.api.me().await.unwrap();
    f.api.me().await.unwrap();
    let stored = f.store.load().unwrap().unwrap();
    assert_eq!((stored.access_token.as_deref(), stored.refresh_token.as_str()), (Some("acc2"), "r2"));
    assert_eq!(f.events.users.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn refresh_is_single_flight_under_concurrency() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/auth/refresh"))
        .and(body_json(json!({"refreshToken": "r1"})))
        .respond_with(ok_json(auth_json("acc2", "r2")).set_delay(Duration::from_millis(300)))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/api/me"))
        .and(bearer("acc1"))
        .respond_with(problem(401, "token_expired", "登录已过期"))
        .mount(&server)
        .await;
    Mock::given(path("/api/me")).and(bearer("acc2")).respond_with(ok_json(user_json())).expect(10).mount(&server).await;
    // Unknown expiry: the token is used until the server rejects it.
    let f = fixture(&server, Some(tokens("acc1", None, "r1")));
    let calls: Vec<_> = (0..10)
        .map(|_| {
            let api = f.api.clone();
            tokio::spawn(async move { api.me().await })
        })
        .collect();
    for call in calls {
        call.await.unwrap().unwrap();
    }
    assert_eq!(f.store.load().unwrap().unwrap().refresh_token, "r2");
    assert_eq!(f.events.users.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn proactive_refresh_is_single_flight_too() {
    let server = MockServer::start().await;
    Mock::given(path("/api/auth/refresh"))
        .respond_with(ok_json(auth_json("acc2", "r2")).set_delay(Duration::from_millis(200)))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/api/me")).and(bearer("acc2")).respond_with(ok_json(user_json())).expect(6).mount(&server).await;
    let f = fixture(&server, Some(tokens("acc1", Some(-1_000), "r1")));
    let results = futures::future::join_all((0..6).map(|_| f.api.me())).await;
    assert!(results.iter().all(Result::is_ok), "{results:?}");
}

#[tokio::test]
async fn retries_the_original_request_only_once() {
    let server = MockServer::start().await;
    Mock::given(path("/api/auth/refresh")).respond_with(ok_json(auth_json("acc2", "r2"))).expect(1).mount(&server).await;
    Mock::given(path("/api/me")).respond_with(problem(401, "token_expired", "登录已过期")).expect(2).mount(&server).await;
    let f = fixture(&server, Some(tokens("acc1", None, "r1")));
    let (status, code, ..) = server_error(f.api.me().await.unwrap_err());
    assert_eq!((status, code.as_deref()), (401, Some("token_expired")));
    // The session itself is fine (refresh succeeded).
    assert_eq!(f.store.load().unwrap().unwrap().refresh_token, "r2");
    assert_eq!(f.events.lost.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn rejected_refresh_clears_tokens_and_reports_once() {
    let server = MockServer::start().await;
    Mock::given(path("/api/auth/refresh"))
        .respond_with(problem(401, "refresh_invalid", "登录已失效，请重新登录").set_delay(Duration::from_millis(100)))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/api/me")).respond_with(problem(401, "token_expired", "登录已过期")).mount(&server).await;
    let f = fixture(&server, Some(tokens("acc1", None, "r1")));
    let results = futures::future::join_all((0..5).map(|_| f.api.me())).await;
    for r in results {
        assert!(matches!(r, Err(CoreError::Unauthorized)), "{r:?}");
    }
    assert!(f.store.load().unwrap().is_none());
    assert_eq!(f.events.lost.load(Ordering::SeqCst), 1);
    // Signed out now: no request leaves the device.
    assert!(matches!(f.api.me().await, Err(CoreError::Unauthorized)));
}

#[tokio::test]
async fn refresh_server_failure_keeps_the_session() {
    let server = MockServer::start().await;
    Mock::given(path("/api/auth/refresh")).respond_with(ResponseTemplate::new(503)).expect(1).mount(&server).await;
    Mock::given(path("/api/me")).respond_with(ok_json(user_json())).expect(0).mount(&server).await;
    let f = fixture(&server, Some(tokens("acc1", Some(0), "r1")));
    let (status, code, ..) = server_error(f.api.me().await.unwrap_err());
    assert_eq!((status, code.as_deref()), (503, Some("server")));
    assert_eq!(f.store.load().unwrap().unwrap().refresh_token, "r1");
    assert_eq!(f.events.lost.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn no_session_is_unauthorized_without_network() {
    let server = MockServer::start().await;
    Mock::given(wiremock::matchers::any()).respond_with(ResponseTemplate::new(500)).expect(0).mount(&server).await;
    let f = fixture(&server, None);
    assert!(matches!(f.api.me().await, Err(CoreError::Unauthorized)));
    assert!(matches!(f.api.access_token().await, Err(CoreError::Unauthorized)));
}

// ---------------------------------------------------------------------------------------------
// Error mapping
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn maps_errors() {
    let server = MockServer::start().await;
    Mock::given(path("/api/words/404"))
        .respond_with(
            ResponseTemplate::new(404)
                .insert_header("content-type", "application/problem+json")
                .set_body_string(r#"{"title":"单词不存在","status":404,"code":"not_found","detail":"id 404"}"#),
        )
        .mount(&server)
        .await;
    Mock::given(path("/api/words/500")).respond_with(ResponseTemplate::new(500).set_body_string("boom")).mount(&server).await;
    Mock::given(path("/api/words/1")).respond_with(ok_json(json!({"unexpected": true}))).mount(&server).await;
    let f = fixture(&server, Some(tokens("acc1", None, "r1")));

    assert_eq!(
        server_error(f.api.get_word(404).await.unwrap_err()),
        (404, Some("not_found".into()), "单词不存在".into(), Some("id 404".into()))
    );
    assert_eq!(server_error(f.api.get_word(500).await.unwrap_err()), (500, Some("server".into()), "HTTP 500".into(), None));
    assert!(matches!(f.api.get_word(1).await, Err(CoreError::Internal { .. })));

    // Nothing listens on port 1.
    let offline = ApiClient::new(Some("http://127.0.0.1:1"), "UTC", f.store.clone()).unwrap();
    assert!(matches!(offline.me().await, Err(CoreError::Network { .. })));
    assert!(matches!(offline.check_server("127.0.0.1:1").await, Err(CoreError::Network { .. })));

    let unset = ApiClient::new(None, "UTC", f.store.clone()).unwrap();
    assert!(matches!(unset.me().await, Err(CoreError::InvalidInput { .. })));
}

#[tokio::test]
async fn health_needs_no_auth() {
    let server = MockServer::start().await;
    Mock::given(path("/api/health"))
        .and(|r: &Request| !r.headers.contains_key("authorization"))
        .respond_with(ok_json(json!({"status": "ok", "db": true, "voicevox": false, "llm": true, "ocr": true})))
        .expect(2)
        .mount(&server)
        .await;
    let f = fixture(&server, None);
    assert!(f.api.health().await.unwrap().db);
    let probe = ApiClient::new(None, "UTC", f.store.clone()).unwrap();
    assert!(probe.check_server(&format!("{}/api", server.uri())).await.unwrap().llm);
}

// ---------------------------------------------------------------------------------------------
// Bodies: multipart, PATCH nulls, 204, binary
// ---------------------------------------------------------------------------------------------

fn contains(haystack: &[u8], needle: &str) -> bool {
    let needle = needle.as_bytes();
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn is_image_form(r: &Request) -> bool {
    let ct = r.headers.get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("");
    ct.starts_with("multipart/form-data; boundary=")
        && contains(&r.body, "Content-Disposition: form-data; name=\"file\"; filename=\"upload.png\"")
        && contains(&r.body, "Content-Type: image/png")
        && r.body.windows(8).any(|w| w == b"\x89PNG\r\n\x1a\n")
        && contains(&r.body, "name=\"mode\"\r\n\r\nmanga")
        && contains(&r.body, "name=\"title\"\r\n\r\n漫画")
}

#[tokio::test]
async fn analyze_image_uploads_multipart_and_retries_with_the_full_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/analyze/image"))
        .and(bearer("acc1"))
        .and(is_image_form)
        .respond_with(problem(401, "token_expired", "登录已过期"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/analyze/image"))
        .and(bearer("acc2"))
        .and(is_image_form)
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({"jobId": 7, "sourceId": 9})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/api/auth/refresh")).respond_with(ok_json(auth_json("acc2", "r2"))).expect(1).mount(&server).await;
    let f = fixture(&server, Some(tokens("acc1", None, "r1")));
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend_from_slice(&[0u8; 64]);
    let accepted = f
        .api
        .analyze_image(
            ImageUpload { bytes: png, mime_type: None, file_name: None },
            &AnalyzeImageFields { mode: OcrMode::Manga, title: Some("漫画".into()) },
        )
        .await
        .unwrap();
    assert_eq!((accepted.job_id, accepted.source_id), (7, 9));
}

#[tokio::test]
async fn analyze_image_validates_locally() {
    let server = MockServer::start().await;
    let f = fixture(&server, Some(tokens("acc1", None, "r1")));
    let fields = AnalyzeImageFields { mode: OcrMode::General, title: None };
    for bytes in [Vec::new(), b"GIF89a....".to_vec(), [0xFF, 0xD8, 0xFF].repeat(5 * 1024 * 1024 + 1)] {
        let r = f.api.analyze_image(ImageUpload { bytes, mime_type: None, file_name: None }, &fields).await;
        assert!(matches!(r, Err(CoreError::InvalidInput { .. })), "{r:?}");
    }
    let r = f.api.analyze_text(&AnalyzeTextRequest { text: "あ".repeat(50_001), title: None, save: None }).await;
    assert!(matches!(r, Err(CoreError::InvalidInput { .. })));
    let r = f.api.explain_sentence(&"あ".repeat(301)).await;
    assert!(matches!(r, Err(CoreError::InvalidInput { .. })));
}

#[tokio::test]
async fn patch_sends_explicit_nulls_and_delete_handles_204() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path("/api/words/3"))
        .and(body_json(json!({"customMeaning": null, "status": "known"})))
        .respond_with(ok_json(word_json(3)))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("DELETE")).and(path("/api/words/3")).respond_with(ResponseTemplate::new(204)).expect(1).mount(&server).await;
    Mock::given(method("DELETE"))
        .and(|r: &Request| r.url.path() == "/api/admin/invites/a%2Fb%20c")
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/examples/8/translate"))
        .and(|r: &Request| r.body.is_empty())
        .respond_with(ok_json(json!({
            "id": 8, "wordId": 3, "text": "パンを食べる。", "surface": "食べる", "start": 3, "end": 6,
            "translation": null, "translationSource": null, "translationPending": true, "sourceId": null,
            "updatedAt": "2026-12-05T06:39:27.629Z", "deletedAt": null
        })))
        .expect(1)
        .mount(&server)
        .await;
    let f = fixture(&server, Some(tokens("acc1", None, "r1")));
    let patch = WordPatch {
        custom_meaning: Some(NullableString { value: None }),
        status: Some(WordStatus::Known),
        ..Default::default()
    };
    assert_eq!(f.api.update_word(3, &patch).await.unwrap().id, 3);
    f.api.delete_word(3).await.unwrap();
    f.api.delete_invite("a/b c").await.unwrap();
    assert!(f.api.retranslate_example(8).await.unwrap().translation_pending);
}

#[tokio::test]
async fn binary_endpoints_return_bytes_and_content_type() {
    let server = MockServer::start().await;
    Mock::given(path("/api/tts/word/5"))
        .and(bearer("acc1"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(b"RIFF....WAVE".to_vec(), "audio/wav"))
        .mount(&server)
        .await;
    Mock::given(path("/api/tts/text"))
        .and(query_param("text", "あ".repeat(200).as_str()))
        .and(query_param("voice", "8"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(b"RIFF".to_vec(), "audio/wav"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/api/export/csv"))
        .respond_with(ResponseTemplate::new(200).set_body_raw("\u{feff}lemma\n".as_bytes().to_vec(), "text/csv; charset=utf-8"))
        .mount(&server)
        .await;
    let f = fixture(&server, Some(tokens("acc1", None, "r1")));
    let wav = f.api.tts_word(5).await.unwrap();
    assert_eq!(wav.bytes, b"RIFF....WAVE");
    assert_eq!(wav.content_type.as_deref(), Some("audio/wav"));
    f.api
        .tts_text(&TtsTextQuery { text: "あ".repeat(250), reading: None, voice: Some(8) })
        .await
        .unwrap();
    let csv = f.api.export_csv().await.unwrap();
    assert_eq!(csv.content_type.as_deref(), Some("text/csv"));
    assert!(csv.bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
}

// ---------------------------------------------------------------------------------------------
// Polling
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn poll_job_until_done() {
    let server = MockServer::start().await;
    let running: Value = serde_json::from_str(include_str!("fixtures/api/job_running.json")).unwrap();
    let done: Value = serde_json::from_str(include_str!("fixtures/api/job_done.json")).unwrap();
    Mock::given(path("/api/jobs/1681")).respond_with(ok_json(running)).up_to_n_times(2).mount(&server).await;
    Mock::given(path("/api/jobs/1681")).respond_with(ok_json(done)).expect(1).mount(&server).await;
    let f = fixture(&server, Some(tokens("acc1", None, "r1")));
    let updates = AtomicU32::new(0);
    let on_update = |_: &Job| {
        updates.fetch_add(1, Ordering::SeqCst);
    };
    let opts = PollOptions { interval: Some(Duration::from_millis(5)), cancel: None, on_update: Some(&on_update) };
    let job = f.api.poll_job(1681, &opts).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Done);
    assert!(job.result.is_some());
    assert_eq!(updates.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn poll_job_can_be_cancelled() {
    let server = MockServer::start().await;
    let running: Value = serde_json::from_str(include_str!("fixtures/api/job_running.json")).unwrap();
    Mock::given(path("/api/jobs/1681")).respond_with(ok_json(running)).mount(&server).await;
    let f = fixture(&server, Some(tokens("acc1", None, "r1")));
    let token = CancelToken::new();
    let canceller = token.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        canceller.cancel();
    });
    let opts = PollOptions { interval: None, cancel: Some(&token), on_update: None };
    let out = tokio::time::timeout(Duration::from_secs(5), f.api.poll_job(1681, &opts)).await.unwrap().unwrap();
    assert!(out.is_none());
}

#[tokio::test]
async fn lookup_rerequests_while_ai_gloss_pending() {
    let server = MockServer::start().await;
    let mut pending: Value = serde_json::from_str(include_str!("fixtures/api/dict_lookup.json")).unwrap();
    pending["aiGlossPending"] = json!(true);
    pending["aiGloss"] = Value::Null;
    let mut ready = pending.clone();
    ready["aiGlossPending"] = json!(false);
    ready["aiGloss"] = json!({"zh": ["东京"], "createdAt": "2026-12-05T06:39:27.629Z"});
    Mock::given(path("/api/dict/lookup"))
        .and(query_param("lemma", "東京"))
        .and(query_param("generate", "true"))
        .respond_with(ok_json(pending))
        .up_to_n_times(2)
        .mount(&server)
        .await;
    Mock::given(path("/api/dict/lookup")).respond_with(ok_json(ready)).expect(1).mount(&server).await;
    let f = fixture(&server, Some(tokens("acc1", None, "r1")));
    let query = LookupQuery { lemma: "東京".into(), reading: None, generate: true };
    let opts = PollOptions { interval: Some(Duration::from_millis(5)), ..Default::default() };
    let result = f.api.lookup_until_ready(&query, &opts).await.unwrap().unwrap();
    assert!(!result.ai_gloss_pending);
    assert_eq!(result.ai_gloss.unwrap().zh, vec!["东京".to_string()]);
}

// ---------------------------------------------------------------------------------------------
// Refresh robustness
// ---------------------------------------------------------------------------------------------

/// `on_user_updated` panics the first `panics` times, like a Kotlin exception thrown through a
/// UniFFI callback.
struct PanickyEvents {
    panics: AtomicU32,
}

impl AuthEvents for PanickyEvents {
    fn on_auth_lost(&self) {}
    fn on_user_updated(&self, _user: &User) {
        if self.panics.load(Ordering::SeqCst) > 0 {
            self.panics.fetch_sub(1, Ordering::SeqCst);
            panic!("Callback interface failure: simulated");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_panic_in_the_refresh_task_does_not_wedge_later_refreshes() {
    let server = MockServer::start().await;
    Mock::given(method("POST")).and(path("/api/auth/refresh")).respond_with(ok_json(auth_json("acc2", "r2"))).mount(&server).await;
    let store = Arc::new(MemoryTokenStore::new(Some(tokens("acc1", Some(-1), "r1"))));
    let api = ApiClient::new(Some(&server.uri()), "UTC", store.clone()).unwrap();
    api.set_auth_events(Some(Arc::new(PanickyEvents { panics: AtomicU32::new(1) })));
    let first = api.refresh_access_token().await;
    assert!(matches!(first, Err(CoreError::Internal { .. })), "{first:?}");
    let second = api.refresh_access_token().await;
    assert_eq!(second.unwrap(), "acc2", "a new refresh runs instead of the dead flight");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn logout_during_a_refresh_stays_logged_out_and_revokes_the_rotated_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/auth/refresh"))
        .and(body_json(json!({"refreshToken": "r1"})))
        .respond_with(ok_json(auth_json("acc2", "r2")).set_delay(Duration::from_millis(400)))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST")).and(path("/api/auth/logout")).respond_with(ResponseTemplate::new(204)).mount(&server).await;
    Mock::given(path("/api/me")).respond_with(ok_json(user_json())).mount(&server).await;
    let f = fixture(&server, Some(tokens("acc1", Some(-1), "r1")));
    let api = f.api.clone();
    let me = tokio::spawn(async move { api.me().await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    f.api.logout().await.unwrap();
    assert!(!f.api.has_session().unwrap());
    let res = me.await.unwrap();
    assert!(matches!(res, Err(CoreError::Unauthorized)), "{res:?}");
    assert!(!f.api.has_session().unwrap(), "the finished refresh must not bring the session back");
    assert!(f.store.load().unwrap().is_none());
    assert_eq!(f.events.users.load(Ordering::SeqCst), 0);
    // Both the original and the rotated refresh token were revoked.
    let revoked: Vec<String> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path() == "/api/auth/logout")
        .map(|r| serde_json::from_slice::<Value>(&r.body).unwrap()["refreshToken"].as_str().unwrap().to_owned())
        .collect();
    assert!(revoked.contains(&"r1".to_owned()) && revoked.contains(&"r2".to_owned()), "{revoked:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_login_during_a_refresh_keeps_the_new_session() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/auth/refresh"))
        .respond_with(ok_json(auth_json("acc2", "r2")).set_delay(Duration::from_millis(400)))
        .mount(&server)
        .await;
    Mock::given(method("POST")).and(path("/api/auth/login")).respond_with(ok_json(auth_json("accL", "rL"))).mount(&server).await;
    Mock::given(method("POST")).and(path("/api/auth/logout")).respond_with(ResponseTemplate::new(204)).mount(&server).await;
    let f = fixture(&server, Some(tokens("acc1", Some(-1), "r1")));
    let api = f.api.clone();
    let refresh = tokio::spawn(async move { api.refresh_access_token().await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    f.api.login("alice", "password-1", "test").await.unwrap();
    assert!(matches!(refresh.await.unwrap(), Err(CoreError::Unauthorized)));
    assert_eq!(f.store.load().unwrap().unwrap().refresh_token, "rL");
}
