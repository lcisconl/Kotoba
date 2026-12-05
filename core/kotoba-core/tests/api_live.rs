//! Live tests of `kotoba_core::api` against a running dev server. Ignored by default:
//!
//! ```sh
//! KOTOBA_LIVE_URL=http://127.0.0.1:18090 cargo test -p kotoba-core --test api_live -- --ignored
//! ```
//!
//! `KOTOBA_LIVE_URL` defaults to `http://127.0.0.1:18090`; credentials come from
//! `KOTOBA_LIVE_USER` / `KOTOBA_LIVE_PASSWORD` (required; usually the dev admin). Each test logs in with a
//! fresh device session and logs out at the end; nothing else is written.

use std::sync::Arc;

use kotoba_core::CoreError;
use kotoba_core::api::{ApiClient, MemoryTokenStore, PollOptions, TokenStore};
use kotoba_core::model::*;

fn live_url() -> String {
    std::env::var("KOTOBA_LIVE_URL").unwrap_or_else(|_| "http://127.0.0.1:18090".into())
}

async fn login() -> (ApiClient, Arc<MemoryTokenStore>) {
    let store = Arc::new(MemoryTokenStore::default());
    let api = ApiClient::new(Some(&live_url()), "Asia/Shanghai", store.clone()).expect("client");
    let username = std::env::var("KOTOBA_LIVE_USER").unwrap_or_else(|_| "admin".into());
    let password = std::env::var("KOTOBA_LIVE_PASSWORD").expect("set KOTOBA_LIVE_PASSWORD (and KOTOBA_LIVE_USER) for the live tests");
    let auth = api.login(&username, &password, "kotoba-core api_live test").await.expect("login");
    assert_eq!(auth.user.username, username);
    (api, store)
}

#[tokio::test]
#[ignore = "needs the dev server (KOTOBA_LIVE_URL)"]
async fn live_login_me_refresh_logout() {
    let (api, store) = login().await;
    assert_eq!(api.health().await.unwrap().status, "ok");
    let me = api.me().await.unwrap();
    let sessions = api.list_sessions().await.unwrap();
    assert!(sessions.iter().any(|s| s.current));

    // Forced refresh rotates the refresh token; the new access token works.
    let before = store.load().unwrap().unwrap();
    let fresh = api.refresh_access_token().await.unwrap();
    let after = store.load().unwrap().unwrap();
    assert_ne!(before.refresh_token, after.refresh_token);
    assert_eq!(after.access_token.as_deref(), Some(fresh.as_str()));
    assert_eq!(api.me().await.unwrap().id, me.id);

    // A wrong password is a server error with the contract code.
    let other = ApiClient::new(Some(&live_url()), "UTC", Arc::new(MemoryTokenStore::default())).unwrap();
    match other.login(&me.username, "definitely-not-the-password", "test").await {
        Err(CoreError::Server { status: 401, code, .. }) => assert_eq!(code.as_deref(), Some("invalid_credentials")),
        r => panic!("unexpected {r:?}"),
    }

    // Unknown ids map to not_found.
    match api.get_word(i64::MAX).await {
        Err(CoreError::Server { status: 404, code, .. }) => assert_eq!(code.as_deref(), Some("not_found")),
        r => panic!("unexpected {r:?}"),
    }

    api.logout().await.unwrap();
    assert!(store.load().unwrap().is_none());
    assert!(matches!(api.me().await, Err(CoreError::Unauthorized)));
}

#[tokio::test]
#[ignore = "needs the dev server (KOTOBA_LIVE_URL)"]
async fn live_analyze_text_without_saving() {
    let (api, _) = login().await;
    let analysis = api
        .analyze_text(&AnalyzeTextRequest {
            text: "昨日、友達と東京へ行きました。とても楽しかったです。".into(),
            title: None,
            save: Some(false),
        })
        .await
        .unwrap();
    assert!(analysis.source.is_none());
    assert_eq!(analysis.sentences.len(), 2);
    assert!(analysis.sentences.iter().flat_map(|s| &s.tokens).any(|t| t.lemma.as_deref() == Some("行く")));
    api.logout().await.unwrap();
}

#[tokio::test]
#[ignore = "needs the dev server (KOTOBA_LIVE_URL)"]
async fn live_dict_lookup_and_search() {
    let (api, _) = login().await;
    let query = LookupQuery { lemma: "食べる".into(), reading: Some("たべる".into()), generate: false };
    let result = api.lookup(&query).await.unwrap();
    assert!(!result.entries.is_empty());
    assert!(result.entries[0].kana.iter().any(|k| k == "たべる"));
    // With a dictionary meaning no AI gloss is pending, so the polling helper returns at once.
    let ready = api.lookup_until_ready(&query, &PollOptions::default()).await.unwrap().unwrap();
    assert!(!ready.ai_gloss_pending);

    let hits = api.search_dict(&DictSearchQuery { q: "たべ".into(), limit: Some(5) }).await.unwrap();
    assert!(!hits.is_empty() && hits.len() <= 5);
    api.logout().await.unwrap();
}

#[tokio::test]
#[ignore = "needs the dev server (KOTOBA_LIVE_URL)"]
async fn live_full_sync_and_reads() {
    let (api, _) = login().await;
    let sync = api
        .sync(&SyncRequest { device_id: uuid::Uuid::new_v4().to_string(), since: None, reviews: Vec::new() })
        .await
        .unwrap();
    assert!(sync.accepted.is_empty());
    assert!(sync.server_time > 0);

    let me = api.me().await.unwrap();
    assert_eq!(sync.settings, me.settings);
    let _ = api.list_sources(&SourcesQuery { limit: Some(5), ..Default::default() }).await.unwrap();
    let _ = api.list_words(&WordsQuery { limit: Some(5), ..Default::default() }).await.unwrap();
    let _ = api.due(&DueQuery { limit: Some(5), ..Default::default() }).await.unwrap();
    let _ = api.stats(&StatsQuery::default()).await.unwrap();
    let progress = api.level_progress().await.unwrap();
    assert_eq!(progress.len(), 5);
    let _ = api.level_words(JlptLevel::N5, &LevelWordsQuery { limit: Some(3), ..Default::default() }).await.unwrap();
    let _ = api.list_grammar(&GrammarQuery { limit: Some(3), ..Default::default() }).await.unwrap();
    let _ = api.voices().await;
    if me.role == UserRole::Admin {
        let _ = api.list_invites().await.unwrap();
        let _ = api.list_users().await.unwrap();
        let _ = api.list_jobs(&AdminJobsQuery::default()).await.unwrap();
        let _ = api.admin_stats().await.unwrap();
    }
    let csv = api.export_csv().await.unwrap();
    assert!(csv.bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
    api.logout().await.unwrap();
}
