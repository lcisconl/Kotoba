//! End-to-end test of the FFI facade against a running dev server, driving `KotobaCore` the way
//! the apps do. Ignored by default:
//!
//! ```sh
//! KOTOBA_LIVE_URL=http://127.0.0.1:18090 cargo test -p kotoba-core --test facade_live -- --ignored --nocapture
//! ```
//!
//! The admin (`KOTOBA_LIVE_USER` / `KOTOBA_LIVE_PASSWORD`, required) creates an
//! invite; a new user registers with it, analyzes a text, adds a word and a grammar point from
//! the reader, syncs, reviews offline-style, syncs again and reads the stats. The new user is
//! disabled at the end.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use kotoba_core::model::*;
use kotoba_core::reader::{ReaderOptions, ReaderUnit, TokenTap};
use kotoba_core::review::ReviewSessionStatus;
use kotoba_core::session::{SecureStore, SessionStatus};
use kotoba_core::store::CardFilter;
use kotoba_core::sync::SyncOutcome;
use kotoba_core::{CoreConfig, KotobaCore};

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

fn live_url() -> String {
    std::env::var("KOTOBA_LIVE_URL").unwrap_or_else(|_| "http://127.0.0.1:18090".into())
}

fn core(dir: &tempfile::TempDir, name: &str) -> Arc<KotobaCore> {
    KotobaCore::new(
        CoreConfig {
            data_dir: dir.path().join(name).to_string_lossy().into_owned(),
            device_name: format!("facade_live {name}"),
            platform: "android".into(),
            time_zone: "Asia/Tokyo".into(),
        },
        Arc::new(MapSecure::default()),
    )
    .expect("core")
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the dev server (KOTOBA_LIVE_URL)"]
async fn live_app_flow() {
    let dir = tempfile::tempdir().unwrap();
    let url = live_url();

    // Admin creates a one-time invite.
    let admin = core(&dir, "admin");
    let admin_user = std::env::var("KOTOBA_LIVE_USER").unwrap_or_else(|_| "admin".into());
    let admin_password = std::env::var("KOTOBA_LIVE_PASSWORD").expect("set KOTOBA_LIVE_PASSWORD (and KOTOBA_LIVE_USER) for the live tests");
    admin.login(url.clone(), admin_user, admin_password).await.expect("admin login");
    assert!(admin.is_admin());
    let invite = admin
        .admin_create_invite(CreateInviteRequest { expires_in_days: Some(1), max_uses: Some(1) })
        .await
        .expect("invite");

    // A new user registers on a fresh device.
    let app = core(&dir, "user");
    let state = app.bootstrap().await.unwrap();
    assert_eq!(state.status, SessionStatus::SignedOut);
    assert_eq!(app.check_server(url.clone()).await.unwrap().status, "ok");
    let username = format!("e2e{}", kotoba_core::model::time::now_ms() % 10_000_000_000);
    let state = app.register(url.clone(), invite.code.clone(), username.clone(), "e2e-password-1".into()).await.expect("register");
    assert_eq!(state.status, SessionStatus::SignedIn);
    let user_id = state.user.as_ref().unwrap().id;
    println!("registered {username} (id {user_id})");

    // Import a text and open it in the reader.
    let analysis = app
        .analyze_text(AnalyzeTextRequest {
            text: "猫が好きです。毎日公園を走ることにしている。雨が降っても、走らなければならない。".into(),
            title: Some("facade e2e".into()),
            save: Some(true),
        })
        .await
        .expect("analyze");
    let source_id = analysis.source.as_ref().expect("saved source").id;
    let reader = app.open_source(source_id).await.expect("open source");
    let doc = reader.document(ReaderOptions { my_level: None, show_furigana: true, show_grammar: true, split: vec![] });
    let token = doc
        .paragraphs
        .iter()
        .flat_map(|p| &p.sentences)
        .flat_map(|s| &s.units)
        .find_map(|u| match u {
            ReaderUnit::Token { token } if token.tap == TokenTap::Word && token.status == WordStatus::New => Some(token.clone()),
            _ => None,
        })
        .expect("a new clickable word");
    println!("adding token {} ({})", token.text, token.key);

    // Token sheet: lookup, add the word with the sentence.
    let lookup = app.lookup_token(reader.clone(), token.sentence_index, token.key.clone(), false).await.expect("lookup");
    let jmdict = lookup.entries.first().map(|e| e.jmdict_id);
    let word = app
        .add_token_word(reader.clone(), token.sentence_index, token.key.clone(), WordStatus::Learning, jmdict)
        .await
        .expect("add word");
    assert_eq!(word.status, WordStatus::Learning);

    // Grammar sheet: add the first detected grammar point with its sentence.
    let grammar = (0..reader.sentence_count()).find_map(|i| {
        let panel = reader.sentence_panel(i).ok()?;
        panel.hits.first().map(|h| (i, h.grammar_id))
    });
    if let Some((sentence_index, grammar_id)) = grammar {
        let row = app.add_reader_grammar(reader.clone(), sentence_index, grammar_id, WordStatus::Learning).await.expect("add grammar");
        let detail = app.grammar_detail(grammar_id).await.expect("grammar detail");
        assert_eq!(detail.mine.map(|m| m.id), Some(row.id));
        println!("added grammar {}", detail.point.pattern);
    }

    // Sync pulls the new cards.
    let outcome = app.sync_now(false).await;
    assert!(matches!(outcome, SyncOutcome::Ok { .. }), "{outcome:?}");
    let detail = app.word_detail(word.id).await.expect("word detail");
    assert!(!detail.read_only);
    assert_eq!(detail.examples.len(), 1);

    // Review tab + session.
    let overview = app.review_overview(CardFilter::default()).await.unwrap();
    println!("overview {overview:?}");
    assert!(overview.counts.new_count >= 1);
    let session = app.start_review(CardFilter::default()).await.unwrap();
    let snap = session.snapshot();
    assert_eq!(snap.status, ReviewSessionStatus::Active);
    let card = snap.card.unwrap();
    assert_eq!(snap.buttons.len(), 4);
    session.rate(card.id, ReviewRating::Good).await.unwrap();
    let outcome = app.sync_now(false).await;
    let SyncOutcome::Ok { pushed, .. } = outcome else { panic!("{outcome:?}") };
    assert_eq!(pushed, 1);
    assert_eq!(app.sync_status().pending_count, 0);

    // Stats from the server include today's review.
    let stats = app.stats(7).await.expect("stats");
    assert!(!stats.offline);
    assert_eq!(stats.stats.daily.last().map(|d| d.reviews), Some(1), "{:?}", stats.stats.daily);
    assert_eq!(stats.streak, 1);

    // Library list from the server.
    let page = app.list_words(WordsQuery::default()).await.unwrap();
    assert!(!page.offline);
    assert!(page.items.iter().any(|w| w.id == word.id));

    app.logout().await.unwrap();
    assert_eq!(app.session_state().status, SessionStatus::SignedOut);

    // Clean up: disable the test user.
    admin
        .admin_update_user(user_id, AdminUserPatch { role: None, disabled: Some(true), quota: None })
        .await
        .expect("disable user");
    admin.logout().await.unwrap();
}
