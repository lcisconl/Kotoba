//! Request bodies and query strings produced by the model types match what the Expo client sends.

use kotoba_core::model::time::parse_iso_ms;
use kotoba_core::model::*;
use serde_json::{Value, json};

fn to_json<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).expect("serialize")
}

fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
}

#[test]
fn auth_requests() {
    let r = RegisterRequest {
        invite_code: "P9UQ-FD8G".into(),
        username: "bob".into(),
        password: "secret-123".into(),
        device_name: "Pixel 7".into(),
    };
    assert_eq!(
        to_json(&r),
        json!({"inviteCode": "P9UQ-FD8G", "username": "bob", "password": "secret-123", "deviceName": "Pixel 7"})
    );
    let l = LoginRequest { username: "bob".into(), password: "pw".into(), device_name: "iPhone".into() };
    assert_eq!(to_json(&l), json!({"username": "bob", "password": "pw", "deviceName": "iPhone"}));
    assert_eq!(to_json(&RefreshRequest { refresh_token: "t".into() }), json!({"refreshToken": "t"}));
    let c = ChangePasswordRequest { old_password: "a".into(), new_password: "b".into() };
    assert_eq!(to_json(&c), json!({"oldPassword": "a", "newPassword": "b"}));
}

#[test]
fn settings_patch_tri_state() {
    assert_eq!(to_json(&UserSettingsPatch::default()), json!({}));
    let clear = UserSettingsPatch { my_level: Some(NullableJlptLevel { value: None }), ..Default::default() };
    assert_eq!(to_json(&clear), json!({"myLevel": null}));
    let set = UserSettingsPatch {
        my_level: Some(NullableJlptLevel { value: Some(JlptLevel::N3) }),
        daily_new_limit: Some(30),
        default_card_types: Some(vec![CardType::Recognition, CardType::Listening]),
        grammar_underline: Some(true),
        ..Default::default()
    };
    assert_eq!(
        to_json(&set),
        json!({"myLevel": "N3", "dailyNewLimit": 30, "defaultCardTypes": ["recognition", "listening"], "grammarUnderline": true})
    );
    // Deserialization keeps the distinction between absent and null.
    let back: UserSettingsPatch = serde_json::from_value(json!({"myLevel": null})).unwrap();
    assert_eq!(back, clear);
    let absent: UserSettingsPatch = serde_json::from_value(json!({})).unwrap();
    assert_eq!(absent.my_level, None);

    let mut s = UserSettings { my_level: Some(JlptLevel::N2), ..UserSettings::default() };
    s.apply(&set);
    assert_eq!(s.my_level, Some(JlptLevel::N3));
    assert_eq!(s.daily_new_limit, 30);
    s.apply(&clear);
    assert_eq!(s.my_level, None);
    assert_eq!(s.daily_new_limit, 30);
}

#[test]
fn analyze_requests() {
    let r = AnalyzeTextRequest { text: "猫が好き。".into(), title: None, save: Some(false) };
    assert_eq!(to_json(&r), json!({"text": "猫が好き。", "save": false}));
    assert_eq!(to_json(&AnalyzeUrlRequest { url: "https://example.com/a".into() }), json!({"url": "https://example.com/a"}));
}

#[test]
fn add_word_and_patch() {
    let add = AddWord {
        lemma: "観光案内所".into(),
        reading: "かんこうあんないしょ".into(),
        pos: PosCategory::Noun,
        verb_class: None,
        suru: Some(true),
        jmdict_id: Some(1782610),
        sentence: Some(ExampleSentenceInput {
            text: "新しい観光案内所を開く。".into(),
            surface: "観光案内所".into(),
            start: 3,
            end: 8,
            source_id: Some(3),
        }),
        tags: None,
        card_types: Some(vec![CardType::Recognition, CardType::Recall]),
    };
    assert_eq!(
        to_json(&add),
        json!({
            "lemma": "観光案内所", "reading": "かんこうあんないしょ", "pos": "noun", "suru": true,
            "jmdictId": 1782610,
            "sentence": {"text": "新しい観光案内所を開く。", "surface": "観光案内所", "start": 3, "end": 8, "sourceId": 3},
            "cardTypes": ["recognition", "recall"]
        })
    );

    let patch = WordPatch {
        custom_meaning: Some(NullableString { value: None }),
        mnemonic: Some(NullableString { value: Some("观光+案内".into()) }),
        verb_class: Some(NullableVerbClass { value: Some(VerbClass::Godan) }),
        status: Some(WordStatus::Known),
        ..Default::default()
    };
    let v = to_json(&patch);
    assert_eq!(v, json!({"customMeaning": null, "mnemonic": "观光+案内", "status": "known", "verbClass": "godan"}));
    let back: WordPatch = serde_json::from_value(v).unwrap();
    assert_eq!(back, patch);

    assert_eq!(to_json(&ExamplePatch { translation: "译文".into() }), json!({"translation": "译文"}));
    assert_eq!(to_json(&MarkKnownRequest { level: JlptLevel::N5 }), json!({"level": "N5"}));
    let r: MarkKnownResult = serde_json::from_value(json!({"created": 600, "updated": 67})).unwrap();
    assert_eq!(r, MarkKnownResult { created: 600, updated: 67 });
}

#[test]
fn grammar_requests() {
    let add = AddGrammar {
        sentence: Some(GrammarSentenceInput {
            text: "勉強すればするほど面白い。".into(),
            spans: vec![Span::new(4, 5), Span::new(7, 9)],
            source_id: None,
        }),
        card_types: Some(vec![CardType::GrammarUsage, CardType::GrammarCloze]),
    };
    assert_eq!(
        to_json(&add),
        json!({"sentence": {"text": "勉強すればするほど面白い。", "spans": [[4, 5], [7, 9]]}, "cardTypes": ["grammar_usage", "grammar_cloze"]})
    );
    assert_eq!(to_json(&AddGrammar::default()), json!({}));
    let p = UserGrammarPatch { status: None, note: Some(NullableString { value: None }) };
    assert_eq!(to_json(&p), json!({"note": null}));
    assert_eq!(to_json(&ExplainSentenceRequest { text: "猫だ。".into() }), json!({"text": "猫だ。"}));
}

#[test]
fn sync_request() {
    let full = SyncRequest { device_id: "dev-1".into(), since: None, reviews: vec![] };
    assert_eq!(to_json(&full), json!({"deviceId": "dev-1", "since": null, "reviews": []}));
    let inc = SyncRequest {
        device_id: "dev-1".into(),
        since: parse_iso_ms("2026-12-05T06:39:03.618Z"),
        reviews: vec![
            SyncReview {
                client_id: "2b1f7c9e-8d4a-4f3b-9a51-0c6e2d7f8a90".into(),
                card_id: 19,
                rating: ReviewRating::Good,
                reviewed_at: parse_iso_ms("2026-12-05T07:00:00.5Z").unwrap(),
                duration_ms: Some(4200),
            },
            SyncReview {
                client_id: "5d0b3a71-1e2f-4c6d-8b9a-7f3e2c1d0a4b".into(),
                card_id: 5,
                rating: ReviewRating::Again,
                reviewed_at: parse_iso_ms("2026-12-05T07:00:10Z").unwrap(),
                duration_ms: None,
            },
        ],
    };
    let v = to_json(&inc);
    assert_eq!(
        v,
        json!({
            "deviceId": "dev-1", "since": "2026-12-05T06:39:03.618Z",
            "reviews": [
                {"clientId": "2b1f7c9e-8d4a-4f3b-9a51-0c6e2d7f8a90", "cardId": 19, "rating": 3, "reviewedAt": "2026-12-05T07:00:00.500Z", "durationMs": 4200},
                {"clientId": "5d0b3a71-1e2f-4c6d-8b9a-7f3e2c1d0a4b", "cardId": 5, "rating": 1, "reviewedAt": "2026-12-05T07:00:10.000Z"}
            ]
        })
    );
    let back: SyncRequest = serde_json::from_value(v).unwrap();
    assert_eq!(back, inc);
}

#[test]
fn admin_requests() {
    assert_eq!(to_json(&CreateInviteRequest::default()), json!({}));
    assert_eq!(
        to_json(&CreateInviteRequest { expires_in_days: Some(30), max_uses: Some(5) }),
        json!({"expiresInDays": 30, "maxUses": 5})
    );
    let p = AdminUserPatch {
        role: None,
        disabled: Some(true),
        quota: Some(QuotaPatch { ocr_per_day: Some(100), storage_mb: None }),
    };
    assert_eq!(to_json(&p), json!({"disabled": true, "quota": {"ocrPerDay": 100}}));
}

#[test]
fn query_strings() {
    assert_eq!(SourcesQuery::default().query_pairs(), vec![]);
    let s = SourcesQuery {
        sort: Some(SourceSort::Difficulty),
        source_type: Some(SourceType::Image),
        cursor: Some(String::new()),
        limit: Some(20),
    };
    assert_eq!(s.query_pairs(), pairs(&[("sort", "difficulty"), ("type", "image"), ("limit", "20")]));

    let w = WordsQuery {
        level: Some(JlptLevel::Beyond),
        status: Some(WordStatus::Learning),
        source_id: Some(8),
        q: Some("観光".into()),
        sort: Some(WordSort::Kana),
        cursor: Some("abc".into()),
        ..Default::default()
    };
    assert_eq!(
        w.query_pairs(),
        pairs(&[("level", "beyond"), ("status", "learning"), ("sourceId", "8"), ("q", "観光"), ("sort", "kana"), ("cursor", "abc")])
    );

    let d = DueQuery {
        limit: Some(50),
        kind: Some(CardKind::Word),
        types: Some(vec![CardType::Recognition, CardType::Listening]),
        ..Default::default()
    };
    assert_eq!(d.query_pairs(), pairs(&[("limit", "50"), ("kind", "word"), ("types", "recognition,listening")]));
    let empty_types = DueQuery { types: Some(vec![]), ..Default::default() };
    assert_eq!(empty_types.query_pairs(), vec![]);

    let l = LookupQuery { lemma: "食べる".into(), reading: Some("たべる".into()), generate: false };
    assert_eq!(l.query_pairs(), pairs(&[("lemma", "食べる"), ("reading", "たべる")]));
    let g = LookupQuery { lemma: "東京".into(), reading: None, generate: true };
    assert_eq!(g.query_pairs(), pairs(&[("lemma", "東京"), ("generate", "true")]));

    assert_eq!(DictSearchQuery { q: "たべ".into(), limit: Some(3) }.query_pairs(), pairs(&[("q", "たべ"), ("limit", "3")]));
    let gq = GrammarQuery { level: Some(JlptLevel::N3), status: Some(GrammarStatusFilter::Mine), ..Default::default() };
    assert_eq!(gq.query_pairs(), pairs(&[("level", "N3"), ("status", "mine")]));
    let lw = LevelWordsQuery { status: Some(LevelWordsStatus::Unlearned), cursor: None, limit: Some(50) };
    assert_eq!(lw.query_pairs(), pairs(&[("status", "unlearned"), ("limit", "50")]));
    assert_eq!(StatsQuery { days: Some(30) }.query_pairs(), pairs(&[("days", "30")]));
    let t = TtsTextQuery { text: "食べ物".into(), reading: Some("たべもの".into()), voice: Some(3) };
    assert_eq!(t.query_pairs(), pairs(&[("text", "食べ物"), ("reading", "たべもの"), ("voice", "3")]));
    assert_eq!(AdminJobsQuery { status: Some(JobStatus::Failed) }.query_pairs(), pairs(&[("status", "failed")]));
}
