//! Reader model against real analyses captured from the dev server:
//! - `fixtures/api/analyze_text.json`: grammar spans crossing tokens and kanji runs, a compound,
//!   an emoji token;
//! - `fixtures/reader/mixed_text.json`: a rare kanji outside the BMP (𠮷) and an emoji before
//!   later offsets, gap text, blank lines, a paragraph longer than 400 units, a learning word and
//!   a grammar point in the library (see `fixtures/reader/README.md`);
//! - `fixtures/api/source_image.json`: an image source with token boxes and OCR lines.

use kotoba_core::CoreError;
use kotoba_core::model::*;
use kotoba_core::reader::*;

fn load(path: &str) -> Analysis {
    let full = format!("{}/tests/fixtures/{path}", env!("CARGO_MANIFEST_DIR"));
    let json = std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{full}: {e}"));
    serde_json::from_str(&json).unwrap_or_else(|e| panic!("{full}: {e}"))
}

fn opts(show_furigana: bool, show_grammar: bool) -> ReaderOptions {
    ReaderOptions { my_level: None, show_furigana, show_grammar, split: vec![] }
}

fn sentences(doc: &ReaderDocument) -> Vec<&ReaderSentence> {
    doc.paragraphs.iter().flat_map(|p| p.sentences.iter()).collect()
}

fn tokens(s: &ReaderSentence) -> Vec<&ReaderToken> {
    s.units.iter().filter_map(|u| if let ReaderUnit::Token { token } = u { Some(token) } else { None }).collect()
}

fn token<'a>(doc: &'a ReaderDocument, key: &str) -> &'a ReaderToken {
    sentences(doc).into_iter().flat_map(tokens).find(|t| t.key == key).unwrap_or_else(|| panic!("no token {key}"))
}

fn chip(s: &ReaderSentence) -> Option<&ReaderGrammarChip> {
    s.units.iter().find_map(|u| if let ReaderUnit::GrammarChip { chip } = u { Some(chip) } else { None })
}

fn gaps(s: &ReaderSentence) -> Vec<&str> {
    s.units.iter().filter_map(|u| if let ReaderUnit::Gap { text, .. } = u { Some(text.as_str()) } else { None }).collect()
}

/// Base text of a sentence's units (gaps + pieces).
fn plain(s: &ReaderSentence) -> String {
    let mut out = String::new();
    for u in &s.units {
        match u {
            ReaderUnit::Gap { text, .. } => out.push_str(text),
            ReaderUnit::Token { token } => token.pieces.iter().flat_map(|p| &p.segments).for_each(|g| out.push_str(&g.t)),
            ReaderUnit::GrammarChip { .. } => {}
        }
    }
    out
}

/// `(text of piece, underlined grammar id)` per piece, readings shown as `漢(かん)`.
fn pieces(t: &ReaderToken) -> Vec<(String, Option<i64>)> {
    t.pieces
        .iter()
        .map(|p| {
            let text = p
                .segments
                .iter()
                .map(|s| match &s.r {
                    Some(r) => format!("{}({r})", s.t),
                    None => s.t.clone(),
                })
                .collect::<String>();
            (text, p.underline.map(|u| u.grammar_id))
        })
        .collect()
}

fn seg_pairs(segs: &[ReaderTextSegment]) -> Vec<(&str, bool)> {
    segs.iter().map(|s| (s.text.as_str(), s.hit)).collect()
}

// ---------------------------------------------------------------------------------------------
// analyze_text.json
// ---------------------------------------------------------------------------------------------

#[test]
fn units_rebuild_every_sentence() {
    for path in ["api/analyze_text.json", "reader/mixed_text.json", "api/source_image.json"] {
        let analysis = load(path);
        let reader = Reader::from_analysis(analysis.clone());
        let all_split: Vec<String> =
            analysis.sentences.iter().flat_map(|s| &s.tokens).filter(|t| t.parts.is_some()).map(token_key).collect();
        for split in [vec![], all_split] {
            for (furigana, grammar) in [(true, true), (false, false), (true, false), (false, true)] {
                let doc = reader.document(ReaderOptions { my_level: None, show_furigana: furigana, show_grammar: grammar, split: split.clone() });
                let ss = sentences(&doc);
                assert_eq!(ss.len(), analysis.sentences.len(), "{path}");
                for (i, s) in ss.iter().enumerate() {
                    assert_eq!(s.index as usize, i);
                    let expected: String = analysis.sentences[i].text.chars().filter(|&c| c != '\n' && c != '\r').collect();
                    assert_eq!(plain(s), expected, "{path} sentence {i}");
                    if !furigana {
                        assert!(tokens(s).iter().flat_map(|t| &t.pieces).flat_map(|p| &p.segments).all(|g| g.r.is_none()));
                    }
                    if !grammar {
                        assert!(chip(s).is_none());
                        assert!(tokens(s).iter().flat_map(|t| &t.pieces).all(|p| p.underline.is_none()));
                    }
                }
                assert_eq!(doc.reserve_ruby_space, furigana);
            }
        }
    }
}

#[test]
fn grammar_underline_splits_kana_and_keeps_kanji_whole() {
    let reader = Reader::from_analysis(load("api/analyze_text.json"));
    let doc = reader.document(opts(true, true));

    // 行った (18..21) with ～たことがある [20, 26): only た is underlined, 行 keeps its reading.
    let itta = token(&doc, "18:21");
    assert_eq!(pieces(itta), vec![("行(い)っ".into(), None), ("た".into(), Some(158))]);
    let u = itta.pieces[1].underline.unwrap();
    assert_eq!((u.level, u.dashed, u.hit_index), (JlptLevel::N4, true, 2));

    // ある (24..26) lies under [20,26) and [23,26): the first mark (start asc, end desc) wins.
    assert_eq!(pieces(token(&doc, "24:26")), vec![("ある".into(), Some(158))]);

    // 食べられなかった (54..62): られ = Verb られる, なかっ = あまり～ない second segment.
    assert_eq!(
        pieces(token(&doc, "54:62")),
        vec![("食(た)べ".into(), None), ("られ".into(), Some(199)), ("なかっ".into(), Some(62)), ("た".into(), None)]
    );

    // 思います (83..87) with ～と思う [82, 85): the kanji run 思 is touched -> underlined whole.
    assert_eq!(pieces(token(&doc, "83:87")), vec![("思(おも)い".into(), Some(237)), ("ます".into(), None)]);

    // A grammar span over a whole non-clickable chunk: tap opens grammar.
    let ni = token(&doc, "8:9");
    assert!(!ni.clickable);
    assert_eq!(ni.tap, TokenTap::Grammar);
    assert_eq!(ni.look, TokenLook::Plain);
    assert_eq!(ni.accessibility_label, "语法：～（場所）に～があります");
    // と (5..6) only has a panel hit: not underlined, not interactive.
    let to = token(&doc, "5:6");
    assert_eq!(to.tap, TokenTap::Inert);
    assert_eq!(pieces(to), vec![("と".into(), None)]);
    assert_eq!(to.accessibility_label, "と");

    // Grammar off: same particle is inert, the clickable word keeps opening the word sheet.
    let off = reader.document(opts(true, false));
    assert_eq!(token(&off, "8:9").tap, TokenTap::Inert);
    assert_eq!(token(&off, "18:21").tap, TokenTap::Word);
    assert_eq!(pieces(token(&off, "18:21")), vec![("行(い)った".into(), None)]);
}

#[test]
fn grammar_chip_counts_all_hits() {
    let reader = Reader::from_analysis(load("api/analyze_text.json"));
    let doc = reader.document(opts(true, true));
    let ss = sentences(&doc);
    let c0 = chip(ss[0]).expect("chip");
    assert_eq!((c0.sentence_index, c0.count), (0, 3)); // 1 panel + 2 highlight hits
    assert_eq!(c0.label, "语法 3");
    assert_eq!(c0.accessibility_label, "这句话的语法：3 个语法点");
    assert!(matches!(ss[0].units.last(), Some(ReaderUnit::GrammarChip { .. })));
    assert_eq!(chip(ss[1]).map(|c| c.count), Some(6));
    assert!(chip(ss[3]).is_none(), "no hits, no chip");
}

#[test]
fn compounds_split_on_request() {
    let reader = Reader::from_analysis(load("api/analyze_text.json"));
    let doc = reader.document(opts(true, true));
    let nihongo = token(&doc, "63:66");
    assert_eq!(nihongo.compound_key.as_deref(), Some("63:66"));
    assert!(!nihongo.split_part);
    assert_eq!(nihongo.accessibility_hint.as_deref(), Some("长按拆分复合词"));
    assert_eq!(nihongo.accessibility_label, "日本語");
    assert!(token(&doc, "0:2").compound_key.is_none());

    let split = reader.document(ReaderOptions { split: vec!["63:66".into()], ..opts(true, true) });
    let s2 = sentences(&split)[2];
    let keys: Vec<&str> = tokens(s2).iter().map(|t| t.key.as_str()).collect();
    assert_eq!(&keys[..3], &["63:65", "65:66", "66:67"]);
    let part = token(&split, "63:65");
    assert!(part.split_part);
    assert_eq!(part.compound_key.as_deref(), Some("63:66"), "long press on a part re-joins the compound");
    assert!(part.accessibility_hint.is_none());
    assert_eq!(pieces(part), vec![("日本(にっぽん)".into(), None)]);
    // Parts resolve in every lookup.
    assert_eq!(reader.token(2, "65:66".into()).unwrap().text, "語");
    let ex = reader.word_example(2, "65:66".into(), None).unwrap();
    assert_eq!((ex.start, ex.end, ex.surface.as_str()), (2, 3, "語"));
}

#[test]
fn looks_follow_my_level() {
    let reader = Reader::from_analysis(load("api/analyze_text.json"));
    let doc = reader.document(opts(true, false));
    assert_eq!(token(&doc, "0:2").look, TokenLook::New); // 昨日 N5
    assert_eq!(token(&doc, "88:90").look, TokenLook::New); // 🍣, no level
    let n4 = reader.document(ReaderOptions { my_level: Some(JlptLevel::N4), ..opts(true, false) });
    assert_eq!(token(&n4, "0:2").look, TokenLook::NewFaint); // N5 < N4
    assert_eq!(token(&n4, "43:45").look, TokenLook::New); // 値段 N4
    assert_eq!(token(&n4, "88:90").look, TokenLook::New);
    assert_eq!(token(&n4, "2:3").look, TokenLook::Plain); // 、
    let t = token(&n4, "0:2");
    assert_eq!((t.level, t.status, t.word_id, t.clickable), (Some(JlptLevel::N5), WordStatus::New, None, true));
}

#[test]
fn single_paragraph_without_line_breaks() {
    let reader = Reader::from_analysis(load("api/analyze_text.json"));
    let doc = reader.document(opts(true, true));
    assert_eq!(doc.paragraphs.len(), 1);
    assert_eq!(doc.paragraphs[0].key, "0");
    assert!(!doc.paragraphs[0].continued);
}

#[test]
fn hits_at_tokens() {
    let reader = Reader::from_analysis(load("api/analyze_text.json"));
    let ids = |v: Vec<GrammarHit>| v.into_iter().map(|h| h.grammar_id).collect::<Vec<_>>();
    assert_eq!(ids(reader.hits_at(1, "54:62".into(), true).unwrap()), vec![62, 199]);
    assert_eq!(ids(reader.hits_at(0, "5:6".into(), true).unwrap()), vec![31]);
    assert!(reader.hits_at(0, "5:6".into(), false).unwrap().is_empty());
    assert_eq!(ids(reader.hits_at(0, "23:24".into(), false).unwrap()), vec![136, 158]);
    assert!(reader.hits_at(0, "0:2".into(), true).unwrap().is_empty());
}

#[test]
fn word_example_offsets_are_sentence_relative() {
    let reader = Reader::from_analysis(load("api/analyze_text.json"));
    // Emoji at the start of a sentence: 2 UTF-16 units.
    let sushi = reader.word_example(3, "88:90".into(), None).unwrap();
    assert_eq!(
        sushi,
        ExampleSentenceInput { text: "🍣を食べたい。".into(), surface: "🍣".into(), start: 0, end: 2, source_id: None }
    );
    let tabetai = reader.word_example(3, "91:95".into(), Some(7)).unwrap();
    assert_eq!((tabetai.start, tabetai.end, tabetai.surface.as_str(), tabetai.source_id), (3, 7, "食べたい", Some(7)));
    let json = serde_json::to_value(&tabetai).unwrap();
    assert_eq!(json, serde_json::json!({"text": "🍣を食べたい。", "surface": "食べたい", "start": 3, "end": 7, "sourceId": 7}));
}

#[test]
fn grammar_sentence_spans_and_panel() {
    let reader = Reader::from_analysis(load("api/analyze_text.json"));
    let g = reader.grammar_sentence(1, 62, None).unwrap();
    assert_eq!(g.spans, vec![Span::new(24, 27), Span::new(31, 34)]);
    assert_eq!(g.source_id, None);
    assert_eq!(
        seg_pairs(&reader.grammar_sentence_segments(1, 62).unwrap()),
        vec![("料理はとても美味しかったけれど、値段が高すぎて、", false), ("あまり", true), ("食べられ", false), ("なかっ", true), ("た。", false)]
    );
    // Not detected in this sentence: sentence without spans, no "本句" block.
    assert!(reader.grammar_sentence(1, 999, Some(3)).unwrap().spans.is_empty());
    assert!(reader.grammar_sentence_segments(1, 999).unwrap().is_empty());

    let panel = reader.sentence_panel(0).unwrap();
    assert_eq!(panel.hits.iter().map(|h| h.grammar_id).collect::<Vec<_>>(), vec![31, 136, 158]);
    assert_eq!(
        seg_pairs(&panel.segments),
        vec![("昨日、友達", false), ("と", true), ("一緒", false), ("に", true), ("新しいレストランへ行っ", false), ("たことがある", true), ("。", false)]
    );
    assert_eq!(panel.explain_text, "昨日、友達と一緒に新しいレストランへ行ったことがある。");
    assert!(!panel.explain_too_long);
    assert_eq!(panel.explain_max_length, 300);

    let detected = reader.ai_point_hit(0, 158, JlptLevel::N1, "x".into()).unwrap();
    assert_eq!((detected.level, detected.display), (JlptLevel::N4, GrammarHitDisplay::Highlight));
    let missed = reader.ai_point_hit(0, 500, JlptLevel::N3, "～ものだ".into()).unwrap();
    assert_eq!((missed.grammar_id, missed.level, missed.pattern.as_str()), (500, JlptLevel::N3, "～ものだ"));
    assert!(missed.spans.is_empty());
    assert_eq!((missed.display, missed.status, missed.user_grammar_id), (GrammarHitDisplay::Panel, WordStatus::New, None));
}

#[test]
fn lookups_reject_unknown_handles() {
    let reader = Reader::from_analysis(load("api/analyze_text.json"));
    assert!(matches!(reader.token(99, "0:2".into()), Err(CoreError::InvalidInput { .. })));
    assert!(matches!(reader.token(1, "0:2".into()), Err(CoreError::InvalidInput { .. })));
    assert!(matches!(reader.hits_at(0, "nope".into(), true), Err(CoreError::InvalidInput { .. })));
    assert!(matches!(reader.sentence_panel(4), Err(CoreError::InvalidInput { .. })));
    assert!(matches!(reader.word_example(0, "1:2".into(), None), Err(CoreError::InvalidInput { .. })));
    assert_eq!(reader.sentence_count(), 4);
    assert!(reader.image_layer(None).is_none());
}

// ---------------------------------------------------------------------------------------------
// mixed_text.json
// ---------------------------------------------------------------------------------------------

#[test]
fn paragraphs_break_on_newlines_and_long_runs() {
    let reader = Reader::from_analysis(load("reader/mixed_text.json"));
    let doc = reader.document(opts(true, true));
    let shape: Vec<(&str, usize, bool)> =
        doc.paragraphs.iter().map(|p| (p.key.as_str(), p.sentences.len(), p.continued)).collect();
    assert_eq!(
        shape,
        vec![
            ("0", 2, false),    // "。 " -> same paragraph; "\n\n" ends it
            ("31", 4, false),   // ends at "\n"
            ("100", 13, false), // 13 x 31 = 403 >= 400 -> cut
            ("503", 1, true),   // the rest of that paragraph, ends at "\n　"
            ("536", 2, false),
        ]
    );
    let plans = build_paragraphs(reader.analysis());
    assert_eq!(plans[2].sentences, 6..19);
}

#[test]
fn gaps_and_surrogates_in_mixed_text() {
    let reader = Reader::from_analysis(load("reader/mixed_text.json"));
    let doc = reader.document(opts(true, true));
    let ss = sentences(&doc);

    // 𠮷 (2 UTF-16 units) is an unknown, non-clickable symbol; offsets after it still line up.
    let yoshi = token(&doc, "0:2");
    assert_eq!((yoshi.text.as_str(), yoshi.clickable, yoshi.tap), ("𠮷", false, TokenTap::Inert));
    assert_eq!(pieces(token(&doc, "2:4")), vec![("野家(のえ)".into(), None)]);
    let panel = reader.sentence_panel(0).unwrap();
    assert_eq!(seg_pairs(&panel.segments), vec![("𠮷野家", false), ("で", true), ("牛丼を食べました。", false)]);
    assert_eq!(panel.hits.len(), 1);
    assert!(gaps(ss[0]).is_empty());

    // 🍣 after a sentence whose start is past the inter-sentence space.
    let ex = reader.word_example(1, "26:28".into(), None).unwrap();
    assert_eq!((ex.start, ex.end, ex.surface.as_str()), (11, 13, "🍣"));
    assert_eq!(ex.text, "とても美味しかったです🍣！");

    // Spaces inside a sentence become gap units; text between sentences is not rendered.
    let last = ss.last().unwrap();
    assert_eq!(gaps(last), vec![" ", " "]);
    assert!(matches!(&last.units[1], ReaderUnit::Gap { text, .. } if text == " "));
    assert_eq!(plain(last), "日本語能力試験 N3 に合格した。");
    let compound = token(&doc, "552:559");
    assert_eq!(compound.look, TokenLook::NewFaint, "proper noun");
    assert_eq!(compound.compound_key.as_deref(), Some("552:559"));
}

#[test]
fn library_status_drives_underline_style_and_look() {
    let reader = Reader::from_analysis(load("reader/mixed_text.json"));
    let doc = reader.document(opts(true, true));
    // ～ことだ is in my grammar library (learning): solid; い-Adjective く is new: dashed.
    let koto = token(&doc, "548:551");
    assert_eq!(pieces(koto), vec![("ことだ".into(), Some(276))]);
    assert!(!koto.pieces[0].underline.unwrap().dashed);
    let hayaku = token(&doc, "544:546");
    assert_eq!(pieces(hayaku), vec![("早(はや)く".into(), Some(14))]);
    assert!(hayaku.pieces[0].underline.unwrap().dashed);
    // 観光案内所 is a learning word; split, its parts carry their own (new) status.
    let kanko = token(&doc, "54:59");
    assert_eq!((kanko.look, kanko.status), (TokenLook::Learning, WordStatus::Learning));
    let split = reader.document(ReaderOptions { split: vec!["54:59".into()], my_level: Some(JlptLevel::N4), ..opts(true, true) });
    let parts: Vec<(String, TokenLook)> = ["54:56", "56:58", "58:59"].iter().map(|k| (token(&split, k).text.clone(), token(&split, k).look)).collect();
    assert_eq!(parts, vec![("観光".into(), TokenLook::New), ("案内".into(), TokenLook::New), ("所".into(), TokenLook::New)]);
    // Grammar spans crossing a kanji run: に なります [124, 127) over 賑やかに / なりました.
    assert_eq!(pieces(token(&doc, "121:125")), vec![("賑(にぎ)やか".into(), None), ("に".into(), Some(21))]);
    assert_eq!(pieces(token(&doc, "125:130")), vec![("なり".into(), Some(21)), ("ました".into(), None)]);
    // ので [113, 115) covers two non-clickable chunks.
    assert_eq!(token(&doc, "113:114").tap, TokenTap::Grammar);
    assert_eq!(token(&doc, "114:115").accessibility_label, "语法：～ので");
}

#[test]
fn summary_of_text_and_image_sources() {
    let text = Reader::from_analysis(load("reader/mixed_text.json")).summary();
    assert_eq!((text.is_image, text.is_empty, text.has_compounds, text.title.clone(), text.source_id), (false, false, true, None, None));

    let api = load("api/analyze_text.json");
    let s = Reader::from_analysis(api.clone()).summary();
    assert_eq!(s.coverage_percent, (api.difficulty.coverage * 100.0).round() as i32);
    assert_eq!(s.overall_level, api.difficulty.overall_level.or(api.difficulty.suggested_level));
    assert_eq!(s.show_distribution, api.difficulty.token_count > 0);

    let img = load("api/source_image.json");
    let s = Reader::from_analysis(img.clone()).summary();
    assert!(s.is_image);
    assert_eq!(s.title.as_deref(), Some("v-1.png"));
    assert_eq!(s.source_id, Some(4));
    assert_eq!(s.grammar_level, None);
    assert!(s.show_level_split);
    assert_eq!(s.overall_level, Some(JlptLevel::Beyond));

    let empty = Analysis { sentences: vec![], ..img };
    assert!(Reader::from_analysis(empty).summary().is_empty);
}

// ---------------------------------------------------------------------------------------------
// source_image.json
// ---------------------------------------------------------------------------------------------

#[test]
fn image_overlays_use_token_boxes() {
    let analysis = load("api/source_image.json");
    let reader = Reader::from_analysis(analysis.clone());
    let layer = reader.image_layer(None).expect("image layer");
    assert_eq!((layer.width, layer.height), (304, 800));
    let clickable: Vec<&AnalyzedToken> =
        analysis.sentences.iter().flat_map(|s| &s.tokens).filter(|t| t.clickable && t.boxes.is_some()).collect();
    assert_eq!(layer.overlays.len(), clickable.len());
    let first = &layer.overlays[0];
    assert_eq!((first.token_key.as_str(), first.sentence_index), ("0:2", 0));
    assert_eq!(first.quads, analysis.sentences[0].tokens[0].boxes.clone().unwrap());
    let kanko = layer.overlays.iter().find(|o| o.token_key == "18:23").unwrap();
    assert_eq!((kanko.look, kanko.sentence_index), (TokenLook::Learning, 1));

    let n4 = reader.image_layer(Some(JlptLevel::N4)).unwrap();
    assert_eq!(n4.overlays[0].look, TokenLook::NewFaint);

    // Tokens of an image source keep their keys / lookups in the text tab too.
    assert_eq!(reader.word_example(1, "18:23".into(), None).unwrap().source_id, Some(4));
}

#[test]
fn image_overlays_fall_back_to_ocr_lines() {
    let mut analysis = load("api/source_image.json");
    let expected = Reader::from_analysis(analysis.clone()).image_layer(None).unwrap();
    for s in &mut analysis.sentences {
        for t in &mut s.tokens {
            t.boxes = None;
        }
    }
    let computed = Reader::from_analysis(analysis.clone()).image_layer(None).unwrap();
    assert_eq!(computed.overlays.len(), expected.overlays.len());
    for (c, e) in computed.overlays.iter().zip(&expected.overlays) {
        assert_eq!(c.token_key, e.token_key);
        assert_eq!(c.quads.len(), e.quads.len());
        for (cq, eq) in c.quads.iter().zip(&e.quads) {
            for (cp, ep) in cq.points().iter().zip(eq.points()) {
                assert!((cp.x - ep.x).abs() <= 0.11 && (cp.y - ep.y).abs() <= 0.11, "{}: {cp:?} vs {ep:?}", c.token_key);
            }
        }
    }
    // Invalid image metadata: no layer.
    if let Some(img) = analysis.image.as_mut() {
        img.width = 0;
    }
    assert!(Reader::from_analysis(analysis).image_layer(None).is_none());
}

// ---------------------------------------------------------------------------------------------
// Synthetic edge cases
// ---------------------------------------------------------------------------------------------

/// Builds a one-sentence analysis from compact token specs.
fn synthetic(text: &str, tokens: serde_json::Value, grammar: serde_json::Value) -> Analysis {
    let len: usize = text.encode_utf16().count();
    serde_json::from_value(serde_json::json!({
        "source": null,
        "text": text,
        "sentences": [{ "text": text, "start": 0, "end": len, "tokens": tokens, "grammar": grammar }],
        "difficulty": { "coverage": 0.0, "tokenCount": 0, "distribution": {} }
    }))
    .unwrap()
}

#[test]
fn grammar_span_over_emoji_and_rare_kanji() {
    // UTF-16: 𠮷 0..2 (with reading), 🍣 2..4, す 4, ぎ 5, 、 6 (untokenised), て 7, \r\n 8..10.
    let analysis = synthetic(
        "𠮷🍣すぎ、て\r\n",
        serde_json::json!([
            { "text": "𠮷", "start": 0, "end": 2, "clickable": true, "ruby": [{ "t": "𠮷", "r": "よし" }], "status": "new" },
            { "text": "🍣すぎ", "start": 2, "end": 6, "clickable": true, "ruby": [], "status": "known" },
            { "text": "て", "start": 7, "end": 8, "clickable": false, "ruby": [{ "t": "て" }], "status": "new" }
        ]),
        serde_json::json!([
            { "grammarId": 1, "level": "N4", "pattern": "～すぎる", "spans": [[1, 2], [4, 6]], "display": "highlight", "status": "known" },
            { "grammarId": 2, "level": "N5", "pattern": "Verb て", "spans": [[7, 8]], "display": "highlight", "status": "new" }
        ]),
    );
    let reader = Reader::from_analysis(analysis);
    let doc = reader.document(opts(true, true));
    let s = sentences(&doc)[0];
    // A span touching the atomic 𠮷 run underlines the whole run.
    assert_eq!(pieces(token(&doc, "0:2")), vec![("𠮷(よし)".into(), Some(1))]);
    // Without ruby the chunk falls back to its text; 🍣 (2 units) stays unmarked, すぎ marked.
    assert_eq!(pieces(token(&doc, "2:6")), vec![("🍣".into(), None), ("すぎ".into(), Some(1))]);
    let u = token(&doc, "2:6").pieces[1].underline.unwrap();
    assert!(!u.dashed, "grammar point in the library: solid");
    assert_eq!(token(&doc, "2:6").look, TokenLook::Plain, "known word");
    // 、 between tokens is a gap; the trailing \r\n is dropped.
    assert_eq!(gaps(s), vec!["、"]);
    assert_eq!(plain(s), "𠮷🍣すぎ、て");
    let te = token(&doc, "7:8");
    assert_eq!(te.tap, TokenTap::Grammar);
    assert!(te.pieces[0].underline.unwrap().dashed);
    assert_eq!(reader.grammar_sentence(0, 1, None).unwrap().spans, vec![Span::new(1, 2), Span::new(4, 6)]);
    assert_eq!(
        seg_pairs(&reader.grammar_sentence_segments(0, 1).unwrap()),
        vec![("𠮷", true), ("🍣", false), ("すぎ", true), ("、て\r\n", false)]
    );
    let ex = reader.word_example(0, "2:6".into(), None).unwrap();
    assert_eq!((ex.surface.as_str(), ex.start, ex.end), ("🍣すぎ", 2, 6));
    assert_eq!(doc.paragraphs.len(), 1);
}

#[test]
fn sentence_ending_with_line_break_ends_paragraph() {
    let mut analysis = synthetic("あ\n", serde_json::json!([]), serde_json::json!([]));
    let mut second = analysis.sentences[0].clone();
    second.start = 2;
    second.end = 3;
    second.text = "い".into();
    analysis.text = "あ\nい".into();
    analysis.sentences.push(second);
    let doc = Reader::from_analysis(analysis).document(opts(false, false));
    let shape: Vec<(&str, bool)> = doc.paragraphs.iter().map(|p| (p.key.as_str(), p.continued)).collect();
    assert_eq!(shape, vec![("0", false), ("2", false)]);
    // No tokens: the whole sentence is one gap (line break removed).
    assert_eq!(gaps(&doc.paragraphs[0].sentences[0]), vec!["あ"]);
}

// ---------------------------------------------------------------------------------------------
// Line breaking (kinsoku)
// ---------------------------------------------------------------------------------------------

fn tok(text: &str, start: u32, clickable: bool) -> serde_json::Value {
    let end = start + text.encode_utf16().count() as u32;
    serde_json::json!({
        "text": text, "start": start, "end": end, "clickable": clickable,
        "lemma": if clickable { Some(text) } else { None }, "reading": null, "pos": null, "verbClass": null,
        "suru": false, "proper": false, "ruby": [{"t": text}], "jmdictId": null, "level": null,
        "levelEstimated": false, "status": "new", "wordId": null
    })
}

/// `(text, no_break_before)` of every unit of a paragraph, chips as `("#", false)`.
fn breaks(p: &ReaderParagraph) -> Vec<(String, bool)> {
    p.sentences
        .iter()
        .flat_map(|s| &s.units)
        .map(|u| match u {
            ReaderUnit::Gap { text, no_break_before } => (text.clone(), *no_break_before),
            ReaderUnit::Token { token } => (token.text.clone(), token.no_break_before),
            ReaderUnit::GrammarChip { .. } => ("#".into(), false),
        })
        .collect()
}

#[test]
fn kinsoku_flags_units_that_must_not_start_a_line() {
    // 「今日は、晴れ。」（あ）ね — two sentences in one paragraph; the closing ） of the second is
    // untokenised gap text, and the first sentence has a grammar chip.
    let text = "「今日は、晴れ。」（あ）ね";
    let analysis: Analysis = serde_json::from_value(serde_json::json!({
        "source": null,
        "text": text,
        "sentences": [
            {
                "text": "「今日は、晴れ。」", "start": 0, "end": 9,
                "tokens": [tok("「", 0, false), tok("今日", 1, true), tok("は", 3, false), tok("、", 4, false),
                           tok("晴れ", 5, true), tok("。", 7, false), tok("」", 8, false)],
                "grammar": [{"grammarId": 1, "level": "N5", "pattern": "は", "spans": [[3, 4]], "display": "highlight",
                             "status": "new", "userGrammarId": null}]
            },
            {
                "text": "（あ）ね", "start": 9, "end": 13,
                "tokens": [tok("（", 9, false), tok("あ", 10, true), tok("ね", 12, true)],
                "grammar": []
            }
        ],
        "difficulty": {"coverage": 0, "tokenCount": 4, "distribution": {"N5": 0, "N4": 0, "N3": 0, "N2": 0, "N1": 0, "beyond": 4},
                       "suggestedLevel": null, "grammarCount": 1, "grammarDistribution": null,
                       "grammarSuggestedLevel": null, "overallLevel": null}
    }))
    .unwrap();
    let doc = Reader::new(analysis).document(opts(false, true));
    assert_eq!(doc.paragraphs.len(), 1);
    let got = breaks(&doc.paragraphs[0]);
    let want: Vec<(String, bool)> = [
        ("「", false), // paragraph start
        ("今日", true), // after an opening bracket
        ("は", false),
        ("、", true),
        ("晴れ", false),
        ("。", true),
        ("」", true),
        ("#", false), // the chip is transparent and never flagged
        ("（", false), // across the sentence boundary: 」 may end a line, （ may start one
        ("あ", true),
        ("）", true), // gap text is checked too, and kept whole
        ("ね", false),
    ]
    .iter()
    .map(|(t, b)| (t.to_string(), *b))
    .collect();
    assert_eq!(got, want);
}

#[test]
fn kinsoku_character_classes() {
    use kotoba_core::reader::{is_line_end_prohibited, is_line_start_prohibited};
    for c in "）〕］｝〉》」』】〙〗〟’”｠»)]}、。，．,.・：；:;？！?!‼⁇⁈⁉ーゝゞ々〻ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶㇰㇿ゛゜‐–〜～…‥".chars() {
        assert!(is_line_start_prohibited(c), "{c}");
    }
    for c in "（〔［｛〈《「『【〘〖〝‘“｟«([{".chars() {
        assert!(is_line_end_prohibited(c), "{c}");
        assert!(!is_line_start_prohibited(c), "{c}");
    }
    for c in "あ日a1「".chars() {
        assert!(!is_line_start_prohibited(c), "{c}");
    }
}
