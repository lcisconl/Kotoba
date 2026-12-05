//! Deserializes every captured API fixture (tests/fixtures/api) into its model type, checks a few
//! fields, and verifies that serializing it back yields the same JSON as the server sent.

use std::path::PathBuf;

use kotoba_core::model::time::{format_iso_ms, parse_iso_ms};
use kotoba_core::model::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn fixture(name: &str) -> Value {
    let path: PathBuf =
        [env!("CARGO_MANIFEST_DIR"), "tests", "fixtures", "api", &format!("{name}.json")].iter().collect();
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()))
}

/// JSON equality where numbers compare by value (`12` == `12.0`).
fn assert_json_eq(expected: &Value, actual: &Value, path: &str) {
    match (expected, actual) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            assert!(a == b, "{path}: number {a} != {b}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: array length");
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                assert_json_eq(x, y, &format!("{path}[{i}]"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let mut ka: Vec<_> = a.keys().collect();
            let mut kb: Vec<_> = b.keys().collect();
            ka.sort();
            kb.sort();
            assert_eq!(ka, kb, "{path}: keys");
            for (k, v) in a {
                assert_json_eq(v, &b[k], &format!("{path}.{k}"));
            }
        }
        _ => assert_eq!(expected, actual, "{path}"),
    }
}

/// Deserializes a fixture into `T` and asserts the round trip reproduces it.
fn round_trip<T: DeserializeOwned + Serialize>(name: &str) -> T {
    let original = fixture(name);
    let value: T = serde_json::from_value(original.clone()).unwrap_or_else(|e| panic!("{name}: {e}"));
    let back = serde_json::to_value(&value).unwrap_or_else(|e| panic!("{name} serialize: {e}"));
    assert_json_eq(&original, &back, name);
    value
}

fn ms(s: &str) -> i64 {
    parse_iso_ms(s).expect("timestamp")
}

// ---------------------------------------------------------------------------------------------
// Auth & user
// ---------------------------------------------------------------------------------------------

#[test]
fn health() {
    let h: Health = round_trip("health");
    assert_eq!(h.status, "ok");
    assert!(h.db && h.ocr && !h.voicevox);
}

#[test]
fn auth_result() {
    let a: AuthResult = round_trip("auth_result");
    assert_eq!(a.access_token_expires_at, ms("2026-12-05T06:53:48.059Z"));
    assert_eq!(a.user.role, UserRole::Admin);
    assert_eq!(a.user.settings.default_card_types, vec![CardType::Recognition, CardType::Recall]);
}

#[test]
fn me_and_sessions() {
    let u: User = round_trip("me");
    assert_eq!(u.username, "admin");
    assert_eq!(u.settings.my_level, Some(JlptLevel::N2));
    let s: Vec<DeviceSession> = round_trip("sessions");
    assert!(s[0].current);
    assert!(s.iter().skip(1).all(|d| !d.current));
}

#[test]
fn settings_defaults_fill_missing_keys() {
    let s: UserSettings = serde_json::from_value(json!({ "myLevel": null, "voiceId": 8 })).unwrap();
    assert_eq!(s, UserSettings { voice_id: 8, ..UserSettings::default() });
    assert_eq!(s.daily_new_limit, 20);
    assert_eq!(s.daily_new_grammar_limit, 5);
    assert!(s.furigana_default && !s.grammar_underline);
}

// ---------------------------------------------------------------------------------------------
// Analysis, sources, jobs
// ---------------------------------------------------------------------------------------------

#[test]
fn analyze_text() {
    let a: Analysis = round_trip("analyze_text");
    assert!(a.source.is_none());
    assert!(a.image.is_none());
    assert_eq!(a.sentences.len(), 4);
    // UTF-16 offsets: the sushi emoji is 2 code units.
    let last = a.sentences.last().unwrap();
    assert_eq!(last.text, "🍣を食べたい。");
    assert_eq!(last.end - last.start, 8);
    let total_utf16 = a.text.encode_utf16().count() as u32;
    assert_eq!(last.end, total_utf16);

    let first = &a.sentences[0];
    assert_eq!(first.tokens[0].ruby, vec![RubySegment { t: "昨日".into(), r: Some("きのう".into()) }]);
    assert_eq!(first.tokens[1].ruby[0].r, None);
    let hit = first.grammar.iter().find(|g| g.grammar_id == 136).unwrap();
    assert_eq!(hit.spans, vec![Span::new(8, 9), Span::new(23, 26)]);
    assert_eq!(hit.display, GrammarHitDisplay::Highlight);
    assert_eq!(hit.status, WordStatus::New);

    // Merged compound with parts.
    let compound = a.sentences.iter().flat_map(|s| &s.tokens).find(|t| t.parts.is_some()).unwrap();
    assert_eq!(compound.text, "日本語");
    let parts = compound.parts.as_ref().unwrap();
    assert_eq!(parts.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), ["日本", "語"]);
    assert!(parts.iter().all(|p| p.parts.is_none()));

    let d = &a.difficulty;
    assert_eq!(d.distribution.total(), d.token_count);
    assert_eq!(d.grammar_distribution.map(|g| g.total()), Some(d.grammar_count));
    assert_eq!(d.overall_level, Some(JlptLevel::N2));
}

#[test]
fn image_source() {
    let a: Analysis = round_trip("source_image");
    let src = a.source.as_ref().unwrap();
    assert_eq!(src.source_type, SourceType::Image);
    assert!(src.has_image);
    let img = a.image.as_ref().unwrap();
    assert!(img.width > 0 && img.height > 0);
    assert!(img.lines.iter().all(|l| l.vertical));
    let tok = &a.sentences[0].tokens[0];
    let boxes = tok.boxes.as_ref().expect("image tokens have boxes");
    assert!(!boxes.is_empty());
}

#[test]
fn sources_list() {
    let p: PagedSourceSummary = round_trip("sources");
    assert_eq!(p.next_cursor.as_deref(), Some("eyJpZCI6M30"));
    let legacy = p.items.iter().find(|s| s.id == 6).unwrap();
    // Analysed before grammar detection: null grammar distribution.
    assert_eq!(legacy.difficulty.as_ref().unwrap().grammar_distribution, None);
    assert_eq!(p.items[0].source_type, SourceType::Url);
}

#[test]
fn jobs() {
    let accepted: AnalyzeImageAccepted = round_trip("image_accepted");
    let running: Job = round_trip("job_running");
    assert_eq!(running.id, accepted.job_id);
    assert!(running.status.is_pending());
    assert!(running.result.is_none());
    let done: Job = round_trip("job_done");
    assert_eq!(done.job_type, JobType::Ocr);
    assert_eq!(done.status, JobStatus::Done);
    let result = done.result.as_ref().unwrap();
    assert_eq!(result.source.as_ref().map(|s| s.id), Some(accepted.source_id));
    let line = &result.image.as_ref().unwrap().lines[0];
    assert_eq!(line.quad.top_left, Point { x: 248.2, y: 41.2 });
    assert_eq!(line.text, "今日はいい天気ですね");
}

// ---------------------------------------------------------------------------------------------
// Words, dictionary
// ---------------------------------------------------------------------------------------------

#[test]
fn words_and_detail() {
    let p: PagedWord = round_trip("words");
    assert_eq!(p.items[0].status, WordStatus::Learning);
    let d: WordDetail = round_trip("word_detail");
    assert_eq!(d.word.meaning.source, MeaningSource::Tomoshi);
    assert_eq!(d.word.level, Some(JlptLevel::Beyond));
    assert_eq!(d.word.difficulty_score, Some(97.4));
    assert_eq!(d.word.deleted_at, None);
    let ex = &d.examples[0];
    let utf16: Vec<u16> = ex.text.encode_utf16().collect();
    assert_eq!(String::from_utf16(&utf16[ex.start as usize..ex.end as usize]).unwrap(), ex.surface);
    assert!(d.cards.iter().all(|c| c.state == CardState::New && c.last_review_at.is_none()));
    assert!(!d.lookup.kanji.is_empty());
}

#[test]
fn dictionary() {
    let l: LookupResult = round_trip("dict_lookup");
    assert_eq!(l.entries[0].jmdict_id, 1358280);
    assert!(l.entries[0].common);
    assert!(!l.ai_gloss_pending);
    let s: Vec<DictEntry> = round_trip("dict_search");
    assert!(!s.is_empty());
}

// ---------------------------------------------------------------------------------------------
// Reviews, sync, stats, levels
// ---------------------------------------------------------------------------------------------

#[test]
fn reviews_due() {
    let d: DueResponse = round_trip("reviews_due");
    let g = d.cards.iter().find(|c| c.card_type.is_grammar()).unwrap();
    assert_eq!(g.word_id, None);
    assert!(g.user_grammar_id.is_some());
    assert_eq!(g.state, CardState::Learning);
    assert_eq!(g.schedule_status, ScheduleStatus::Learning);
    assert_eq!(g.due_at, ms("2026-12-05T04:10:49.522Z"));
    let dg: DueResponse = round_trip("reviews_due_grammar");
    assert!(dg.cards.iter().all(|c| c.card_type.is_grammar()));
}

#[test]
fn sync_full() {
    let s: SyncResponse = round_trip("sync_full");
    assert_eq!(format_iso_ms(s.server_time), "2026-12-05T06:39:03.618Z");
    assert!(s.accepted.is_empty());
    assert!(s.cards.iter().any(|c| c.card_type == CardType::GrammarCloze));
    assert!(!s.grammar_points.is_empty());
}

#[test]
fn stats_and_levels() {
    let s: Stats = round_trip("reviews_stats");
    assert_eq!(s.daily.len(), 7);
    assert_eq!(s.daily[0].date, "2026-11-29");
    let p: Vec<LevelProgress> = round_trip("levels_progress");
    assert_eq!(p.iter().map(|l| l.level).collect::<Vec<_>>(), JlptLevel::LIST_LEVELS);
    let w: PagedLevelWord = round_trip("level_words");
    assert_eq!(w.items[0].kanji.as_deref(), Some("意味"));
}

// ---------------------------------------------------------------------------------------------
// Grammar
// ---------------------------------------------------------------------------------------------

#[test]
fn grammar() {
    let list: PagedGrammarListItem = round_trip("grammar_list");
    assert!(list.items.iter().all(|g| g.status == WordStatus::New || g.user_grammar_id.is_some()));
    let mine: PagedGrammarListItem = round_trip("grammar_mine");
    assert_eq!(mine.items[0].user_grammar_id, Some(275));
    let d: GrammarDetail = round_trip("grammar_detail");
    assert_eq!(d.point.id, 276);
    assert_eq!(d.point.meaning.zh, None);
    assert_eq!(d.point.examples[0].spans, vec![Span::new(6, 9)]);
    assert_eq!(d.mine.as_ref().map(|m| m.grammar_id), Some(276));
    assert_eq!(d.examples[0].spans, vec![Span::new(43, 46)]);
    let e: SentenceExplanation = round_trip("sentence_explain_pending");
    assert_eq!(e.status, AiStatus::Pending);
}

#[test]
fn sentence_explanation_done() {
    let v = json!({
        "status": "done", "translation": "越学日语越有趣。",
        "points": [{ "grammarId": 351, "level": "N3", "pattern": "～ば～ほど", "note": "越……越……" }],
        "error": null
    });
    let e: SentenceExplanation = serde_json::from_value(v.clone()).unwrap();
    assert_eq!(e.points[0].grammar_id, 351);
    assert_json_eq(&v, &serde_json::to_value(&e).unwrap(), "explain");
}

// ---------------------------------------------------------------------------------------------
// Audio, admin, problems
// ---------------------------------------------------------------------------------------------

#[test]
fn tts_voices() {
    let v: Vec<TtsVoice> = round_trip("tts_voices");
    assert_eq!(v[1].speaker, "ずんだもん");
}

#[test]
fn admin() {
    let inv: Vec<Invite> = round_trip("admin_invites");
    assert!(inv.iter().all(|i| i.expires_at > i.created_at));
    let users: Vec<AdminUser> = round_trip("admin_users");
    assert_eq!(users[0].quota.ocr_per_day, 50);
    let jobs: Vec<AdminJob> = round_trip("admin_jobs");
    assert!(jobs.iter().any(|j| j.status == JobStatus::Failed && j.error.is_some()));
    let stats: AdminStats = round_trip("admin_stats");
    assert!(stats.queue.is_empty());
    let busy: AdminStats =
        serde_json::from_value(json!({"users":1,"words":2,"sources":3,"queue":{"ocr":2,"llm":5},"diskMb":12})).unwrap();
    assert_eq!(busy.queue.get("llm"), Some(&5));
}

#[test]
fn problems() {
    let p: Problem = round_trip("problem_not_found");
    assert_eq!(p.status, 404);
    assert_eq!(p.code.as_deref(), Some(problem_code::NOT_FOUND));
    let t: Problem = round_trip("problem_tts_unavailable");
    assert_eq!(t.status, 503);
    assert_eq!(t.title, "语音合成服务不可用");
}

// ---------------------------------------------------------------------------------------------
// Tolerance
// ---------------------------------------------------------------------------------------------

#[test]
fn tolerates_extra_fields_and_legacy_nulls() {
    let s: Sentence = serde_json::from_value(json!({
        "text": "猫。", "start": 0, "end": 2, "tokens": [], "grammar": null, "futureField": [1, 2]
    }))
    .unwrap();
    assert!(s.grammar.is_empty());
    let t: Sentence = serde_json::from_value(json!({"text": "猫。", "start": 0, "end": 2, "tokens": []})).unwrap();
    assert!(t.grammar.is_empty());
}
