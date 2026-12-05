//! Review tab and review session (Expo `app/(tabs)/review.tsx`, `app/review/session.tsx`,
//! `features/review/filter.ts`, `useLocalReviewCounts`).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::events::CoreEvent;
use crate::model::{CardType, JlptLevel, PosCategory};
use crate::review::{ReviewLimits, ReviewNotify, ReviewOverview, ReviewSession, review_overview};
use crate::store::{CardFilter, CardSubject};

use super::{KotobaCore, spawn};

/// Preference key of the review scope (same as the Expo `REVIEW_FILTER_PREF`).
const REVIEW_FILTER_PREF: &str = "review.filter";

/// The review scope as stored (Expo `ReviewFilter` JSON).
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    subject: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pos: Option<PosCategory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    level: Option<JlptLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    types: Vec<CardType>,
}

impl From<&CardFilter> for StoredFilter {
    fn from(f: &CardFilter) -> Self {
        StoredFilter {
            subject: f.subject.map(|s| s.as_str().to_string()),
            pos: f.pos,
            level: f.level,
            tag: f.tag.clone().filter(|t| !t.is_empty()),
            source_id: f.source_id,
            types: f.types.clone().unwrap_or_default(),
        }
    }
}

impl From<StoredFilter> for CardFilter {
    fn from(s: StoredFilter) -> Self {
        CardFilter {
            subject: match s.subject.as_deref() {
                Some("word") => Some(CardSubject::Word),
                Some("grammar") => Some(CardSubject::Grammar),
                _ => None,
            },
            pos: s.pos,
            level: s.level,
            tag: s.tag,
            source_id: s.source_id,
            types: (!s.types.is_empty()).then_some(s.types),
            word_statuses: None,
        }
    }
}

/// Number of active filter conditions (Expo `filterCount`).
#[uniffi::export]
pub fn review_filter_count(filter: &CardFilter) -> u32 {
    [
        filter.subject.is_some(),
        filter.pos.is_some(),
        filter.level.is_some(),
        filter.tag.as_deref().is_some_and(|t| !t.is_empty()),
        filter.source_id.is_some(),
        filter.types.as_ref().is_some_and(|t| !t.is_empty()),
    ]
    .iter()
    .filter(|b| **b)
    .count() as u32
}

impl KotobaCore {
    fn limits(&self) -> ReviewLimits {
        ReviewLimits::from(&self.session.settings())
    }

    /// Called after each rating / undo: refresh the pending count and tell the UI.
    fn review_notify(&self) -> ReviewNotify {
        let sync = self.sync.clone();
        let hub = self.hub.clone();
        Arc::new(move || {
            let sync = sync.clone();
            let hub = hub.clone();
            spawn(async move {
                sync.refresh_pending_count().await;
                hub.emit(CoreEvent::ReviewDataChanged);
            });
        })
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl KotobaCore {
    /// The saved review scope (empty filter when never set).
    pub async fn review_filter(&self) -> Result<CardFilter, CoreError> {
        let raw = self.store.get_pref(REVIEW_FILTER_PREF.into()).await?;
        Ok(raw.and_then(|r| serde_json::from_str::<StoredFilter>(&r).ok()).unwrap_or_default().into())
    }

    /// Saves the review scope.
    pub async fn set_review_filter(&self, filter: CardFilter) -> Result<(), CoreError> {
        let json = serde_json::to_string(&StoredFilter::from(&filter))
            .map_err(|e| CoreError::Internal { reason: format!("filter json: {e}") })?;
        self.store.set_pref(REVIEW_FILTER_PREF.into(), Some(json)).await?;
        self.hub.emit(CoreEvent::ReviewDataChanged);
        Ok(())
    }

    /// The review tab: counts for `filter` and without a filter, reviews today, whether any
    /// card exists. Works offline. Reload on `ReviewDataChanged` and every minute.
    pub async fn review_overview(&self, filter: CardFilter) -> Result<ReviewOverview, CoreError> {
        review_overview(&self.store, &filter, self.limits(), self.now(), self.tz()).await
    }

    /// Starts a review session over this device's cards (works offline). Ratings are queued
    /// for `/sync`; call `sync_now(false)` when the session screen closes.
    pub async fn start_review(&self, filter: CardFilter) -> Result<Arc<ReviewSession>, CoreError> {
        ReviewSession::start(self.store.clone(), &filter, self.limits(), self.tz(), Some(self.review_notify())).await
    }
}
