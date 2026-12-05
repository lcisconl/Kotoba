//! Live check of the store against a running dev server: a full `/sync` download (no reviews
//! pushed) is applied to a temp database, read back, and followed by an incremental sync.
//! Skipped unless `KOTOBA_LIVE_URL` is set (e.g. `KOTOBA_LIVE_URL=http://127.0.0.1:18090`);
//! credentials from `KOTOBA_LIVE_USER` / `KOTOBA_LIVE_PASSWORD` (required; usually the dev admin).
//! Read-only on the server apart from creating a session.

use kotoba_core::model::*;
use kotoba_core::store::*;

struct Live {
    http: reqwest::Client,
    base: String,
    token: String,
}

async fn decode<T: serde::de::DeserializeOwned>(path: &str, res: reqwest::Response) -> T {
    let status = res.status();
    let text = res.text().await.expect("response body");
    assert!(status.is_success(), "{path}: HTTP {status}: {text}");
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

async fn connect() -> Option<Live> {
    let base = std::env::var("KOTOBA_LIVE_URL").ok()?.trim_end_matches('/').to_owned();
    let username = std::env::var("KOTOBA_LIVE_USER").unwrap_or_else(|_| "admin".into());
    let password = std::env::var("KOTOBA_LIVE_PASSWORD").expect("set KOTOBA_LIVE_PASSWORD (and KOTOBA_LIVE_USER) for the live tests");
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let http = reqwest::Client::builder().build().expect("http client");
    let login =
        LoginRequest { username, password, device_name: "kotoba-core store_live test".into() };
    let res = http.post(format!("{base}/api/auth/login")).json(&login).send().await.expect("login");
    let auth: AuthResult = decode("/auth/login", res).await;
    Some(Live { http, base, token: auth.access_token })
}

impl Live {
    async fn sync(&self, since: Option<i64>) -> SyncResponse {
        let body =
            SyncRequest { device_id: "kotoba-core-store-live".into(), since, reviews: vec![] };
        let res = self
            .http
            .post(format!("{}/api/sync", self.base))
            .bearer_auth(&self.token)
            .json(&body)
            .send()
            .await
            .expect("sync");
        decode("/sync", res).await
    }
}

#[tokio::test]
async fn live_sync_into_store() {
    let Some(live) = connect().await else {
        eprintln!("KOTOBA_LIVE_URL not set; skipping");
        return;
    };
    let dir = tempfile::tempdir().expect("temp dir");
    let store = Store::open_in_dir(dir.path()).expect("open store");

    let full = live.sync(None).await;
    let live_words = full.words.iter().filter(|w| w.deleted_at.is_none()).count();
    let live_cards: Vec<&Card> = full.cards.iter().filter(|c| c.deleted_at.is_none()).collect();
    let state = vec![(keys::SINCE.to_string(), full.server_time.to_string())];
    store
        .apply_sync(ApplySyncInput::from_response(full.clone(), true, state))
        .await
        .expect("apply full");

    let counts = store.count_words_by_status().await.expect("counts");
    assert_eq!(counts.total() as usize, live_words);
    let ids: Vec<i64> = live_cards.iter().map(|c| c.id).collect();
    let cached = store.get_cards_by_ids(ids.clone()).await.expect("cards");
    assert_eq!(cached.len(), ids.len());
    for c in &live_cards {
        assert_eq!(cached.get(&c.id), Some(*c), "card {} round trip", c.id);
    }
    for w in full.words.iter().filter(|w| w.deleted_at.is_none()).take(50) {
        assert_eq!(store.get_word(w.id).await.expect("word").as_ref(), Some(w));
    }

    let now = kotoba_core::model::time::now_ms();
    let all = CardFilter {
        word_statuses: Some(vec![WordStatus::Learning, WordStatus::Known, WordStatus::Ignored]),
        ..Default::default()
    };
    let due = store.count_cards(CardQuery::due(all.clone(), now, None)).await.expect("due");
    let new = store.count_cards(CardQuery::new_cards(all, None)).await.expect("new");
    let tags = store.list_tags().await.expect("tags");
    let page = store.list_words(LocalWordFilter::default()).await.expect("words");
    eprintln!(
        "live: {live_words} words, {} cards ({due} due, {new} new), {} tags, first page {}",
        live_cards.len(),
        tags.len(),
        page.len()
    );

    let since: i64 = store
        .get_state(keys::SINCE.into())
        .await
        .expect("state")
        .and_then(|s| s.parse().ok())
        .expect("since stored");
    let incremental = live.sync(Some(since)).await;
    store
        .apply_sync(ApplySyncInput::from_response(incremental, false, vec![]))
        .await
        .expect("apply incremental");
    assert_eq!(store.count_words_by_status().await.expect("counts").total() as usize, live_words);
}
