//! Typed HTTP client for every docs/api.md endpoint (auth, refresh, X-Timezone, problem+json).
//!
//! Port of the Expo client's `src/api/client.ts`, `http.ts`, `errors.ts`, `config.ts` and
//! `src/auth/tokens.ts`. Only the logic is ported; persistence and UI notification are hooks:
//!
//! - [`TokenStore`]: where the access / refresh tokens live (the `session` module backs it with
//!   the platform `SecureStore`); [`MemoryTokenStore`] for tests.
//! - [`AuthEvents`]: told when the session is lost (refresh token rejected) and when a fresh
//!   [`crate::model::User`] arrives with new tokens.
//!
//! [`ApiClient`] is the entry point: one method per endpoint (see `endpoints.rs`), plus polling
//! helpers for background jobs, pending AI glosses and sentence explanations (`poll.rs`).
//!
//! ```no_run
//! # async fn demo() -> Result<(), kotoba_core::CoreError> {
//! use std::sync::Arc;
//! use kotoba_core::api::{ApiClient, MemoryTokenStore};
//! use kotoba_core::model::AnalyzeTextRequest;
//!
//! let api = ApiClient::new(Some("192.168.1.10:8080"), "Asia/Shanghai", Arc::new(MemoryTokenStore::default()))?;
//! api.login("alice", "secret-password", "Pixel 7 (Android 16)").await?;
//! let analysis = api
//!     .analyze_text(&AnalyzeTextRequest { text: "猫が好きです。".into(), title: None, save: Some(false) })
//!     .await?;
//! # let _ = analysis; Ok(()) }
//! ```
//!
//! Errors: non-2xx -> `CoreError::Server { status, code, title, detail }` (problem+json, with
//! the Expo client's default codes), no response -> `CoreError::Network` (`reason = "timeout"`
//! for timeouts), no / rejected session -> `CoreError::Unauthorized`, bad caller input ->
//! `CoreError::InvalidInput`, unexpected payload -> `CoreError::Internal`.

mod client;
mod endpoints;
mod poll;
mod problem;
mod tokens;

pub use client::{ApiClient, Binary, DEFAULT_TIME_ZONE, normalize_server_url};
pub use endpoints::{ExportFormat, ImageUpload, sniff_image_mime};
pub use poll::{
    CancelToken, EXPLAIN_POLL_INTERVAL_MS, GRAMMAR_ZH_POLL_INTERVAL_MS, MAX_POLL_NETWORK_FAILURES, PollOptions,
    explain_poll_delay, grammar_detail_poll_delay, job_poll_delay, lookup_poll_delay,
};
pub use tokens::{AuthEvents, EXPIRY_MARGIN_MS, MemoryTokenStore, TokenStore, Tokens};
