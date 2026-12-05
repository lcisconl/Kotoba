//! `/sync` engine: pushes queued review logs and pulls changed words / examples / cards /
//! grammar / settings. Port of the Expo client's `src/sync/engine.ts` and `status.ts`.
//!
//! - Idempotent: every review carries a uuid `clientId` and is dropped locally only once the
//!   server lists it in `accepted`, so retries after a lost response are harmless.
//! - Single-flight: callers that arrive while a pass is running wait and get the result of the
//!   next pass that started after their call (so reviews recorded meanwhile are pushed).
//! - The first sync (no stored `since`) is a full download that replaces the local cache.
//! - Batches of 500 reviews; another round only when a batch was full and made progress.
//! - Auto-sync triggers (foreground, connectivity, a 10-minute timer) are the UI's; it calls
//!   [`SyncEngine::maybe_auto_sync`], which keeps a 30-second gap between automatic syncs.

use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::api::ApiClient;
use crate::error::CoreError;
use crate::events::{CoreEvent, EventHub};
use crate::model::SyncRequest;
use crate::model::time::{format_iso_ms, now_ms, parse_iso_ms};
use crate::session::Session;
use crate::store::{ApplySyncInput, Store, keys};

/// Reviews pushed per request.
pub const BATCH_SIZE: u32 = 500;
/// Minimum gap between automatic syncs (foreground / interval / connectivity).
pub const AUTO_SYNC_MIN_GAP_MS: i64 = 30_000;
/// How often the UI should call `maybe_auto_sync` while in the foreground.
pub const AUTO_SYNC_INTERVAL_MS: i64 = 10 * 60_000;

/// What the sync engine is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum SyncPhase {
    Idle,
    Syncing,
    /// The last attempt could not reach the server.
    Offline,
    /// The last attempt failed for another reason (`last_error`).
    Error,
}

/// Observable sync state (Expo `useSyncStatus`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SyncStatus {
    pub phase: SyncPhase,
    /// Reviews waiting to be pushed.
    pub pending_count: i32,
    /// When the last successful sync finished (Unix ms).
    pub last_sync_at: Option<i64>,
    /// Message of the last failure (Chinese where the server gave one).
    pub last_error: Option<String>,
}

impl Default for SyncStatus {
    fn default() -> Self {
        SyncStatus { phase: SyncPhase::Idle, pending_count: 0, last_sync_at: None, last_error: None }
    }
}

/// Result of one `sync_now` call.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum SyncOutcome {
    Ok { pushed: i32, pulled_words: i32, pulled_examples: i32, pulled_cards: i32, server_time: i64 },
    /// Nothing to do: `reason` is "signed_out" or "no_server".
    Skipped { reason: String },
    Error { reason: String, offline: bool },
}

#[derive(Default)]
struct Coalesce {
    /// Sequence number of the request that started the last completed pass.
    last_pass_start: u64,
    last_outcome: Option<SyncOutcome>,
}

/// The sync engine. Cheap to clone.
#[derive(Clone)]
pub struct SyncEngine {
    inner: Arc<EngineInner>,
}

struct EngineInner {
    api: ApiClient,
    store: Store,
    session: Session,
    hub: Arc<EventHub>,
    status: Mutex<SyncStatus>,
    /// Serializes passes; holds the result of the last pass for coalescing.
    gate: tokio::sync::Mutex<Coalesce>,
    requests: AtomicU64,
    last_attempt_ms: AtomicI64,
}

/// User-facing text of an error (server title/detail when present).
pub fn error_text(e: &CoreError) -> String {
    match e {
        CoreError::Server { title, detail, .. } => match detail {
            Some(d) if !d.is_empty() => format!("{title}：{d}"),
            _ => title.clone(),
        },
        CoreError::Network { .. } => "无法连接服务器".into(),
        CoreError::Unauthorized => "登录已过期，请重新登录".into(),
        other => other.to_string(),
    }
}

impl SyncEngine {
    pub fn new(api: ApiClient, store: Store, session: Session, hub: Arc<EventHub>) -> Self {
        SyncEngine {
            inner: Arc::new(EngineInner {
                api,
                store,
                session,
                hub,
                status: Mutex::new(SyncStatus::default()),
                gate: tokio::sync::Mutex::new(Coalesce::default()),
                requests: AtomicU64::new(0),
                last_attempt_ms: AtomicI64::new(i64::MIN / 2),
            }),
        }
    }

    pub fn status(&self) -> SyncStatus {
        self.inner.status.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    fn patch_status(&self, f: impl FnOnce(&mut SyncStatus)) {
        let status = {
            let mut s = self.inner.status.lock().unwrap_or_else(|p| p.into_inner());
            let before = s.clone();
            f(&mut s);
            if *s == before {
                return;
            }
            s.clone()
        };
        self.inner.hub.emit(CoreEvent::SyncStatusChanged { status });
    }

    /// Loads `lastSyncAt` and the pending count into the status (call at startup).
    pub async fn load_status(&self) -> Result<SyncStatus, CoreError> {
        let last = self.inner.store.get_state(keys::LAST_SYNC_AT.into()).await?.and_then(|s| parse_iso_ms(&s));
        let pending = self.inner.store.count_pending_reviews().await?;
        self.patch_status(|s| {
            s.last_sync_at = last;
            s.pending_count = pending;
        });
        Ok(self.status())
    }

    /// Refreshes the pending review count (after grading / undo).
    pub async fn refresh_pending_count(&self) -> i32 {
        match self.inner.store.count_pending_reviews().await {
            Ok(n) => {
                self.patch_status(|s| s.pending_count = n);
                n
            }
            Err(_) => self.status().pending_count,
        }
    }

    /// Pushes queued reviews and pulls changes. Never fails; inspect the outcome.
    /// `full` ignores the stored `since` and downloads everything again.
    pub async fn sync_now(&self, full: bool) -> SyncOutcome {
        self.inner.last_attempt_ms.store(now_ms(), Ordering::Relaxed);
        let ticket = self.inner.requests.fetch_add(1, Ordering::SeqCst) + 1;
        let mut gate = self.inner.gate.lock().await;
        // A pass that started after this call was made has already pushed everything we had.
        if !full
            && gate.last_pass_start >= ticket
            && let Some(outcome) = gate.last_outcome.clone()
        {
            return outcome;
        }
        let pass_start = self.inner.requests.load(Ordering::SeqCst);
        self.patch_status(|s| s.phase = SyncPhase::Syncing);
        let outcome = match self.run_once(full).await {
            Ok(o) => o,
            Err(e) => SyncOutcome::Error { reason: error_text(&e), offline: matches!(e, CoreError::Network { .. }) },
        };
        let pending = self.inner.store.count_pending_reviews().await.unwrap_or(self.status().pending_count);
        self.patch_status(|s| {
            s.pending_count = pending;
            match &outcome {
                SyncOutcome::Ok { .. } | SyncOutcome::Skipped { .. } => {
                    s.phase = SyncPhase::Idle;
                    if matches!(outcome, SyncOutcome::Ok { .. }) {
                        s.last_error = None;
                    }
                }
                SyncOutcome::Error { reason, offline } => {
                    s.phase = if *offline { SyncPhase::Offline } else { SyncPhase::Error };
                    s.last_error = Some(reason.clone());
                }
            }
        });
        if matches!(outcome, SyncOutcome::Ok { .. }) {
            self.inner.hub.emit(CoreEvent::ReviewDataChanged);
        }
        gate.last_pass_start = pass_start;
        gate.last_outcome = Some(outcome.clone());
        outcome
    }

    /// Automatic sync (foreground, connectivity, interval): runs unless one was attempted in the
    /// last 30 seconds. Returns `None` when skipped.
    pub async fn maybe_auto_sync(&self) -> Option<SyncOutcome> {
        if !self.should_auto_sync(now_ms()) {
            return None;
        }
        Some(self.sync_now(false).await)
    }

    /// Whether an automatic sync is allowed at `now` (30-second gap since the last attempt).
    pub fn should_auto_sync(&self, now: i64) -> bool {
        now - self.inner.last_attempt_ms.load(Ordering::Relaxed) >= AUTO_SYNC_MIN_GAP_MS
    }

    async fn run_once(&self, full: bool) -> Result<SyncOutcome, CoreError> {
        let inner = &self.inner;
        if inner.api.base_url().is_none() {
            return Ok(SyncOutcome::Skipped { reason: "no_server".into() });
        }
        if !inner.api.has_session().unwrap_or(false) {
            return Ok(SyncOutcome::Skipped { reason: "signed_out".into() });
        }
        let device_id = inner.session.device_id().await?;
        let mut since = if full {
            None
        } else {
            inner.store.get_state(keys::SINCE.into()).await?.and_then(|s| s.parse::<i64>().ok())
        };
        let (mut pushed, mut words, mut examples, mut cards) = (0i32, 0i32, 0i32, 0i32);
        let mut server_time;
        loop {
            let reviews = inner.store.list_pending_reviews(Some(BATCH_SIZE)).await?;
            let response = inner.api.sync(&SyncRequest { device_id: device_id.clone(), since, reviews: reviews.clone() }).await?;
            let now = now_ms();
            server_time = response.server_time;
            let settings = response.settings.clone();
            let accepted_n = response.accepted.len();
            let accepted: std::collections::HashSet<String> = response.accepted.iter().cloned().collect();
            words += response.words.len() as i32;
            examples += response.examples.len() as i32;
            cards += response.cards.len() as i32;
            let state = vec![
                (keys::SINCE.to_string(), response.server_time.to_string()),
                (keys::LAST_SYNC_AT.to_string(), format_iso_ms(now)),
            ];
            inner.store.apply_sync(ApplySyncInput::from_response(response, since.is_none(), state)).await?;
            inner.session.apply_server_settings(settings).await;

            // Refused reviews whose card no longer exists (deleted on the server) can never be
            // accepted: drop them so the queue does not grow forever.
            let refused: Vec<_> = reviews.iter().filter(|r| !accepted.contains(&r.client_id)).cloned().collect();
            if !refused.is_empty() {
                let ids: Vec<i64> = refused.iter().map(|r| r.card_id).collect();
                let present = inner.store.get_cards_by_ids(ids).await?;
                let orphaned: Vec<String> =
                    refused.iter().filter(|r| !present.contains_key(&r.card_id)).map(|r| r.client_id.clone()).collect();
                inner.store.delete_pending_reviews(orphaned).await?;
            }

            pushed += accepted_n as i32;
            since = Some(server_time);
            self.patch_status(|s| s.last_sync_at = Some(now));
            if (reviews.len() as u32) < BATCH_SIZE || accepted_n == 0 {
                break;
            }
        }
        Ok(SyncOutcome::Ok { pushed, pulled_words: words, pulled_examples: examples, pulled_cards: cards, server_time })
    }
}
