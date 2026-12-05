//! Live check of the model against a running dev server. Skipped unless `KOTOBA_LIVE_URL` is set
//! (e.g. `KOTOBA_LIVE_URL=http://127.0.0.1:18090`); credentials from `KOTOBA_LIVE_USER` /
//! `KOTOBA_LIVE_PASSWORD` (required; usually the dev admin). Read-only apart from creating a session.

use kotoba_core::model::*;
use serde::de::DeserializeOwned;

struct Live {
    http: reqwest::Client,
    base: String,
    token: String,
}

impl Live {
    async fn get<T: DeserializeOwned>(&self, path: &str) -> T {
        let res = self.http.get(format!("{}/api{path}", self.base)).bearer_auth(&self.token).send().await.unwrap();
        decode(path, res).await
    }

    async fn post<B: serde::Serialize, T: DeserializeOwned>(&self, path: &str, body: &B) -> T {
        let res =
            self.http.post(format!("{}/api{path}", self.base)).bearer_auth(&self.token).json(body).send().await.unwrap();
        decode(path, res).await
    }
}

async fn decode<T: DeserializeOwned>(path: &str, res: reqwest::Response) -> T {
    let status = res.status();
    let text = res.text().await.unwrap();
    assert!(status.is_success(), "{path}: HTTP {status}: {text}");
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}\n{text}"))
}

async fn connect() -> Option<Live> {
    let base = std::env::var("KOTOBA_LIVE_URL").ok()?.trim_end_matches('/').to_owned();
    let username = std::env::var("KOTOBA_LIVE_USER").unwrap_or_else(|_| "admin".into());
    let password = std::env::var("KOTOBA_LIVE_PASSWORD").expect("set KOTOBA_LIVE_PASSWORD (and KOTOBA_LIVE_USER) for the live tests");
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let http = reqwest::Client::builder().build().unwrap();
    let login = LoginRequest { username, password, device_name: "kotoba-core model_live test".into() };
    let res = http.post(format!("{base}/api/auth/login")).json(&login).send().await.unwrap();
    let auth: AuthResult = decode("/auth/login", res).await;
    Some(Live { http, base, token: auth.access_token })
}

#[tokio::test]
async fn live_endpoints_deserialize() {
    let Some(live) = connect().await else {
        eprintln!("KOTOBA_LIVE_URL not set; skipping");
        return;
    };
    let me: User = live.get("/me").await;
    let _: Vec<DeviceSession> = live.get("/me/sessions").await;
    let _: Health = live.get("/health").await;

    let analysis: Analysis = live
        .post(
            "/analyze/text",
            &AnalyzeTextRequest {
                text: "昨日、友達と一緒に新しいレストランへ行ったことがある。あまり食べられなかった。".into(),
                title: None,
                save: Some(false),
            },
        )
        .await;
    assert!(analysis.source.is_none());
    assert!(!analysis.sentences.is_empty());

    let sources: PagedSourceSummary = live.get("/sources?limit=50").await;
    for s in sources.items.iter().take(3) {
        let _: Analysis = live.get(&format!("/sources/{}", s.id)).await;
    }
    let words: PagedWord = live.get("/words?limit=20").await;
    if let Some(w) = words.items.first() {
        let _: WordDetail = live.get(&format!("/words/{}", w.id)).await;
    }
    let grammar: PagedGrammarListItem = live.get("/grammar?limit=20").await;
    if let Some(g) = grammar.items.first() {
        let _: GrammarDetail = live.get(&format!("/grammar/{}", g.id)).await;
    }
    let _: DueResponse = live.get("/reviews/due?limit=20").await;
    let _: Stats = live.get("/reviews/stats?days=30").await;
    let sync: SyncResponse =
        live.post("/sync", &SyncRequest { device_id: "kotoba-core-live-test".into(), since: None, reviews: vec![] }).await;
    assert_eq!(sync.settings, me.settings);
    let _: Vec<LevelProgress> = live.get("/levels/progress").await;
    let _: PagedLevelWord = live.get("/levels/N5/words?limit=10").await;
    let _: LookupResult = live.get("/dict/lookup?lemma=%E9%A3%9F%E3%81%B9%E3%82%8B&reading=%E3%81%9F%E3%81%B9%E3%82%8B").await;
    let _: Vec<DictEntry> = live.get("/dict/search?q=%E3%81%9F%E3%81%B9&limit=5").await;
    if me.role == UserRole::Admin {
        let _: Vec<Invite> = live.get("/admin/invites").await;
        let _: Vec<AdminUser> = live.get("/admin/users").await;
        let _: Vec<AdminJob> = live.get("/admin/jobs").await;
        let _: AdminStats = live.get("/admin/stats").await;
    }
}
