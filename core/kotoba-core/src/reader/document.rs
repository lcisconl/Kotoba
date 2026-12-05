//! The render model of the reading view: paragraphs -> sentences -> units. Port of the layout
//! decisions of the Expo app's `ReadingView.tsx` (`ParagraphView`, `pushGap`, `TokenChunk`,
//! `MarkedRuby`) and the article header of `app/source/[id].tsx` / `DifficultySummary.tsx`.

use std::collections::HashSet;

use crate::model::{Analysis, AnalyzedToken, JlptLevel, LevelCounts, RubySegment, Sentence, WordStatus, WorkPosition};

use super::look::{TokenLook, build_paragraphs_with, token_key, token_look};
use super::marks::{GrammarMark, MarkedPiece, grammar_marks, split_by_marks};
use super::utf16::Utf16Index;

/// "语法" (grammar chip label prefix, Expo `gz.grammar`).
pub(crate) const GRAMMAR_LABEL: &str = "语法";
/// "这句话的语法" (sentence panel title, Expo `gz.reader.panelTitle`).
pub(crate) const PANEL_TITLE: &str = "这句话的语法";
/// Accessibility hint of a merged compound (Expo `ReadingView`).
pub(crate) const SPLIT_HINT: &str = "长按拆分复合词";

/// User options of one rendering of the reading view.
#[derive(Debug, Clone, PartialEq, Eq, Default, uniffi::Record)]
pub struct ReaderOptions {
    /// The user's level (`settings.myLevel`): unknown words easier than it are only faintly marked.
    #[uniffi(default)]
    pub my_level: Option<JlptLevel>,
    /// Furigana above kanji (screen toggle, initially `settings.furiganaDefault`).
    pub show_furigana: bool,
    /// Grammar underline + sentence chips (screen toggle, initially `settings.grammarUnderline`).
    pub show_grammar: bool,
    /// Keys of merged compounds the user split with a long press ([`ReaderToken::compound_key`]).
    #[uniffi(default)]
    pub split: Vec<String>,
}

/// The whole reading view, ready to draw.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ReaderDocument {
    pub paragraphs: Vec<ReaderParagraph>,
    /// Keep the furigana line height on every unit so chunks share a baseline (= furigana on).
    /// Readings (`RubySegment::r`) are already removed when furigana is off.
    pub reserve_ruby_space: bool,
    /// Grammar underlines and chips are included.
    pub show_grammar: bool,
}

/// A paragraph (one item of the lazily rendered list).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ReaderParagraph {
    /// Stable list key (start offset of the first sentence).
    pub key: String,
    /// Continues the previous item (a long paragraph cut at a sentence): no top margin.
    pub continued: bool,
    pub sentences: Vec<ReaderSentence>,
}

/// A sentence: its units flow inline with the other sentences of the paragraph.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ReaderSentence {
    /// Index into the analysis' sentences (pass it back to the lookups).
    pub index: u32,
    pub units: Vec<ReaderUnit>,
}

/// One inline unit of a sentence, in reading order.
///
/// Line breaking (kinsoku): a unit with `no_break_before` must stay on the same line as the unit
/// before it in the paragraph (across sentence boundaries; chips do not count). The UI groups
/// each such unit with its predecessor and only wraps between groups.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum ReaderUnit {
    /// Text between tokens (spaces, untokenised symbols), line breaks removed. Drawn plain,
    /// without furigana, but with the reserved ruby line when furigana is on. Keep it whole.
    Gap { text: String, no_break_before: bool },
    /// A token chunk (or one part of a split compound).
    Token { token: ReaderToken },
    /// The trailing "语法 N" chip of a sentence (grammar on and at least one hit).
    GrammarChip { chip: ReaderGrammarChip },
}

/// What a tap on a token does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TokenTap {
    /// Open the word sheet (clickable tokens).
    Word,
    /// Open the grammar sheet with `hits_at(sentence, key, include_panel = false)` (an
    /// underlined particle / auxiliary).
    Grammar,
    /// Not interactive.
    Inert,
}

/// A token chunk to draw.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ReaderToken {
    /// Stable key (`"start:end"`, UTF-16 offsets into the source text); pass it back to lookups.
    pub key: String,
    pub sentence_index: u32,
    /// Display text of the chunk.
    pub text: String,
    /// Ruby runs, cut where grammar underlines start and end. Draw them side by side; a piece
    /// with `underline` gets a 2px bottom border in the level colour (dashed when `dashed`).
    pub pieces: Vec<ReaderPiece>,
    pub look: TokenLook,
    pub clickable: bool,
    pub tap: TokenTap,
    /// Key to toggle in [`ReaderOptions::split`] on long press: the token's own key for a merged
    /// compound, the parent's key for a part of a split compound, `None` when a long press does
    /// nothing (no compound, or a non-clickable chunk).
    pub compound_key: Option<String>,
    /// Part of a split compound (drawn with a hairline separator on its right).
    pub split_part: bool,
    pub level: Option<JlptLevel>,
    pub level_estimated: bool,
    pub status: WordStatus,
    pub word_id: Option<i64>,
    pub accessibility_label: String,
    pub accessibility_hint: Option<String>,
    /// Must not start a line: keep it on the line of the previous unit (see [`ReaderUnit`]).
    pub no_break_before: bool,
}

/// A run of ruby segments with an optional grammar underline.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReaderPiece {
    pub segments: Vec<RubySegment>,
    pub underline: Option<ReaderUnderline>,
}

/// Grammar underline of a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ReaderUnderline {
    pub grammar_id: i64,
    /// Index of the hit in the sentence's grammar list.
    pub hit_index: u32,
    /// Colour key (`theme.colors.level[level]`).
    pub level: JlptLevel,
    /// Dashed while the grammar point is not in my library (status `new`), solid otherwise.
    pub dashed: bool,
}

/// The "语法 N" chip at the end of a sentence; a tap opens the sentence panel.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReaderGrammarChip {
    pub sentence_index: u32,
    /// All hits of the sentence, panel-only ones included.
    pub count: u32,
    /// "语法 N".
    pub label: String,
    /// "这句话的语法：N 个语法点".
    pub accessibility_label: String,
}

/// Header of the reading screen (title, difficulty summary, hints, which views exist).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ReaderSummary {
    pub source_id: Option<i64>,
    /// Source title, when the analysis was saved with one.
    pub title: Option<String>,
    /// Image source with image metadata: show the 图片 / 文本 tabs (image first).
    pub is_image: bool,
    /// No sentences: show "没有可显示的文本".
    pub is_empty: bool,
    /// Some token is a merged compound: show "长按可拆分复合词".
    pub has_compounds: bool,
    /// 0..1.
    pub coverage: f64,
    /// `round(coverage * 100)` (meter width).
    pub coverage_percent: i32,
    pub token_count: i32,
    /// The badge "建议级别": overall level, else the vocabulary level.
    pub overall_level: Option<JlptLevel>,
    /// Vocabulary level of the "词汇 N4 · 语法 N3" row.
    pub word_level: Option<JlptLevel>,
    /// Grammar level of that row (`None` = "—").
    pub grammar_level: Option<JlptLevel>,
    pub grammar_count: i32,
    /// Show the "词汇 · 语法" row (either level known).
    pub show_level_split: bool,
    pub distribution: LevelCounts,
    /// Show the level distribution bar (token count > 0).
    pub show_distribution: bool,
    /// Parts of imported works: the work title and the previous / next part.
    pub work: Option<WorkPosition>,
}

pub(crate) fn summary(analysis: &Analysis) -> ReaderSummary {
    let d = &analysis.difficulty;
    let source = analysis.source.as_ref();
    let is_image = analysis.image.is_some()
        && source.is_some_and(|s| s.source_type == crate::model::SourceType::Image || s.has_image);
    let coverage_percent = (d.coverage * 100.0).round();
    ReaderSummary {
        source_id: source.map(|s| s.id),
        title: source.map(|s| s.title.clone()).filter(|t| !t.is_empty()),
        is_image,
        is_empty: analysis.sentences.is_empty(),
        has_compounds: analysis.sentences.iter().any(|s| s.tokens.iter().any(has_parts)),
        coverage: d.coverage,
        coverage_percent: if coverage_percent.is_finite() { coverage_percent as i32 } else { 0 },
        token_count: d.token_count,
        overall_level: d.overall_level.or(d.suggested_level),
        word_level: d.suggested_level,
        grammar_level: d.grammar_suggested_level,
        grammar_count: d.grammar_count,
        show_level_split: d.suggested_level.is_some() || d.grammar_suggested_level.is_some(),
        distribution: d.distribution,
        show_distribution: d.token_count > 0,
        work: analysis.work.clone(),
    }
}

pub(crate) fn has_parts(token: &AnalyzedToken) -> bool {
    token.parts.as_ref().is_some_and(|p| !p.is_empty())
}

fn index_u32(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

/// Builds the document. `text_index` indexes `analysis.text`.
pub(crate) fn build(analysis: &Analysis, text_index: &Utf16Index, options: &ReaderOptions) -> ReaderDocument {
    let split: HashSet<&str> = options.split.iter().map(String::as_str).collect();
    let ctx = Ctx { analysis, text_index, options, split };
    let paragraphs = build_paragraphs_with(analysis, text_index)
        .into_iter()
        .map(|p| {
            let mut sentences: Vec<ReaderSentence> = p
                .sentences
                .filter_map(|i| analysis.sentences.get(i).map(|s| ctx.sentence(index_u32(i), s)))
                .collect();
            apply_kinsoku(&mut sentences);
            ReaderParagraph { key: p.key, continued: p.continued, sentences }
        })
        .collect();
    ReaderDocument { paragraphs, reserve_ruby_space: options.show_furigana, show_grammar: options.show_grammar }
}

struct Ctx<'a> {
    analysis: &'a Analysis,
    text_index: &'a Utf16Index,
    options: &'a ReaderOptions,
    split: HashSet<&'a str>,
}

impl Ctx<'_> {
    fn sentence(&self, index: u32, sentence: &Sentence) -> ReaderSentence {
        let mut units = Vec::with_capacity(sentence.tokens.len() + 2);
        let marks = if self.options.show_grammar { grammar_marks(sentence) } else { Vec::new() };
        let mut cursor = sentence.start;
        for token in &sentence.tokens {
            if token.start > cursor {
                self.push_gap(&mut units, cursor, token.start);
            }
            let key = token_key(token);
            let parts = token.parts.as_deref().filter(|p| !p.is_empty() && self.split.contains(key.as_str()));
            match parts {
                Some(parts) => {
                    for part in parts {
                        let unit = self.token(index, sentence, part, &marks, Some(key.clone()), true);
                        units.push(ReaderUnit::Token { token: unit });
                    }
                }
                None => {
                    let compound = has_parts(token).then(|| key.clone());
                    let unit = self.token(index, sentence, token, &marks, compound, false);
                    units.push(ReaderUnit::Token { token: unit });
                }
            }
            cursor = cursor.max(token.end);
        }
        if sentence.end > cursor {
            self.push_gap(&mut units, cursor, sentence.end);
        }
        let count = sentence.grammar.len();
        if self.options.show_grammar && count > 0 {
            units.push(ReaderUnit::GrammarChip {
                chip: ReaderGrammarChip {
                    sentence_index: index,
                    count: index_u32(count),
                    label: format!("{GRAMMAR_LABEL} {count}"),
                    accessibility_label: format!("{PANEL_TITLE}：{count} 个语法点"),
                },
            });
        }
        ReaderSentence { index, units }
    }

    fn push_gap(&self, units: &mut Vec<ReaderUnit>, start: u32, end: u32) {
        let raw = self.text_index.slice(&self.analysis.text, start, end);
        let text: String = raw.chars().filter(|&c| c != '\r' && c != '\n').collect();
        if !text.is_empty() {
            units.push(ReaderUnit::Gap { text, no_break_before: false });
        }
    }

    fn token(
        &self,
        sentence_index: u32,
        sentence: &Sentence,
        token: &AnalyzedToken,
        marks: &[GrammarMark],
        compound_key: Option<String>,
        split_part: bool,
    ) -> ReaderToken {
        let segments: Vec<RubySegment> = if token.ruby.is_empty() {
            vec![RubySegment { t: token.text.clone(), r: None }]
        } else {
            token.ruby.clone()
        };
        let chunk_marks: Vec<GrammarMark> =
            marks.iter().copied().filter(|m| m.start < token.end && token.start < m.end).collect();
        let pieces: Vec<MarkedPiece> = if chunk_marks.is_empty() {
            vec![MarkedPiece { segments: segments.clone(), mark: None }]
        } else {
            split_by_marks(&segments, token.start, &chunk_marks)
        };
        let show_furigana = self.options.show_furigana;
        let pieces = pieces
            .into_iter()
            .map(|p| ReaderPiece {
                segments: p
                    .segments
                    .into_iter()
                    .map(|s| if show_furigana { s } else { RubySegment { t: s.t, r: None } })
                    .collect(),
                underline: p.mark.and_then(|m| chunk_marks.get(m)).and_then(|m| underline(sentence, m)),
            })
            .collect();

        let tap = if token.clickable {
            TokenTap::Word
        } else if !chunk_marks.is_empty() {
            TokenTap::Grammar
        } else {
            TokenTap::Inert
        };
        let accessibility_label = match tap {
            TokenTap::Word => match token.lemma.as_deref() {
                Some(lemma) if lemma != token.text => format!("{}（{lemma}）", token.text),
                _ => token.text.clone(),
            },
            TokenTap::Grammar => {
                let patterns: Vec<&str> = chunk_marks
                    .iter()
                    .filter_map(|m| sentence.grammar.get(m.hit).map(|h| h.pattern.as_str()))
                    .collect();
                format!("{GRAMMAR_LABEL}：{}", patterns.join("、"))
            }
            TokenTap::Inert => segments.iter().map(|s| s.t.as_str()).collect(),
        };
        // Only clickable chunks react to a long press (Expo: non-clickable chunks are plain views
        // or grammar buttons without `onLongPress`).
        let compound_key = compound_key.filter(|_| token.clickable);
        let accessibility_hint = (compound_key.is_some() && !split_part).then(|| SPLIT_HINT.to_owned());

        ReaderToken {
            key: token_key(token),
            sentence_index,
            text: token.text.clone(),
            pieces,
            look: token_look(token, self.options.my_level),
            clickable: token.clickable,
            tap,
            compound_key,
            split_part,
            level: token.level,
            level_estimated: token.level_estimated,
            status: token.status,
            word_id: token.word_id,
            accessibility_label,
            accessibility_hint,
            no_break_before: false,
        }
    }
}

/// Characters that must not start a line (JIS X 4051 line-start prohibited: closing brackets,
/// punctuation, middle dots, prolonged sound mark, iteration marks, small kana).
pub fn is_line_start_prohibited(c: char) -> bool {
    matches!(
        c,
        '）' | '〕' | '］' | '｝' | '〉' | '》' | '」' | '』' | '】' | '〙' | '〗' | '〟' | '’' | '”' | '｠' | '»'
            | ')' | ']' | '}'
            | '、' | '。' | '，' | '．' | ',' | '.' | '・' | '：' | '；' | ':' | ';'
            | '？' | '！' | '?' | '!' | '‼' | '⁇' | '⁈' | '⁉'
            | 'ー' | 'ゝ' | 'ゞ' | '々' | '〻'
            | 'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ' | 'っ' | 'ゃ' | 'ゅ' | 'ょ' | 'ゎ' | 'ゕ' | 'ゖ'
            | 'ァ' | 'ィ' | 'ゥ' | 'ェ' | 'ォ' | 'ッ' | 'ャ' | 'ュ' | 'ョ' | 'ヮ' | 'ヵ' | 'ヶ'
            | 'ㇰ'..='ㇿ'
            | '゛' | '゜' | '‐' | '–' | '〜' | '～' | '…' | '‥'
    )
}

/// Characters that must not end a line (opening brackets and quotes).
pub fn is_line_end_prohibited(c: char) -> bool {
    matches!(
        c,
        '（' | '〔' | '［' | '｛' | '〈' | '《' | '「' | '『' | '【' | '〘' | '〖' | '〝' | '‘' | '“' | '｟' | '«'
            | '(' | '[' | '{'
    )
}

/// Display text of a text unit (`None` for a chip).
fn unit_text(unit: &ReaderUnit) -> Option<&str> {
    match unit {
        ReaderUnit::Gap { text, .. } => Some(text),
        ReaderUnit::Token { token } => Some(&token.text),
        ReaderUnit::GrammarChip { .. } => None,
    }
}

/// Sets `no_break_before` on the text units of one paragraph: a unit may not start a line when
/// its first character is line-start prohibited, or when the previous text unit ends with a
/// line-end prohibited character. Works across sentences; chips are skipped (never flagged).
pub(crate) fn apply_kinsoku(sentences: &mut [ReaderSentence]) {
    let mut prev_last: Option<char> = None;
    for unit in sentences.iter_mut().flat_map(|s| s.units.iter_mut()) {
        let Some(text) = unit_text(unit) else { continue };
        let (Some(first), Some(last)) = (text.chars().next(), text.chars().last()) else { continue };
        let flag = prev_last.is_some() && (is_line_start_prohibited(first) || prev_last.is_some_and(is_line_end_prohibited));
        prev_last = Some(last);
        match unit {
            ReaderUnit::Gap { no_break_before, .. } => *no_break_before = flag,
            ReaderUnit::Token { token } => token.no_break_before = flag,
            ReaderUnit::GrammarChip { .. } => {}
        }
    }
}

fn underline(sentence: &Sentence, mark: &GrammarMark) -> Option<ReaderUnderline> {
    let hit = sentence.grammar.get(mark.hit)?;
    Some(ReaderUnderline {
        grammar_id: hit.grammar_id,
        hit_index: index_u32(mark.hit),
        level: hit.level,
        dashed: hit.status == WordStatus::New,
    })
}
