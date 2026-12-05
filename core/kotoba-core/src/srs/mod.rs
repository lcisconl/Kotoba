//! Exact port of ts-fsrs 6.0.1 FSRS-6 (options in docs/api.md); verified by golden fixtures.
//!
//! The server (`Kotoba.Srs`) is authoritative and replays every card's review log; the client
//! schedules locally with the same algorithm so offline grading shows the same intervals. The
//! scheduler is configured exactly like the Expo client (`src/fsrs/index.ts`):
//!
//! ```text
//! DefaultScheduler({ version: 'FSRS-6', enableFuzz: false, enableShortTerm: true,
//!   learningSteps: ['1m', '10m'], relearningSteps: ['10m'], desiredRetention: 0.9,
//!   maximumInterval: 36500 })   // default FSRS-6 weights
//! ```
//!
//! `tests/srs_golden.rs` replays all 17,919 ts-fsrs golden reviews and requires every field to
//! be bit-identical.
//!
//! The free functions below use that default configuration; [`Fsrs6Scheduler`] allows custom
//! options. All instants are Unix milliseconds.

mod card;
mod format;
mod fsrs6;
mod js;

use std::sync::LazyLock;

pub use card::{
    SrsCard, SrsPreview, SrsRatingPreview, SrsReplayLog, SrsReviewLog, SrsReviewOutcome,
};
pub use format::format_interval_zh;
pub use fsrs6::{DEFAULT_WEIGHTS, Fsrs6Options, Fsrs6Scheduler, MODEL_NAME};

use crate::error::CoreError;
use crate::model::{Card, CardState, ReviewRating};

/// The four ratings in button order (重来 / 困难 / 良好 / 简单).
pub const RATINGS: [ReviewRating; 4] = [
    ReviewRating::Again,
    ReviewRating::Hard,
    ReviewRating::Good,
    ReviewRating::Easy,
];

static DEFAULT_SCHEDULER: LazyLock<Fsrs6Scheduler> = LazyLock::new(Fsrs6Scheduler::default);

/// The shared scheduler with the docs/api.md configuration.
pub fn scheduler() -> &'static Fsrs6Scheduler {
    &DEFAULT_SCHEDULER
}

/// A new, never reviewed card due at `now_ms`.
pub fn new_card(now_ms: i64) -> SrsCard {
    scheduler().new_card(now_ms)
}

/// Grades `card` at `now_ms`; returns the new scheduling state and the review log.
///
/// Errors ([`CoreError::InvalidInput`]) exactly where ts-fsrs throws: `now_ms` on an earlier UTC
/// day than the card's last review, or an impossible memory state on a reviewed card. Callers
/// grading with an unreliable clock can clamp `now_ms` to `last_review_at` first (as
/// [`replay`] does).
pub fn review(
    card: &SrsCard,
    rating: ReviewRating,
    now_ms: i64,
) -> Result<SrsReviewOutcome, CoreError> {
    scheduler().review(card, rating, now_ms)
}

/// Outcome of each rating at `now_ms`, with the interval and its Chinese button label
/// (Expo `previewCard`).
pub fn preview(card: &SrsCard, now_ms: i64) -> Result<SrsPreview, CoreError> {
    let [again, hard, good, easy] = scheduler().preview(card, now_ms)?;
    let item = |rating: ReviewRating, outcome: SrsReviewOutcome| {
        let interval_ms = outcome.card.due_at.saturating_sub(now_ms);
        SrsRatingPreview {
            rating,
            card: outcome.card,
            interval_ms,
            label: format_interval_zh(interval_ms),
        }
    };
    Ok(SrsPreview {
        again: item(ReviewRating::Again, again),
        hard: item(ReviewRating::Hard, hard),
        good: item(ReviewRating::Good, good),
        easy: item(ReviewRating::Easy, easy),
    })
}

/// Rebuilds a card's state from its review history (see [`Fsrs6Scheduler::replay`]).
pub fn replay(created_at_ms: i64, logs: &[SrsReplayLog]) -> Result<SrsCard, CoreError> {
    scheduler().replay(created_at_ms, logs)
}

/// Probability of recall at `now_ms` (0..1); 0 for new cards (Expo `retrievability`).
pub fn retrievability(card: &SrsCard, now_ms: i64) -> f64 {
    if card.state == CardState::New || card.last_review_at.is_none() {
        return 0.0;
    }
    scheduler().retrievability(card, now_ms)
}

/// True for a card that was never reviewed (Expo `isNewCard`).
pub fn is_new_card(card: &Card) -> bool {
    card.state == CardState::New
}

/// True when the card is due at `now_ms`: new cards are always due, suspended or deleted cards
/// never (Expo `isDue`).
pub fn is_due(card: &Card, now_ms: i64) -> bool {
    if card.suspended || card.deleted_at.is_some() {
        return false;
    }
    card.state == CardState::New || card.due_at <= now_ms
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CardType, ScheduleStatus};

    const T0: i64 = 1_796_428_800_000; // 2026-12-05T00:00:00Z

    fn api_card() -> Card {
        Card {
            id: 7,
            card_type: CardType::Recognition,
            word_id: Some(3),
            user_grammar_id: None,
            due_at: T0,
            last_review_at: None,
            stability: 0.0,
            difficulty: 0.0,
            state: CardState::New,
            schedule_status: ScheduleStatus::New,
            learning_step: 0,
            scheduled_days: 0,
            reps: 0,
            lapses: 0,
            suspended: false,
            updated_at: T0 - 5,
            deleted_at: None,
        }
    }

    #[test]
    fn preview_labels_match_the_expo_buttons() {
        let p = preview(&new_card(T0), T0).unwrap();
        let labels: Vec<&str> = p.all().iter().map(|x| x.label.as_str()).collect();
        assert_eq!(labels, ["1分钟", "6分钟", "10分钟", "8天"]);
        assert_eq!(p.get(ReviewRating::Good).interval_ms, 600_000);
        for (r, item) in RATINGS.iter().zip(p.all()) {
            assert_eq!(item.rating, *r);
            assert_eq!(item.card, review(&new_card(T0), *r, T0).unwrap().card);
        }
    }

    #[test]
    fn card_round_trip_keeps_identity_fields() {
        let base = api_card();
        let srs = SrsCard::from_card(&base);
        let next = review(&srs, ReviewRating::Good, T0 + 1000).unwrap().card;
        let card = next.to_card(&base, T0 + 2000);
        assert_eq!(card.id, 7);
        assert_eq!(card.word_id, Some(3));
        assert_eq!(card.updated_at, T0 + 2000);
        assert_eq!(card.last_review_at, Some(T0 + 1000));
        assert_eq!(SrsCard::from_card(&card), next);
    }

    #[test]
    fn srs_card_json_is_camel_case_iso() {
        let v = serde_json::to_value(new_card(T0)).unwrap();
        assert_eq!(v["dueAt"], "2026-12-05T00:00:00.000Z");
        assert_eq!(v["lastReviewAt"], serde_json::Value::Null);
        assert_eq!(v["scheduleStatus"], "new");
        assert_eq!(v["state"], 0);
        let back: SrsCard = serde_json::from_value(v).unwrap();
        assert_eq!(back, new_card(T0));
    }

    #[test]
    fn replay_clamps_clock_skew() {
        let logs = [
            SrsReplayLog {
                rating: ReviewRating::Good,
                reviewed_at: T0,
            },
            SrsReplayLog {
                rating: ReviewRating::Good,
                reviewed_at: T0 - 86_400_000,
            },
        ];
        let card = replay(T0, &logs).unwrap();
        assert_eq!(card.reps, 2);
        assert_eq!(card.last_review_at, Some(T0));
    }

    #[test]
    fn due_rules() {
        let mut c = api_card();
        assert!(is_due(&c, T0 - 1_000_000));
        assert!(is_new_card(&c));
        c.state = CardState::Review;
        assert!(!is_due(&c, T0 - 1));
        assert!(is_due(&c, T0));
        c.suspended = true;
        assert!(!is_due(&c, T0));
        c.suspended = false;
        c.deleted_at = Some(T0);
        assert!(!is_due(&c, T0));
    }

    #[test]
    fn retrievability_is_zero_for_new_cards() {
        assert_eq!(retrievability(&new_card(T0), T0 + 86_400_000), 0.0);
    }
}
