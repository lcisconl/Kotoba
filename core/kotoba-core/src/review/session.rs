//! A review session over the local database (Expo `useReviewSession` + `submitReview` /
//! `undoReview`): due cards with new cards mixed in, learning steps re-queued within the
//! session, local FSRS scheduling with the review log queued for `/sync`, and undo of the last
//! ratings while they are not synced.
//!
//! The UI holds the [`ReviewSession`] object, renders [`ReviewSessionSnapshot`]s and calls
//! [`ReviewSession::rate`] / [`ReviewSession::undo`]. Every method returns the new snapshot.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};

use chrono_tz::Tz;

use crate::error::CoreError;
use crate::model::time::now_ms;
use crate::model::{Card, CardState, ReviewRating, SyncReview};
use crate::srs::{self, SrsCard};
use crate::store::{CardFilter, LocalReview, ReviewHistoryEntry, Store};

use super::face::{CardFace, card_face};
use super::{LEARN_AHEAD_MS, ReviewCounts, ReviewItem, ReviewLimits, interleave, load_queue};

/// Called after each rating / undo (the facade refreshes the pending count and tells the UI
/// that review data changed). Must not block.
pub type ReviewNotify = Arc<dyn Fn() + Send + Sync>;
/// Source of "now" in Unix ms (tests use a fake clock).
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ReviewSessionStatus {
    /// A card is shown.
    Active,
    /// No cards left.
    Finished,
}

/// Number of ratings per button in this session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, uniffi::Record)]
pub struct RatingCounts {
    pub again: i32,
    pub hard: i32,
    pub good: i32,
    pub easy: i32,
}

impl RatingCounts {
    fn slot(&mut self, rating: ReviewRating) -> &mut i32 {
        match rating {
            ReviewRating::Again => &mut self.again,
            ReviewRating::Hard => &mut self.hard,
            ReviewRating::Good => &mut self.good,
            ReviewRating::Easy => &mut self.easy,
        }
    }
}

/// Session statistics (the summary screen).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct SessionStats {
    pub reviewed: i32,
    pub again: i32,
    /// New cards seen for the first time.
    pub new_learned: i32,
    pub ratings: RatingCounts,
    /// Unix ms.
    pub started_at: i64,
}

/// Cards left, by state (the current card included).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, uniffi::Record)]
pub struct RemainingCounts {
    pub fresh: i32,
    pub learning: i32,
    pub review: i32,
}

/// One rating button: the interval it would schedule.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RatingButton {
    pub rating: ReviewRating,
    pub interval_ms: i64,
    /// Compact Chinese interval, e.g. "10分钟", "3天".
    pub label: String,
}

/// What the review screen shows.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ReviewSessionSnapshot {
    pub status: ReviewSessionStatus,
    /// The card being reviewed.
    pub card: Option<Card>,
    pub face: Option<CardFace>,
    /// Again / Hard / Good / Easy with their intervals (empty when finished).
    pub buttons: Vec<RatingButton>,
    pub remaining: RemainingCounts,
    /// Cards in the queue when the session started.
    pub total: i32,
    pub stats: SessionStats,
    /// Learning cards that are due later than the learn-ahead window (come back later today).
    pub later_due: i32,
    pub can_undo: bool,
    /// Due / new counts when the session was loaded.
    pub counts: ReviewCounts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UndoOutcome {
    /// The last rating was reverted; its card is shown again.
    Ok,
    /// The last rating was already pushed to the server and cannot be undone.
    Synced,
    /// Nothing to undo.
    Nothing,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct UndoResult {
    pub outcome: UndoOutcome,
    pub snapshot: ReviewSessionSnapshot,
}

#[derive(Debug, Clone)]
struct Done {
    /// The item as it was shown (card before the rating).
    item: ReviewItem,
    client_id: String,
    rating: ReviewRating,
    /// Counted in `later_due`.
    later: bool,
}

struct State {
    main: VecDeque<ReviewItem>,
    learning: Vec<ReviewItem>,
    current: Option<ReviewItem>,
    /// When the current card was shown (for `duration_ms`).
    shown_at: i64,
    done: Vec<Done>,
    stats: SessionStats,
    total: i32,
    later_due: i32,
    counts: ReviewCounts,
}

impl State {
    /// Shows the next card: a learning card that is due, else the next queued card, else the
    /// earliest learning card (even if not due yet).
    fn advance(&mut self, now: i64) {
        self.learning.sort_by_key(|i| i.card().due_at);
        let pick = if self.learning.first().is_some_and(|i| i.card().due_at <= now) {
            Some(self.learning.remove(0))
        } else if let Some(next) = self.main.pop_front() {
            Some(next)
        } else if !self.learning.is_empty() {
            Some(self.learning.remove(0))
        } else {
            None
        };
        self.current = pick;
        self.shown_at = now;
    }

    fn remaining(&self) -> RemainingCounts {
        let mut r = RemainingCounts::default();
        for item in self.current.iter().chain(&self.main).chain(&self.learning) {
            match item.card().state {
                CardState::New => r.fresh += 1,
                CardState::Review => r.review += 1,
                CardState::Learning | CardState::Relearning => r.learning += 1,
            }
        }
        r
    }

    fn snapshot(&self, now: i64) -> ReviewSessionSnapshot {
        let card = self.current.as_ref().map(|i| i.card().clone());
        let buttons = card.as_ref().map(|c| rating_buttons(c, now)).unwrap_or_default();
        ReviewSessionSnapshot {
            status: if self.current.is_some() { ReviewSessionStatus::Active } else { ReviewSessionStatus::Finished },
            face: self.current.as_ref().map(card_face),
            card,
            buttons,
            remaining: self.remaining(),
            total: self.total,
            stats: self.stats,
            later_due: self.later_due,
            can_undo: !self.done.is_empty(),
            counts: self.counts,
        }
    }
}

/// Grading never runs before the card's last review (clock skew would make FSRS fail).
fn grade_time(card: &Card, now: i64) -> i64 {
    card.last_review_at.map_or(now, |last| now.max(last))
}

/// The four rating buttons of `card` at `now` (empty if FSRS rejects the card state).
pub fn rating_buttons(card: &Card, now: i64) -> Vec<RatingButton> {
    let at = grade_time(card, now);
    match srs::preview(&SrsCard::from_card(card), at) {
        Ok(p) => p
            .all()
            .into_iter()
            .map(|x| RatingButton { rating: x.rating, interval_ms: x.interval_ms, label: x.label.clone() })
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// A running review session. Created by the core facade.
#[derive(uniffi::Object)]
pub struct ReviewSession {
    store: Store,
    notify: Option<ReviewNotify>,
    clock: Clock,
    /// Serializes `rate` / `undo` (each spans a database write).
    op: tokio::sync::Mutex<()>,
    state: Mutex<State>,
}

impl std::fmt::Debug for ReviewSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReviewSession").finish_non_exhaustive()
    }
}

impl ReviewSession {
    /// Loads the queue for `filter` and shows the first card.
    pub async fn start(
        store: Store,
        filter: &CardFilter,
        limits: ReviewLimits,
        tz: Tz,
        notify: Option<ReviewNotify>,
    ) -> Result<Arc<Self>, CoreError> {
        Self::start_with_clock(store, filter, limits, tz, notify, Arc::new(now_ms)).await
    }

    /// [`ReviewSession::start`] with a custom clock.
    pub async fn start_with_clock(
        store: Store,
        filter: &CardFilter,
        limits: ReviewLimits,
        tz: Tz,
        notify: Option<ReviewNotify>,
        clock: Clock,
    ) -> Result<Arc<Self>, CoreError> {
        let now = clock();
        let queue = load_queue(&store, filter, limits, now, tz).await?;
        let main: VecDeque<ReviewItem> = interleave(queue.due, queue.new_cards).into();
        let mut state = State {
            total: main.len() as i32,
            main,
            learning: Vec::new(),
            current: None,
            shown_at: now,
            done: Vec::new(),
            stats: SessionStats { reviewed: 0, again: 0, new_learned: 0, ratings: RatingCounts::default(), started_at: now },
            later_due: 0,
            counts: queue.counts,
        };
        state.advance(now);
        Ok(Arc::new(ReviewSession { store, notify, clock, op: tokio::sync::Mutex::new(()), state: Mutex::new(state) }))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn notify(&self) {
        if let Some(n) = &self.notify {
            n();
        }
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl ReviewSession {
    /// The current state (rating intervals computed for now).
    pub fn snapshot(&self) -> ReviewSessionSnapshot {
        self.lock().snapshot((self.clock)())
    }

    /// Grades the shown card. `card_id` must be the shown card's id; a stale call (double tap)
    /// changes nothing and returns the current snapshot.
    pub async fn rate(&self, card_id: i64, rating: ReviewRating) -> Result<ReviewSessionSnapshot, CoreError> {
        let _op = self.op.lock().await;
        let now = (self.clock)();
        let (item, shown_at) = {
            let st = self.lock();
            match &st.current {
                Some(item) if item.card().id == card_id => (item.clone(), st.shown_at),
                _ => return Ok(st.snapshot(now)),
            }
        };
        let prev = item.card().clone();
        let at = grade_time(&prev, now);
        let next = srs::review(&SrsCard::from_card(&prev), rating, at)?.card.to_card(&prev, at);
        let client_id = uuid::Uuid::new_v4().to_string();
        let duration_ms = Some(now.saturating_sub(shown_at).clamp(0, i32::MAX as i64) as i32);
        self.store
            .apply_local_review(LocalReview {
                card: next.clone(),
                review: SyncReview { client_id: client_id.clone(), card_id, rating, reviewed_at: at, duration_ms },
                history: ReviewHistoryEntry {
                    client_id: client_id.clone(),
                    card_id,
                    word_id: prev.word_id,
                    user_grammar_id: prev.user_grammar_id,
                    card_type: prev.card_type,
                    rating,
                    reviewed_at_ms: at,
                    was_new: prev.state == CardState::New,
                    duration_ms,
                },
            })
            .await?;

        let snapshot = {
            let mut st = self.lock();
            let in_learning = matches!(next.state, CardState::Learning | CardState::Relearning);
            let requeued = in_learning && next.due_at - now <= LEARN_AHEAD_MS;
            let later = in_learning && !requeued;
            if later {
                st.later_due += 1;
            }
            st.stats.reviewed += 1;
            if rating == ReviewRating::Again {
                st.stats.again += 1;
            }
            if prev.state == CardState::New {
                st.stats.new_learned += 1;
            }
            *st.stats.ratings.slot(rating) += 1;
            if requeued {
                st.learning.push(item.with_card(next));
            }
            st.done.push(Done { item, client_id, rating, later });
            st.advance(now);
            st.snapshot(now)
        };
        self.notify();
        Ok(snapshot)
    }

    /// Reverts the last rating if it has not been synced yet and shows that card again.
    pub async fn undo(&self) -> Result<UndoResult, CoreError> {
        let _op = self.op.lock().await;
        let now = (self.clock)();
        let Some(last) = self.lock().done.last().cloned() else {
            return Ok(UndoResult { outcome: UndoOutcome::Nothing, snapshot: self.lock().snapshot(now) });
        };
        let undone = self.store.undo_local_review(last.client_id.clone(), last.item.card().clone()).await?;
        if !undone {
            return Ok(UndoResult { outcome: UndoOutcome::Synced, snapshot: self.lock().snapshot(now) });
        }
        let snapshot = {
            let mut st = self.lock();
            st.done.pop();
            let s = &mut st.stats;
            s.reviewed = (s.reviewed - 1).max(0);
            if last.rating == ReviewRating::Again {
                s.again = (s.again - 1).max(0);
            }
            if last.item.card().state == CardState::New {
                s.new_learned = (s.new_learned - 1).max(0);
            }
            let slot = s.ratings.slot(last.rating);
            *slot = (*slot - 1).max(0);
            if last.later {
                st.later_due = (st.later_due - 1).max(0);
            }
            let card_id = last.item.card().id;
            st.learning.retain(|i| i.card().id != card_id);
            if let Some(cur) = st.current.take()
                && cur.card().id != card_id
            {
                st.main.push_front(cur);
            }
            st.current = Some(last.item);
            st.shown_at = now;
            st.snapshot(now)
        };
        self.notify();
        Ok(UndoResult { outcome: UndoOutcome::Ok, snapshot })
    }
}
