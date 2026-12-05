//! Card-face view models: what the front and back of a review card show (Expo `CardFace.tsx`,
//! `GrammarCardFace.tsx`, `grammar/spans.ts`). Labels and layout stay in the UI.
//!
//! Word cards:
//! - recognition: the word (furigana per the user's setting) → reading, meaning, example
//! - recall: the meaning + the example with the word blanked out → the word
//! - listening: audio → word and meaning
//!
//! Grammar cards (the sentence is one of my own examples when there is one, else a published
//! example; chosen by `reps` so it rotates between reviews):
//! - grammar_usage: a sentence with the pattern highlighted → meaning, formation, note
//! - grammar_cloze: the pattern blanked out (meaning and translation as hints) → the form

use crate::model::{
    CardState, CardType, Example, GrammarExample, GrammarPoint, GrammarText, JlptLevel, PosCategory,
    RubySegment, Span, UserGrammar, VerbClass, Word,
};
use crate::reader::ReaderTextSegment;
use crate::reader::span_segments;
use crate::text::{ruby_from_reading, utf16_to_byte};

use super::{CARD_MEANING_MAX, ReviewItem};

/// Blank shown in place of a hidden word / pattern.
const BLANK: char = '＿';

/// Front/back data of a review card.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum CardFace {
    Word { face: WordFace },
    Grammar { face: GrammarFace },
}

/// A word card.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct WordFace {
    pub card_type: CardType,
    pub word_id: i64,
    pub lemma: String,
    pub reading: String,
    /// Furigana segments of the lemma.
    pub ruby: Vec<RubySegment>,
    /// Custom meaning, else up to 4 Chinese meanings joined with "；" (may be empty).
    pub meaning: String,
    /// No meaning yet and the AI translation is pending ("AI 释义生成中").
    pub meaning_pending: bool,
    pub pos: PosCategory,
    pub verb_class: Option<VerbClass>,
    pub level: Option<JlptLevel>,
    pub level_estimated: bool,
    pub pitch: Option<Vec<i32>>,
    pub mnemonic: Option<String>,
    /// The card has never been reviewed.
    pub is_new: bool,
    /// The first (oldest) example, the word highlighted.
    pub example: Option<FaceSentence>,
}

/// A grammar card.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GrammarFace {
    pub card_type: CardType,
    /// `grammar_cloze`: the pattern is blanked out on the front.
    pub cloze: bool,
    pub user_grammar_id: i64,
    pub grammar_id: i64,
    pub pattern: String,
    pub level: JlptLevel,
    /// Chinese when translated, else the published English (may be empty).
    pub meaning: String,
    pub formation: String,
    /// My note on this grammar point.
    pub note: Option<String>,
    /// The Chinese meaning is an AI translation ("AI 翻译").
    pub ai_translated: bool,
    pub is_new: bool,
    /// `None`: no usable sentence ("暂无例句").
    pub sentence: Option<FaceSentence>,
}

/// A sentence on a card, split at the highlighted parts (the word / the grammar pattern).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FaceSentence {
    pub text: String,
    /// The sentence in pieces; `hit` = highlighted.
    pub segments: Vec<ReaderTextSegment>,
    /// The same pieces with each highlighted part replaced by blanks ("＿" × max(2, length)).
    pub cloze_segments: Vec<ReaderTextSegment>,
    pub translation: Option<String>,
    /// No translation yet, one is being generated.
    pub translation_pending: bool,
    /// A word example: its id (for example audio).
    pub example_id: Option<i64>,
    /// A grammar sentence: one of my own examples (else a published one).
    pub mine: bool,
}

/// Custom meaning (trimmed) if set, else the first `max` Chinese meanings joined with "；"
/// (Expo `wordMeaningText`).
pub fn word_meaning_text(word: &Word, max: usize) -> String {
    if let Some(custom) = word.custom_meaning.as_deref().map(str::trim)
        && !custom.is_empty()
    {
        return custom.to_string();
    }
    word.meaning.zh.iter().take(max).map(String::as_str).collect::<Vec<_>>().join("；")
}

/// The face of a review item.
pub fn card_face(item: &ReviewItem) -> CardFace {
    match item {
        ReviewItem::Word { card, word, examples } => CardFace::Word {
            face: word_face(card.card_type, card.state == CardState::New, word, examples.first()),
        },
        ReviewItem::Grammar { card, grammar, point, examples } => CardFace::Grammar {
            face: grammar_face(card.card_type, card.state == CardState::New, card.reps, grammar, point, examples),
        },
    }
}

fn word_face(card_type: CardType, is_new: bool, word: &Word, example: Option<&Example>) -> WordFace {
    let meaning = word_meaning_text(word, CARD_MEANING_MAX);
    WordFace {
        card_type,
        word_id: word.id,
        lemma: word.lemma.clone(),
        reading: word.reading.clone(),
        ruby: ruby_from_reading(&word.lemma, Some(&word.reading)),
        meaning_pending: meaning.is_empty() && word.meaning.pending,
        meaning,
        pos: word.pos,
        verb_class: word.verb_class,
        level: word.level,
        level_estimated: word.level_estimated,
        pitch: word.pitch.clone(),
        mnemonic: word.mnemonic.clone().filter(|m| !m.trim().is_empty()),
        is_new,
        example: example.map(|e| word_sentence(e, &word.lemma)),
    }
}

fn blank(text: &str) -> String {
    std::iter::repeat_n(BLANK, text.chars().count().max(2)).collect()
}

fn seg(text: impl Into<String>, hit: bool) -> ReaderTextSegment {
    ReaderTextSegment { text: text.into(), hit }
}

fn cloze_of(segments: &[ReaderTextSegment]) -> Vec<ReaderTextSegment> {
    segments.iter().map(|s| if s.hit { seg(blank(&s.text), true) } else { s.clone() }).collect()
}

/// `start..end` (UTF-16) located in `text` when it is a non-empty range spelling `surface`.
fn example_parts(e: &Example) -> Option<(&str, &str, &str)> {
    if e.end <= e.start {
        return None;
    }
    let s = utf16_to_byte(&e.text, e.start as usize)?;
    let t = utf16_to_byte(&e.text, e.end as usize)?;
    let surface = e.text.get(s..t)?;
    (surface == e.surface).then(|| (&e.text[..s], surface, &e.text[t..]))
}

fn word_sentence(e: &Example, lemma: &str) -> FaceSentence {
    let (segments, cloze_segments) = match example_parts(e) {
        Some((before, surface, after)) => {
            let mut segs = Vec::with_capacity(3);
            if !before.is_empty() {
                segs.push(seg(before, false));
            }
            segs.push(seg(surface, true));
            if !after.is_empty() {
                segs.push(seg(after, false));
            }
            let cloze = cloze_of(&segs);
            (segs, cloze)
        }
        None => {
            // Offsets do not match: show the sentence as is; blank out the lemma where it occurs.
            let mut cloze = Vec::new();
            if lemma.is_empty() {
                cloze.push(seg(e.text.clone(), false));
            } else {
                for (i, part) in e.text.split(lemma).enumerate() {
                    if i > 0 {
                        cloze.push(seg("＿＿", true));
                    }
                    if !part.is_empty() {
                        cloze.push(seg(part, false));
                    }
                }
            }
            (vec![seg(e.text.clone(), false)], cloze)
        }
    };
    FaceSentence {
        text: e.text.clone(),
        segments,
        cloze_segments,
        translation: e.translation.clone().filter(|t| !t.is_empty()),
        translation_pending: e.translation_pending,
        example_id: Some(e.id),
        mine: false,
    }
}

/// Chinese if translated, else the published English (Expo `grammarText`).
pub fn grammar_text(t: &GrammarText) -> String {
    t.zh.clone().or_else(|| t.en.clone()).unwrap_or_default()
}

/// The sentence a grammar card shows: one of my own examples first, else a published one;
/// with `need_spans` only sentences with marked spans qualify (Expo `pickGrammarSentence`).
pub fn pick_grammar_sentence(
    point: &GrammarPoint,
    examples: &[GrammarExample],
    need_spans: bool,
    seed: u32,
) -> Option<FaceSentence> {
    let build = |text: &str, spans: &[Span], translation: Option<String>, pending: bool, mine: bool| {
        let segments = span_segments(text, spans);
        FaceSentence {
            text: text.to_string(),
            cloze_segments: cloze_of(&segments),
            segments,
            translation: translation.filter(|t| !t.is_empty()),
            translation_pending: pending,
            example_id: None,
            mine,
        }
    };
    let mine: Vec<&GrammarExample> = examples.iter().filter(|e| !need_spans || !e.spans.is_empty()).collect();
    if !mine.is_empty() {
        let e = mine[seed as usize % mine.len()];
        return Some(build(&e.text, &e.spans, e.translation.clone(), e.translation_pending, true));
    }
    let published: Vec<_> = point.examples.iter().filter(|e| !need_spans || !e.spans.is_empty()).collect();
    if !published.is_empty() {
        let e = published[seed as usize % published.len()];
        return Some(build(&e.ja, &e.spans, e.en.clone(), false, false));
    }
    None
}

fn grammar_face(
    card_type: CardType,
    is_new: bool,
    reps: i32,
    grammar: &UserGrammar,
    point: &GrammarPoint,
    examples: &[GrammarExample],
) -> GrammarFace {
    let cloze = card_type == CardType::GrammarCloze;
    GrammarFace {
        card_type,
        cloze,
        user_grammar_id: grammar.id,
        grammar_id: point.id,
        pattern: point.pattern.clone(),
        level: point.level,
        meaning: grammar_text(&point.meaning),
        formation: grammar_text(&point.formation),
        note: grammar.note.clone().filter(|n| !n.trim().is_empty()),
        ai_translated: point.meaning.zh.is_some(),
        is_new,
        sentence: pick_grammar_sentence(point, examples, cloze, reps.max(0) as u32),
    }
}
