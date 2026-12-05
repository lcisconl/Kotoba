//! Reader invariants on fresh analyses from a running dev server. Skipped unless
//! `KOTOBA_LIVE_URL` is set (e.g. `KOTOBA_LIVE_URL=http://127.0.0.1:18090`); credentials from
//! `KOTOBA_LIVE_USER` / `KOTOBA_LIVE_PASSWORD` (required; usually the dev admin). Analyses use
//! `save = false`, so nothing is stored apart from the login session.

use kotoba_core::model::*;
use kotoba_core::reader::*;
use serde::de::DeserializeOwned;

async fn decode<T: DeserializeOwned>(path: &str, res: reqwest::Response) -> T {
    let status = res.status();
    let text = res.text().await.unwrap();
    assert!(status.is_success(), "{path}: HTTP {status}: {text}");
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}\n{text}"))
}

fn check_invariants(analysis: &Analysis) {
    let reader = Reader::from_analysis(analysis.clone());
    let split: Vec<String> =
        analysis.sentences.iter().flat_map(|s| &s.tokens).filter(|t| t.parts.is_some()).map(token_key).collect();
    for split in [vec![], split] {
        let doc = reader.document(ReaderOptions { my_level: Some(JlptLevel::N4), show_furigana: true, show_grammar: true, split });
        let mut n = 0;
        for p in &doc.paragraphs {
            for s in &p.sentences {
                let sentence = &analysis.sentences[s.index as usize];
                let mut plain = String::new();
                for u in &s.units {
                    match u {
                        ReaderUnit::Gap { text, .. } => plain.push_str(text),
                        ReaderUnit::Token { token } => {
                            token.pieces.iter().flat_map(|p| &p.segments).for_each(|g| plain.push_str(&g.t));
                            let hits = reader.hits_at(s.index, token.key.clone(), true).unwrap();
                            assert!(hits.iter().all(|h| sentence.grammar.contains(h)));
                            if token.clickable {
                                let ex = reader.word_example(s.index, token.key.clone(), None).unwrap();
                                assert_eq!(ex.surface, token.text, "{}", sentence.text);
                            }
                        }
                        ReaderUnit::GrammarChip { chip } => assert_eq!(chip.count as usize, sentence.grammar.len()),
                    }
                }
                let expected: String = sentence.text.chars().filter(|&c| c != '\r' && c != '\n').collect();
                assert_eq!(plain, expected);
                for hit in &sentence.grammar {
                    let g = reader.grammar_sentence(s.index, hit.grammar_id, None).unwrap();
                    assert_eq!(g.spans.len(), hit.spans.len());
                }
                reader.sentence_panel(s.index).unwrap();
                n += 1;
            }
        }
        assert_eq!(n, analysis.sentences.len());
    }
}

#[tokio::test]
async fn live_analyses_render() {
    let Ok(base) = std::env::var("KOTOBA_LIVE_URL") else {
        eprintln!("KOTOBA_LIVE_URL not set; skipping");
        return;
    };
    let base = base.trim_end_matches('/').to_owned();
    let username = std::env::var("KOTOBA_LIVE_USER").unwrap_or_else(|_| "admin".into());
    let password = std::env::var("KOTOBA_LIVE_PASSWORD").expect("set KOTOBA_LIVE_PASSWORD (and KOTOBA_LIVE_USER) for the live tests");
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let http = reqwest::Client::builder().build().unwrap();
    let login = LoginRequest { username, password, device_name: "kotoba-core reader_live test".into() };
    let res = http.post(format!("{base}/api/auth/login")).json(&login).send().await.unwrap();
    let auth: AuthResult = decode("/auth/login", res).await;

    let texts = [
        "𠮷野家で牛丼を食べました。 とても美味しかったです🍣！\n\n風邪を引いたら、早く寝ることだ。",
        "日本語能力試験 N3 に合格した。値段が高すぎて、あまり食べられなかった。\r\n東京都は新しい観光案内所を開きます。",
        "日本語を勉強すればするほど、面白くなると思います。𩸽を焼いて食べたことがある。",
    ];
    for text in texts {
        let body = AnalyzeTextRequest { text: text.into(), title: None, save: Some(false) };
        let res = http.post(format!("{base}/api/analyze/text")).bearer_auth(&auth.access_token).json(&body).send().await.unwrap();
        let analysis: Analysis = decode("/analyze/text", res).await;
        check_invariants(&analysis);
    }

    // Stored sources (image sources get an overlay layer).
    let res = http.get(format!("{base}/api/sources?limit=20")).bearer_auth(&auth.access_token).send().await.unwrap();
    let sources: PagedSourceSummary = decode("/sources", res).await;
    for s in sources.items.iter().take(5) {
        let res = http.get(format!("{base}/api/sources/{}", s.id)).bearer_auth(&auth.access_token).send().await.unwrap();
        let analysis: Analysis = decode("/sources/{id}", res).await;
        check_invariants(&analysis);
        let reader = Reader::from_analysis(analysis);
        if reader.summary().is_image {
            assert!(reader.image_layer(None).is_some());
        }
    }
}
