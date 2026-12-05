//! Polling helpers: background jobs, pending AI glosses, sentence explanations.
//!
//! Rules from the Expo client:
//! - `/jobs/{id}`: every 1.5 s while `queued`/`running`; up to 3 consecutive network errors are
//!   tolerated (`pollJob`).
//! - `/dict/lookup`: re-request every 3 s while `aiGlossPending` (`TokenSheet` refetchInterval).
//! - `/sentences/explain`: post again every 3 s while `pending` (`SentencePanel`).
//! - `/grammar/{id}`: re-request every 15 s while `point.zhPending` (`GrammarSheet`).
//!
//! The loops are cancellable either by dropping the future or through a [`CancelToken`]; a
//! cancelled loop returns `Ok(None)`.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

use super::client::ApiClient;
use crate::CoreError;
use crate::model::limits::{AI_GLOSS_POLL_INTERVAL_MS, JOB_POLL_INTERVAL_MS};
use crate::model::{AiStatus, GrammarDetail, Job, LookupQuery, LookupResult, SentenceExplanation};

/// Poll interval of `/sentences/explain` while pending (Expo `EXPLAIN_POLL_MS`).
pub const EXPLAIN_POLL_INTERVAL_MS: u64 = 3_000;
/// Re-request interval of `/grammar/{id}` while the Chinese texts are pending.
pub const GRAMMAR_ZH_POLL_INTERVAL_MS: u64 = 15_000;
/// Consecutive network failures a poll loop tolerates before giving up (Expo `pollJob`).
pub const MAX_POLL_NETWORK_FAILURES: u32 = 3;

/// Delay before the next `/jobs/{id}` poll, or `None` when the job finished (`done`/`failed`).
pub fn job_poll_delay(job: &Job) -> Option<Duration> {
    job.status.is_pending().then_some(Duration::from_millis(JOB_POLL_INTERVAL_MS))
}

/// Delay before re-requesting `/dict/lookup`, or `None` when no AI gloss is pending.
pub fn lookup_poll_delay(result: &LookupResult) -> Option<Duration> {
    result.ai_gloss_pending.then_some(Duration::from_millis(AI_GLOSS_POLL_INTERVAL_MS))
}

/// Delay before posting `/sentences/explain` again, or `None` when done / failed.
pub fn explain_poll_delay(explanation: &SentenceExplanation) -> Option<Duration> {
    (explanation.status == AiStatus::Pending).then_some(Duration::from_millis(EXPLAIN_POLL_INTERVAL_MS))
}

/// Delay before re-requesting `/grammar/{id}`, or `None` when the Chinese texts are ready.
pub fn grammar_detail_poll_delay(detail: &GrammarDetail) -> Option<Duration> {
    detail.point.zh_pending.then_some(Duration::from_millis(GRAMMAR_ZH_POLL_INTERVAL_MS))
}

/// A cancellation flag shared between the UI side and a running poll loop. Cheap to clone.
#[derive(Debug, Clone)]
pub struct CancelToken {
    tx: Arc<watch::Sender<bool>>,
}

impl Default for CancelToken {
    fn default() -> Self {
        Self::new()
    }
}

impl CancelToken {
    pub fn new() -> Self {
        CancelToken { tx: Arc::new(watch::channel(false).0) }
    }

    /// Cancels every loop using this token (idempotent).
    pub fn cancel(&self) {
        self.tx.send_replace(true);
    }

    pub fn is_cancelled(&self) -> bool {
        *self.tx.borrow()
    }

    /// Resolves once [`CancelToken::cancel`] has been called.
    pub async fn cancelled(&self) {
        let mut rx = self.tx.subscribe();
        // The sender lives as long as `self`, so `wait_for` cannot fail with "closed" here.
        let _ = rx.wait_for(|cancelled| *cancelled).await;
    }
}

/// Options of the poll loops.
pub struct PollOptions<'a, T> {
    /// Overrides the contract interval (tests, or a caller that wants slower polling).
    pub interval: Option<Duration>,
    /// Stops the loop (it then returns `Ok(None)`).
    pub cancel: Option<&'a CancelToken>,
    /// Called after every successful poll, including the final one.
    pub on_update: Option<&'a (dyn Fn(&T) + Send + Sync)>,
}

impl<T> Default for PollOptions<'_, T> {
    fn default() -> Self {
        PollOptions { interval: None, cancel: None, on_update: None }
    }
}

/// Runs `fut` unless the token cancels first (`None` = cancelled).
async fn or_cancel<F: Future>(fut: F, cancel: Option<&CancelToken>) -> Option<F::Output> {
    match cancel {
        None => Some(fut.await),
        Some(token) => tokio::select! {
            biased;
            _ = token.cancelled() => None,
            out = fut => Some(out),
        },
    }
}

/// Generic loop: fetch, report, stop when `delay_of` says so, otherwise sleep and repeat.
async fn poll_until<T, F, Fut>(
    mut fetch: F,
    delay_of: fn(&T) -> Option<Duration>,
    default_interval: Duration,
    opts: &PollOptions<'_, T>,
) -> Result<Option<T>, CoreError>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, CoreError>>,
{
    let mut network_failures = 0u32;
    loop {
        if opts.cancel.is_some_and(CancelToken::is_cancelled) {
            return Ok(None);
        }
        let Some(outcome) = or_cancel(fetch(), opts.cancel).await else {
            return Ok(None);
        };
        let delay = match outcome {
            Ok(value) => {
                network_failures = 0;
                if let Some(on_update) = opts.on_update {
                    on_update(&value);
                }
                match delay_of(&value) {
                    None => return Ok(Some(value)),
                    Some(d) => opts.interval.unwrap_or(d),
                }
            }
            Err(CoreError::Network { reason }) if network_failures < MAX_POLL_NETWORK_FAILURES => {
                network_failures += 1;
                log::debug!("poll: network error {network_failures}/{MAX_POLL_NETWORK_FAILURES}: {reason}");
                opts.interval.unwrap_or(default_interval)
            }
            Err(e) => return Err(e),
        };
        if or_cancel(tokio::time::sleep(delay), opts.cancel).await.is_none() {
            return Ok(None);
        }
    }
}

impl ApiClient {
    /// Polls `/jobs/{id}` every 1.5 s while queued/running and returns the finished job
    /// (`done` or `failed`; the caller checks which). `Ok(None)` = cancelled.
    pub async fn poll_job(&self, id: i64, opts: &PollOptions<'_, Job>) -> Result<Option<Job>, CoreError> {
        poll_until(|| self.get_job(id), job_poll_delay, Duration::from_millis(JOB_POLL_INTERVAL_MS), opts).await
    }

    /// `/dict/lookup`, re-requested every 3 s while `ai_gloss_pending`; returns the first result
    /// without a pending gloss. Report intermediate results through `on_update` so the UI can show
    /// the dictionary part right away. `Ok(None)` = cancelled.
    pub async fn lookup_until_ready(
        &self,
        query: &LookupQuery,
        opts: &PollOptions<'_, LookupResult>,
    ) -> Result<Option<LookupResult>, CoreError> {
        poll_until(|| self.lookup(query), lookup_poll_delay, Duration::from_millis(AI_GLOSS_POLL_INTERVAL_MS), opts)
            .await
    }

    /// `/sentences/explain`, posted again every 3 s while pending; returns the done / failed
    /// explanation. `Ok(None)` = cancelled.
    pub async fn explain_until_done(
        &self,
        text: &str,
        opts: &PollOptions<'_, SentenceExplanation>,
    ) -> Result<Option<SentenceExplanation>, CoreError> {
        poll_until(
            || self.explain_sentence(text),
            explain_poll_delay,
            Duration::from_millis(EXPLAIN_POLL_INTERVAL_MS),
            opts,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[tokio::test]
    async fn cancel_token_wakes_waiters() {
        let token = CancelToken::new();
        assert!(!token.is_cancelled());
        let t2 = token.clone();
        let waiter = tokio::spawn(async move { t2.cancelled().await });
        tokio::task::yield_now().await;
        token.cancel();
        waiter.await.unwrap();
        assert!(token.is_cancelled());
        // Already cancelled: resolves immediately.
        token.cancelled().await;
    }

    #[tokio::test]
    async fn loop_tolerates_three_network_errors() {
        let calls = AtomicU32::new(0);
        let opts = PollOptions::<u32> { interval: Some(Duration::from_millis(1)), ..Default::default() };
        let fetch = || {
            let n = calls.fetch_add(1, Ordering::SeqCst);
            async move {
                if n < 3 { Err(CoreError::Network { reason: "down".into() }) } else { Ok(n) }
            }
        };
        let out = poll_until(fetch, |_| None, Duration::from_millis(1), &opts).await.unwrap();
        assert_eq!(out, Some(3));

        let calls = AtomicU32::new(0);
        let fetch = || {
            calls.fetch_add(1, Ordering::SeqCst);
            async { Err::<u32, _>(CoreError::Network { reason: "down".into() }) }
        };
        let err = poll_until(fetch, |_| None, Duration::from_millis(1), &opts).await.unwrap_err();
        assert!(matches!(err, CoreError::Network { .. }));
        assert_eq!(calls.load(Ordering::SeqCst), 4);
    }

    #[tokio::test]
    async fn loop_stops_on_server_error_and_cancel() {
        let opts = PollOptions::<u32> { interval: Some(Duration::from_millis(1)), ..Default::default() };
        let fetch = || async {
            Err::<u32, _>(CoreError::Server { status: 404, code: None, title: "x".into(), detail: None })
        };
        assert!(matches!(
            poll_until(fetch, |_| None, Duration::from_millis(1), &opts).await,
            Err(CoreError::Server { status: 404, .. })
        ));

        let token = CancelToken::new();
        let opts = PollOptions::<u32> { interval: Some(Duration::from_secs(3600)), cancel: Some(&token), on_update: None };
        let canceller = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(20)).await;
            canceller.cancel();
        });
        let out = poll_until(|| async { Ok(1u32) }, |_| Some(Duration::from_secs(1)), Duration::from_secs(1), &opts)
            .await
            .unwrap();
        assert_eq!(out, None);
    }
}
