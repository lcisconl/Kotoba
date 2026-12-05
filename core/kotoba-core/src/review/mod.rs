//! Review: the review tab's counts, the review session (queue, local FSRS grading, undo) and
//! the card-face view models the UIs render.
//!
//! Port of the Expo client's `src/db/index.ts` (`getReviewQueue` / `getReviewCounts`),
//! `src/sync/reviews.ts` (`submitReview` / `undoReview`), `features/review/useReviewSession.ts`
//! and the card faces (`CardFace.tsx`, `GrammarCardFace.tsx`, `grammar/spans.ts`).
//!
//! - Word cards of library words with status `learning` and grammar cards of library grammar
//!   with status `learning` are reviewed (override with `CardFilter::word_statuses`); suspended
//!   cards never.
//! - Word and grammar cards have separate daily new-card budgets (`dailyNewLimit`,
//!   `dailyNewGrammarLimit`), counted from new cards first reviewed on this device since local
//!   midnight in the device's time zone.
//! - Grading is offline: the card is rescheduled locally with FSRS-6, the review log (uuid
//!   `clientId`) is queued for `/sync` and appended to the local history in one transaction.

mod face;
mod session;

use std::collections::HashMap;

use chrono_tz::Tz;

pub use face::{
    CardFace, FaceSentence, GrammarFace, WordFace, card_face, grammar_text, pick_grammar_sentence, word_meaning_text,
};
pub use session::{
    Clock, RatingButton, RatingCounts, RemainingCounts, ReviewNotify, ReviewSession, ReviewSessionSnapshot,
    ReviewSessionStatus, SessionStats, UndoOutcome, UndoResult, rating_buttons,
};

use crate::error::CoreError;
use crate::model::{Card, Example, GrammarExample, GrammarPoint, UserGrammar, UserSettings, Word};
use crate::store::{CardFilter, CardQuery, CardSubject, Store, start_of_local_day};

/// Learning/relearning cards due within this window come back in the same session.
pub const LEARN_AHEAD_MS: i64 = 20 * 60_000;
/// One new card after every N due cards.
pub const NEW_EVERY: usize = 4;
/// Due cards loaded into one session.
pub const DUE_LIMIT: u32 = 500;
/// Meanings shown on a word card.
pub const CARD_MEANING_MAX: usize = 4;
/// Default `dailyNewGrammarLimit`.
pub const DEFAULT_DAILY_NEW_GRAMMAR_LIMIT: i32 = 5;

/// The user's daily new-card limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ReviewLimits {
    /// New word cards introduced per local day.
    pub daily_new_limit: i32,
    /// New grammar cards introduced per local day.
    pub daily_new_grammar_limit: i32,
}

impl From<&UserSettings> for ReviewLimits {
    fn from(s: &UserSettings) -> Self {
        ReviewLimits { daily_new_limit: s.daily_new_limit, daily_new_grammar_limit: s.daily_new_grammar_limit }
    }
}

/// Due / new card counts for a filter (Expo `getReviewCounts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, uniffi::Record)]
pub struct ReviewCounts {
    /// All matching due cards.
    pub due_count: i32,
    /// New cards still allowed today = Σ per subject min(available, limit − introduced today).
    pub new_count: i32,
    /// New cards (word + grammar) introduced today on this device.
    pub new_introduced_today: i32,
}

impl ReviewCounts {
    pub fn total(&self) -> i32 {
        self.due_count.saturating_add(self.new_count)
    }
}

/// Everything the review tab shows (Expo `app/(tabs)/review.tsx`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ReviewOverview {
    /// Counts for the chosen filter.
    pub counts: ReviewCounts,
    /// Counts without a filter ("clear filters" is offered when these are non-zero).
    pub all_counts: ReviewCounts,
    /// Reviews done on this device today.
    pub reviewed_today: i32,
    /// Whether any reviewable card exists at all (else the "add words first" hint).
    pub has_cards: bool,
    /// The limits used (`daily_new_limit + daily_new_grammar_limit` is the "x / y new" total).
    pub limits: ReviewLimits,
}

/// New-card budget left today per subject.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NewBudget {
    introduced: i32,
    word: i32,
    grammar: i32,
}

impl NewBudget {
    fn remaining(&self, subject: CardSubject) -> i32 {
        match subject {
            CardSubject::Word => self.word,
            CardSubject::Grammar => self.grammar,
        }
    }
}

async fn new_budget(store: &Store, now_ms: i64, tz: Tz, limits: ReviewLimits) -> Result<NewBudget, CoreError> {
    let today = store.new_cards_today(now_ms, tz).await?;
    Ok(NewBudget {
        introduced: today.total(),
        word: limits.daily_new_limit.saturating_sub(today.word).max(0),
        grammar: limits.daily_new_grammar_limit.saturating_sub(today.grammar).max(0),
    })
}

/// Due / new counts for `filter` at `now_ms` (Expo `getReviewCounts`, learn-ahead 0).
pub async fn review_counts(
    store: &Store,
    filter: &CardFilter,
    limits: ReviewLimits,
    now_ms: i64,
    tz: Tz,
) -> Result<ReviewCounts, CoreError> {
    let budget = new_budget(store, now_ms, tz, limits).await?;
    let due_count = store.count_cards(CardQuery::due(filter.clone(), now_ms, None)).await?;
    let mut new_count = 0i32;
    for subject in filter.subjects() {
        let available = store.count_cards(CardQuery::new_cards(filter.with_subject(subject), None)).await?;
        new_count = new_count.saturating_add(available.min(budget.remaining(subject)));
    }
    Ok(ReviewCounts { due_count, new_count, new_introduced_today: budget.introduced })
}

/// The review tab: filtered and unfiltered counts, reviews done today, whether cards exist.
pub async fn review_overview(
    store: &Store,
    filter: &CardFilter,
    limits: ReviewLimits,
    now_ms: i64,
    tz: Tz,
) -> Result<ReviewOverview, CoreError> {
    let counts = review_counts(store, filter, limits, now_ms, tz).await?;
    let all = CardFilter::default();
    let all_counts =
        if *filter == all { counts } else { review_counts(store, &all, limits, now_ms, tz).await? };
    let reviewed_today = store.count_history_since(start_of_local_day(now_ms, tz)).await?;
    let has_cards = all_counts.total() > 0
        || store.count_cards(CardQuery::due(all.clone(), i64::MAX, None)).await?
            + store.count_cards(CardQuery::new_cards(all, None)).await?
            > 0;
    Ok(ReviewOverview { counts, all_counts, reviewed_today, has_cards, limits })
}

/// A card with everything its face needs.
#[derive(Debug, Clone, PartialEq)]
pub enum ReviewItem {
    Word { card: Card, word: Word, examples: Vec<Example> },
    Grammar { card: Card, grammar: UserGrammar, point: GrammarPoint, examples: Vec<GrammarExample> },
}

impl ReviewItem {
    pub fn card(&self) -> &Card {
        match self {
            ReviewItem::Word { card, .. } | ReviewItem::Grammar { card, .. } => card,
        }
    }

    /// The same item with the card replaced (after grading).
    pub fn with_card(&self, next: Card) -> ReviewItem {
        let mut item = self.clone();
        match &mut item {
            ReviewItem::Word { card, .. } | ReviewItem::Grammar { card, .. } => *card = next,
        }
        item
    }
}

/// A session's cards (Expo `getReviewQueue`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReviewQueue {
    /// Cards in learning/review/relearning that are due, earliest first (at most `DUE_LIMIT`).
    pub due: Vec<ReviewItem>,
    /// New cards allowed today, word cards then grammar cards, each in the order added.
    pub new_cards: Vec<ReviewItem>,
    pub counts: ReviewCounts,
}

/// Loads the session queue for `filter`. Cards whose word / grammar row is missing locally are
/// skipped.
pub async fn load_queue(
    store: &Store,
    filter: &CardFilter,
    limits: ReviewLimits,
    now_ms: i64,
    tz: Tz,
) -> Result<ReviewQueue, CoreError> {
    let budget = new_budget(store, now_ms, tz, limits).await?;
    let due_query = CardQuery::due(filter.clone(), now_ms, None);
    let due_count = store.count_cards(due_query.clone()).await?;
    let due = store.query_cards(CardQuery { limit: Some(DUE_LIMIT), ..due_query }).await?;
    let mut fresh = Vec::new();
    let mut new_count = 0i32;
    for subject in filter.subjects() {
        let remaining = budget.remaining(subject);
        let sub = filter.with_subject(subject);
        let available = store.count_cards(CardQuery::new_cards(sub.clone(), None)).await?;
        new_count = new_count.saturating_add(available.min(remaining));
        if remaining > 0 {
            fresh.extend(store.query_cards(CardQuery::new_cards(sub, Some(remaining as u32))).await?);
        }
    }
    let counts = ReviewCounts { due_count, new_count, new_introduced_today: budget.introduced };
    let items = resolve_items(store, due.iter().chain(&fresh).cloned().collect()).await?;
    let n_due = due.len();
    let mut due_items = Vec::with_capacity(n_due);
    let mut new_items = Vec::with_capacity(fresh.len());
    for (i, item) in items.into_iter().enumerate() {
        if let Some(item) = item {
            if i < n_due { due_items.push(item) } else { new_items.push(item) }
        }
    }
    Ok(ReviewQueue { due: due_items, new_cards: new_items, counts })
}

/// Joins cards with their words / examples / grammar rows (`None` where a row is missing).
pub async fn resolve_items(store: &Store, cards: Vec<Card>) -> Result<Vec<Option<ReviewItem>>, CoreError> {
    let mut word_ids: Vec<i64> = cards.iter().filter_map(|c| c.word_id).collect();
    word_ids.sort_unstable();
    word_ids.dedup();
    let mut grammar_ids: Vec<i64> =
        cards.iter().filter(|c| c.word_id.is_none()).filter_map(|c| c.user_grammar_id).collect();
    grammar_ids.sort_unstable();
    grammar_ids.dedup();
    let words = store.get_words_by_ids(word_ids.clone()).await?;
    let mut examples = store.get_examples_for_words(word_ids).await?;
    let user_grammar = store.get_user_grammar_by_ids(grammar_ids.clone()).await?;
    let mut grammar_examples = store.get_grammar_examples_for(grammar_ids).await?;
    let mut point_ids: Vec<i64> = user_grammar.values().map(|g| g.grammar_id).collect();
    point_ids.sort_unstable();
    point_ids.dedup();
    let points: HashMap<i64, GrammarPoint> = store.get_grammar_points_by_ids(point_ids).await?;
    Ok(cards
        .into_iter()
        .map(|card| {
            if let Some(word_id) = card.word_id {
                let word = words.get(&word_id)?.clone();
                let examples = examples.get(&word_id).cloned().unwrap_or_default();
                return Some(ReviewItem::Word { card, word, examples });
            }
            let grammar = user_grammar.get(&card.user_grammar_id?)?.clone();
            let point = points.get(&grammar.grammar_id)?.clone();
            let examples = grammar_examples.get(&grammar.id).cloned().unwrap_or_default();
            Some(ReviewItem::Grammar { card, grammar, point, examples })
        })
        .collect::<Vec<_>>())
    .inspect(|_| {
        // Release the maps' memory early on large queues.
        examples.clear();
        grammar_examples.clear();
    })
}

/// Due cards with one new card mixed in after every [`NEW_EVERY`] due cards; leftover new
/// cards at the end (Expo `interleave`).
pub fn interleave<T>(due: Vec<T>, fresh: Vec<T>) -> Vec<T> {
    let mut out = Vec::with_capacity(due.len() + fresh.len());
    let mut fresh = fresh.into_iter();
    for (i, d) in due.into_iter().enumerate() {
        out.push(d);
        if (i + 1) % NEW_EVERY == 0
            && let Some(f) = fresh.next()
        {
            out.push(f);
        }
    }
    out.extend(fresh);
    out
}

#[cfg(test)]
mod tests;
