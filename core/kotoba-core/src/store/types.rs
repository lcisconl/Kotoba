//! Inputs and outputs of the store (port of the Expo client's `src/db/types.ts`).

use crate::model::{
    Card, CardType, Example, GrammarExample, GrammarPoint, JlptLevel, PosCategory, ReviewRating,
    SyncResponse, SyncReview, UserGrammar, Word, WordSort, WordStatus,
};

/// What a card belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum CardSubject {
    Word,
    Grammar,
}

impl CardSubject {
    /// Value stored in `review_history.subject`.
    pub fn as_str(self) -> &'static str {
        match self {
            CardSubject::Word => "word",
            CardSubject::Grammar => "grammar",
        }
    }
}

/// A review log waiting to be pushed by `/sync` (exactly the `SyncRequest.reviews` item).
pub type PendingReview = SyncReview;

/// Local review history (this device only), used for daily new-card limits and local stats.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ReviewHistoryEntry {
    pub client_id: String,
    pub card_id: i64,
    /// `None` for grammar cards. Decides the subject: no word id = grammar card.
    pub word_id: Option<i64>,
    /// Set for grammar cards.
    pub user_grammar_id: Option<i64>,
    pub card_type: CardType,
    pub rating: ReviewRating,
    /// Unix ms.
    pub reviewed_at_ms: i64,
    /// The card was in state New before this review.
    pub was_new: bool,
    pub duration_ms: Option<i32>,
}

impl ReviewHistoryEntry {
    /// Word or grammar card (the Expo rule: no word id = grammar).
    pub fn subject(&self) -> CardSubject {
        if self.word_id.is_none() { CardSubject::Grammar } else { CardSubject::Word }
    }
}

/// Filter of the offline word list (all optional, combined with AND).
#[derive(Debug, Clone, PartialEq, Eq, Default, uniffi::Record)]
pub struct LocalWordFilter {
    #[uniffi(default)]
    pub pos: Option<PosCategory>,
    /// `Beyond` also matches words without a level.
    #[uniffi(default)]
    pub level: Option<JlptLevel>,
    #[uniffi(default)]
    pub tag: Option<String>,
    #[uniffi(default)]
    pub status: Option<WordStatus>,
    /// Only words with an example from this source.
    #[uniffi(default)]
    pub source_id: Option<i64>,
    /// Substring match on lemma / reading (ASCII case-insensitive; `%` and `_` are literal).
    #[uniffi(default)]
    pub q: Option<String>,
    /// Default `Recent` (newest first).
    #[uniffi(default)]
    pub sort: Option<WordSort>,
    /// Default 50.
    #[uniffi(default)]
    pub limit: Option<u32>,
    /// Default 0.
    #[uniffi(default)]
    pub offset: Option<u32>,
}

/// Default page size of [`LocalWordFilter`].
pub const DEFAULT_WORD_PAGE: u32 = 50;

/// Filters for review cards (all optional; combined with AND). `pos`/`tag` only match word
/// cards, so setting either excludes grammar cards.
#[derive(Debug, Clone, PartialEq, Eq, Default, uniffi::Record)]
pub struct CardFilter {
    /// Only word cards or only grammar cards (default both).
    #[uniffi(default)]
    pub subject: Option<CardSubject>,
    #[uniffi(default)]
    pub pos: Option<PosCategory>,
    /// `Beyond` also matches words (or grammar points) without a level.
    #[uniffi(default)]
    pub level: Option<JlptLevel>,
    #[uniffi(default)]
    pub tag: Option<String>,
    /// Only cards whose word (or library grammar row) has an example from this source.
    #[uniffi(default)]
    pub source_id: Option<i64>,
    /// Card types to include (`None` or empty: all).
    #[uniffi(default)]
    pub types: Option<Vec<CardType>>,
    /// Word/grammar statuses whose cards are reviewed (default `[Learning]`; an empty list
    /// matches nothing).
    #[uniffi(default)]
    pub word_statuses: Option<Vec<WordStatus>>,
}

impl CardFilter {
    /// Which subjects this filter can include (`pos`/`tag` describe words only).
    pub fn subjects(&self) -> Vec<CardSubject> {
        let mut out = Vec::with_capacity(2);
        if self.subject != Some(CardSubject::Grammar) {
            out.push(CardSubject::Word);
        }
        if self.subject != Some(CardSubject::Word) && self.pos.is_none() && self.tag.is_none() {
            out.push(CardSubject::Grammar);
        }
        out
    }

    /// The same filter restricted to one subject.
    pub fn with_subject(&self, subject: CardSubject) -> CardFilter {
        CardFilter { subject: Some(subject), ..self.clone() }
    }
}

/// Which cards a [`CardQuery`] selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CardQueryKind {
    /// Cards already in learning/review/relearning (state 1-3) due at or before
    /// `due_before_ms`, earliest first (ties by id).
    Due { due_before_ms: i64 },
    /// Never-reviewed cards (state 0), in the order they were added (by id).
    New,
}

/// A card query: filter + kind + optional limit. Suspended cards never match.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CardQuery {
    pub filter: CardFilter,
    pub kind: CardQueryKind,
    /// Ignored by counts.
    #[uniffi(default)]
    pub limit: Option<u32>,
}

impl CardQuery {
    /// Due cards matching `filter`.
    pub fn due(filter: CardFilter, due_before_ms: i64, limit: Option<u32>) -> Self {
        CardQuery { filter, kind: CardQueryKind::Due { due_before_ms }, limit }
    }

    /// New cards matching `filter`.
    pub fn new_cards(filter: CardFilter, limit: Option<u32>) -> Self {
        CardQuery { filter, kind: CardQueryKind::New, limit }
    }
}

/// Everything one `/sync` round writes, applied in one transaction.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ApplySyncInput {
    /// `client_id`s the server stored; removed from the pending queue.
    pub accepted: Vec<String>,
    pub words: Vec<Word>,
    pub examples: Vec<Example>,
    pub cards: Vec<Card>,
    pub user_grammar: Vec<UserGrammar>,
    pub grammar_examples: Vec<GrammarExample>,
    pub grammar_points: Vec<GrammarPoint>,
    /// `true` = a full download (`since = null`): replace the cached words / examples / cards /
    /// grammar (cards with queued reviews are kept).
    pub full: bool,
    /// Key/values written to the sync state in the same transaction (e.g. `since`,
    /// `lastSyncAt`).
    pub state: Vec<(String, String)>,
}

impl ApplySyncInput {
    /// Builds the input from a server response (the settings are not stored here).
    pub fn from_response(response: SyncResponse, full: bool, state: Vec<(String, String)>) -> Self {
        ApplySyncInput {
            accepted: response.accepted,
            words: response.words,
            examples: response.examples,
            cards: response.cards,
            user_grammar: response.user_grammar,
            grammar_examples: response.grammar_examples,
            grammar_points: response.grammar_points,
            full,
            state,
        }
    }
}

/// Result of [`ApplySyncInput`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ApplySyncResult {
    /// Cards not overwritten because they still have local reviews waiting to be pushed.
    pub skipped_card_ids: Vec<i64>,
}

/// A graded card as stored by [`super::StoreConn::apply_local_review`].
#[derive(Debug, Clone, PartialEq)]
pub struct LocalReview {
    /// The rescheduled card.
    pub card: Card,
    /// The log queued for `/sync`.
    pub review: PendingReview,
    /// The local history row.
    pub history: ReviewHistoryEntry,
}

/// A tag with the number of words carrying it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TagCount {
    pub tag: String,
    pub count: i32,
}

/// Number of library words per status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, uniffi::Record)]
pub struct WordStatusCounts {
    pub learning: i32,
    pub known: i32,
    pub ignored: i32,
}

impl WordStatusCounts {
    /// All library words.
    pub fn total(&self) -> i32 {
        self.learning.saturating_add(self.known).saturating_add(self.ignored)
    }
}

/// A cached word with its examples (oldest first) and cards (by id).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LocalWordDetail {
    pub word: Word,
    pub examples: Vec<Example>,
    pub cards: Vec<Card>,
}

/// New cards first reviewed on this device in the current user day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, uniffi::Record)]
pub struct NewCardsToday {
    pub word: i32,
    pub grammar: i32,
}

impl NewCardsToday {
    pub fn total(&self) -> i32 {
        self.word.saturating_add(self.grammar)
    }

    pub fn get(&self, subject: CardSubject) -> i32 {
        match subject {
            CardSubject::Word => self.word,
            CardSubject::Grammar => self.grammar,
        }
    }
}
