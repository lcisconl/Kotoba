//! Contract enumerations (docs/api.md) with their exact wire spellings.
//!
//! Every enum gets `as_str()` / `from_wire()` (also used for query strings and SQLite text
//! columns) and `ALL` in declaration order. Enums the server may extend later carry an
//! `Unknown` variant (`#[serde(other)]`) so a new value does not fail a whole response.

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

/// Declares a string-valued contract enum.
macro_rules! wire_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $( $(#[$vmeta:meta])* $variant:ident = $wire:literal ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord,
            Serialize, Deserialize, uniffi::Enum
        )]
        pub enum $name {
            $( $(#[$vmeta])* #[serde(rename = $wire)] $variant ),+
        }

        impl $name {
            /// All values in declaration order.
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// The wire spelling.
            pub fn as_str(self) -> &'static str {
                match self { $($name::$variant => $wire),+ }
            }

            /// Parses the wire spelling (exact match).
            pub fn from_wire(s: &str) -> Option<Self> {
                match s { $($wire => Some($name::$variant),)+ _ => None }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

wire_enum! {
    /// Coarse part of speech.
    pub enum PosCategory {
        Noun = "noun",
        Verb = "verb",
        IAdj = "i_adj",
        NaAdj = "na_adj",
        Adverb = "adverb",
        Other = "other",
    }
}

wire_enum! {
    /// Verb conjugation class (`null` on the wire for non-verbs -> `Option<VerbClass>`).
    pub enum VerbClass {
        Godan = "godan",
        Ichidan = "ichidan",
        Suru = "suru",
        Kuru = "kuru",
    }
}

wire_enum! {
    /// JLPT level, ordered easiest -> hardest (`Ord` follows that order). `Beyond` = above N1 /
    /// not on any JLPT list.
    pub enum JlptLevel {
        N5 = "N5",
        N4 = "N4",
        N3 = "N3",
        N2 = "N2",
        N1 = "N1",
        Beyond = "beyond",
    }
}

impl JlptLevel {
    /// The five real JLPT levels (used by the /levels endpoints and mark-known).
    pub const LIST_LEVELS: [JlptLevel; 5] =
        [JlptLevel::N5, JlptLevel::N4, JlptLevel::N3, JlptLevel::N2, JlptLevel::N1];
}

wire_enum! {
    /// My status of a word or grammar point. `New` = not in my library.
    pub enum WordStatus {
        New = "new",
        Learning = "learning",
        Known = "known",
        Ignored = "ignored",
    }
}

wire_enum! {
    /// Flashcard type: three word card types and two grammar card types.
    pub enum CardType {
        Recognition = "recognition",
        Recall = "recall",
        Listening = "listening",
        /// Sentence with the pattern highlighted -> recall its meaning and use.
        GrammarUsage = "grammar_usage",
        /// Pattern blanked out of a sentence -> recall the form.
        GrammarCloze = "grammar_cloze",
    }
}

impl CardType {
    /// Word card types (the user's `defaultCardTypes` choose among these).
    pub const WORD: [CardType; 3] = [CardType::Recognition, CardType::Recall, CardType::Listening];
    /// Grammar card types.
    pub const GRAMMAR: [CardType; 2] = [CardType::GrammarUsage, CardType::GrammarCloze];

    /// True for `grammar_usage` / `grammar_cloze`.
    pub fn is_grammar(self) -> bool {
        matches!(self, CardType::GrammarUsage | CardType::GrammarCloze)
    }
}

wire_enum! {
    /// FSRS schedule status of a card (string mirror of [`CardState`]).
    pub enum ScheduleStatus {
        New = "new",
        Learning = "learning",
        Review = "review",
        Relearning = "relearning",
    }
}

wire_enum! {
    /// How a detected grammar point is shown in the reader.
    pub enum GrammarHitDisplay {
        /// Underlined (when the grammar toggle is on) and listed in the sentence panel.
        Highlight = "highlight",
        /// Very common or ambiguous: listed in the sentence panel only, never underlined.
        Panel = "panel",
    }
}

wire_enum! {
    /// Kind of an imported source.
    pub enum SourceType {
        Text = "text",
        Url = "url",
        Image = "image",
        Manual = "manual",
        /// A source type this client does not know yet.
        #[serde(other)]
        Unknown = "unknown",
    }
}

wire_enum! {
    /// Where a word's displayed meaning comes from.
    pub enum MeaningSource {
        Custom = "custom",
        Tomoshi = "tomoshi",
        Wiktionary = "wiktionary",
        Ai = "ai",
        None = "none",
        /// A meaning source this client does not know yet.
        #[serde(other)]
        Unknown = "unknown",
    }
}

wire_enum! {
    /// Who wrote an example translation.
    pub enum TranslationSource {
        Custom = "custom",
        Ai = "ai",
    }
}

wire_enum! {
    /// Account role.
    pub enum UserRole {
        User = "user",
        Admin = "admin",
    }
}

wire_enum! {
    /// OCR mode for `/analyze/image`.
    pub enum OcrMode {
        General = "general",
        Manga = "manga",
    }
}

wire_enum! {
    /// Background job type.
    pub enum JobType {
        Ocr = "ocr",
        AiGloss = "ai_gloss",
        Translate = "translate",
        /// A job type this client does not know yet.
        #[serde(other)]
        Unknown = "unknown",
    }
}

wire_enum! {
    /// Background job status.
    pub enum JobStatus {
        Queued = "queued",
        Running = "running",
        Done = "done",
        Failed = "failed",
    }
}

impl JobStatus {
    /// True while the client should keep polling (`queued` / `running`).
    pub fn is_pending(self) -> bool {
        matches!(self, JobStatus::Queued | JobStatus::Running)
    }
}

wire_enum! {
    /// Status of a local-LLM task (sentence explanation).
    pub enum AiStatus {
        Pending = "pending",
        Done = "done",
        Failed = "failed",
    }
}

wire_enum! {
    /// `/sources?sort=`.
    pub enum SourceSort {
        Recent = "recent",
        Difficulty = "difficulty",
    }
}

wire_enum! {
    /// `/words?sort=`.
    pub enum WordSort {
        Recent = "recent",
        Difficulty = "difficulty",
        Kana = "kana",
    }
}

wire_enum! {
    /// `/reviews/due?kind=`: restrict to word or grammar cards.
    pub enum CardKind {
        Word = "word",
        Grammar = "grammar",
    }
}

wire_enum! {
    /// `/levels/{level}/words?status=`.
    pub enum LevelWordsStatus {
        Unlearned = "unlearned",
        All = "all",
    }
}

wire_enum! {
    /// `/grammar?status=`. `Mine` = in my grammar library (learning, known or ignored).
    pub enum GrammarStatusFilter {
        Mine = "mine",
        New = "new",
        Learning = "learning",
        Known = "known",
        Ignored = "ignored",
        Unlearned = "unlearned",
        All = "all",
    }
}

// ---------------------------------------------------------------------------------------------
// Integer-valued enums
// ---------------------------------------------------------------------------------------------

/// FSRS card state in ts-fsrs numbering. JSON: `0 | 1 | 2 | 3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, uniffi::Enum)]
pub enum CardState {
    New,
    Learning,
    Review,
    Relearning,
}

impl CardState {
    /// ts-fsrs number (0..=3).
    pub fn as_i32(self) -> i32 {
        match self {
            CardState::New => 0,
            CardState::Learning => 1,
            CardState::Review => 2,
            CardState::Relearning => 3,
        }
    }

    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(CardState::New),
            1 => Some(CardState::Learning),
            2 => Some(CardState::Review),
            3 => Some(CardState::Relearning),
            _ => None,
        }
    }

    /// The matching `scheduleStatus` string value.
    pub fn schedule_status(self) -> ScheduleStatus {
        match self {
            CardState::New => ScheduleStatus::New,
            CardState::Learning => ScheduleStatus::Learning,
            CardState::Review => ScheduleStatus::Review,
            CardState::Relearning => ScheduleStatus::Relearning,
        }
    }
}

impl Serialize for CardState {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i32(self.as_i32())
    }
}

impl<'de> Deserialize<'de> for CardState {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = i32::deserialize(d)?;
        CardState::from_i32(v).ok_or_else(|| de::Error::custom(format!("invalid card state {v}")))
    }
}

/// Review grade. JSON: `1 | 2 | 3 | 4` (ts-fsrs Rating).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, uniffi::Enum)]
pub enum ReviewRating {
    Again,
    Hard,
    Good,
    Easy,
}

impl ReviewRating {
    /// ts-fsrs number (1..=4).
    pub fn as_i32(self) -> i32 {
        match self {
            ReviewRating::Again => 1,
            ReviewRating::Hard => 2,
            ReviewRating::Good => 3,
            ReviewRating::Easy => 4,
        }
    }

    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            1 => Some(ReviewRating::Again),
            2 => Some(ReviewRating::Hard),
            3 => Some(ReviewRating::Good),
            4 => Some(ReviewRating::Easy),
            _ => None,
        }
    }
}

impl Serialize for ReviewRating {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i32(self.as_i32())
    }
}

impl<'de> Deserialize<'de> for ReviewRating {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = i32::deserialize(d)?;
        ReviewRating::from_i32(v).ok_or_else(|| de::Error::custom(format!("invalid rating {v}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn wire_names() {
        assert_eq!(serde_json::to_value(PosCategory::IAdj).unwrap(), json!("i_adj"));
        assert_eq!(serde_json::to_value(JlptLevel::Beyond).unwrap(), json!("beyond"));
        assert_eq!(serde_json::from_value::<JlptLevel>(json!("N3")).unwrap(), JlptLevel::N3);
        assert_eq!(serde_json::from_value::<CardType>(json!("grammar_cloze")).unwrap(), CardType::GrammarCloze);
        assert!(serde_json::from_value::<JlptLevel>(json!("n3")).is_err());
        assert_eq!(JobType::from_wire("ai_gloss"), Some(JobType::AiGloss));
        assert_eq!(WordSort::Kana.to_string(), "kana");
        for l in JlptLevel::ALL {
            assert_eq!(JlptLevel::from_wire(l.as_str()), Some(*l));
        }
    }

    #[test]
    fn level_order_is_easiest_first() {
        assert!(JlptLevel::N5 < JlptLevel::N4);
        assert!(JlptLevel::N1 < JlptLevel::Beyond);
    }

    #[test]
    fn unknown_fallbacks() {
        assert_eq!(serde_json::from_value::<SourceType>(json!("epub")).unwrap(), SourceType::Unknown);
        assert_eq!(serde_json::from_value::<MeaningSource>(json!("llm2")).unwrap(), MeaningSource::Unknown);
        assert_eq!(serde_json::from_value::<JobType>(json!("export")).unwrap(), JobType::Unknown);
        assert!(serde_json::from_value::<CardType>(json!("speaking")).is_err());
    }

    #[test]
    fn integer_enums() {
        assert_eq!(serde_json::to_value(CardState::Relearning).unwrap(), json!(3));
        assert_eq!(serde_json::from_value::<CardState>(json!(2)).unwrap(), CardState::Review);
        assert!(serde_json::from_value::<CardState>(json!(4)).is_err());
        assert_eq!(serde_json::to_value(ReviewRating::Good).unwrap(), json!(3));
        assert_eq!(serde_json::from_value::<ReviewRating>(json!(1)).unwrap(), ReviewRating::Again);
        assert!(serde_json::from_value::<ReviewRating>(json!(0)).is_err());
        assert_eq!(CardState::Learning.schedule_status(), ScheduleStatus::Learning);
    }
}
