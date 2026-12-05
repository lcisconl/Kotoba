//! Scheduling records: the FSRS state of a card, review logs, previews.

use serde::{Deserialize, Serialize};

use crate::model::time::{ms, ms_opt};
use crate::model::{Card, CardState, ReviewRating, ScheduleStatus};

/// The FSRS scheduling fields of a card, exactly the scheduling part of the API `Card` DTO
/// (ts-fsrs 6.0.1 card shape). JSON is camelCase with ISO-8601 timestamps, like the DTO.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SrsCard {
    /// Next due time (Unix ms).
    #[serde(with = "ms")]
    pub due_at: i64,
    /// Time of the last review (Unix ms); `None` for a new card.
    #[serde(default, with = "ms_opt")]
    pub last_review_at: Option<i64>,
    pub stability: f64,
    pub difficulty: f64,
    pub state: CardState,
    pub schedule_status: ScheduleStatus,
    /// Index into the (re)learning steps.
    pub learning_step: i32,
    /// Whole days between the last review and the due time (0 while in a step).
    pub scheduled_days: i32,
    pub reps: i32,
    pub lapses: i32,
}

impl SrsCard {
    /// The scheduling fields of an API card.
    pub fn from_card(card: &Card) -> Self {
        Self {
            due_at: card.due_at,
            last_review_at: card.last_review_at,
            stability: card.stability,
            difficulty: card.difficulty,
            state: card.state,
            schedule_status: card.schedule_status,
            learning_step: card.learning_step,
            scheduled_days: card.scheduled_days,
            reps: card.reps,
            lapses: card.lapses,
        }
    }

    /// `base` with these scheduling fields and `updated_at = updated_at_ms` (the Expo client's
    /// `fromFsrsCard`: identity fields, `suspended` and `deletedAt` come from `base`).
    pub fn to_card(&self, base: &Card, updated_at_ms: i64) -> Card {
        let mut card = base.clone();
        self.apply_to(&mut card);
        card.updated_at = updated_at_ms;
        card
    }

    /// Writes these scheduling fields into `card` (leaves `updated_at` alone).
    pub fn apply_to(&self, card: &mut Card) {
        card.due_at = self.due_at;
        card.last_review_at = self.last_review_at;
        card.stability = self.stability;
        card.difficulty = self.difficulty;
        card.state = self.state;
        card.schedule_status = self.schedule_status;
        card.learning_step = self.learning_step;
        card.scheduled_days = self.scheduled_days;
        card.reps = self.reps;
        card.lapses = self.lapses;
    }

    /// True for a card that was never reviewed (`state == New`).
    pub fn is_new(&self) -> bool {
        self.state == CardState::New
    }
}

impl From<&Card> for SrsCard {
    fn from(card: &Card) -> Self {
        Self::from_card(card)
    }
}

/// ts-fsrs review log: the rating plus the card's scheduling state *before* the review.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SrsReviewLog {
    pub rating: ReviewRating,
    /// Review time (Unix ms, as used for scheduling).
    #[serde(with = "ms")]
    pub reviewed_at: i64,
    pub state: CardState,
    pub scheduled_days: i32,
    pub learning_step: i32,
    pub stability: f64,
    pub difficulty: f64,
    #[serde(with = "ms")]
    pub due_at: i64,
}

/// Result of grading a card.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct SrsReviewOutcome {
    /// The card's new scheduling state.
    pub card: SrsCard,
    pub log: SrsReviewLog,
}

/// Outcome of one rating, for the label under a rating button.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SrsRatingPreview {
    pub rating: ReviewRating,
    /// The card after this rating.
    pub card: SrsCard,
    /// Milliseconds from `now` until the next due time.
    pub interval_ms: i64,
    /// Compact Chinese label, e.g. "10分钟", "3天" ([`super::format_interval_zh`]).
    pub label: String,
}

/// Outcomes of all four ratings (重来 / 困难 / 良好 / 简单).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SrsPreview {
    pub again: SrsRatingPreview,
    pub hard: SrsRatingPreview,
    pub good: SrsRatingPreview,
    pub easy: SrsRatingPreview,
}

impl SrsPreview {
    /// The preview of one rating.
    pub fn get(&self, rating: ReviewRating) -> &SrsRatingPreview {
        match rating {
            ReviewRating::Again => &self.again,
            ReviewRating::Hard => &self.hard,
            ReviewRating::Good => &self.good,
            ReviewRating::Easy => &self.easy,
        }
    }

    /// The four previews in rating order (Again, Hard, Good, Easy).
    pub fn all(&self) -> [&SrsRatingPreview; 4] {
        [&self.again, &self.hard, &self.good, &self.easy]
    }
}

/// One entry of a card's review history, for [`super::replay`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct SrsReplayLog {
    pub rating: ReviewRating,
    /// Unix ms.
    #[serde(with = "ms")]
    pub reviewed_at: i64,
}
