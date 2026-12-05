//! The authenticated request core: base URL, headers, problem+json mapping, and the token
//! lifecycle (proactive refresh, single-flight reactive refresh on 401, retry once).
//!
//! Port of the Expo client's `src/api/http.ts` (`httpRequest`), `src/api/client.ts` (`request`)
//! and `src/auth/tokens.ts` (`getValidAccessToken`, `refreshAccessToken`, `doRefresh`).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::Duration;

use futures::future::{BoxFuture, FutureExt, Shared};
use reqwest::Method;
use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderValue};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::problem::{
    duplicate, error_from_response, is_refresh_rejection, is_refreshable_401, network_error,
};
use super::tokens::{AuthEvents, TokenStore, Tokens};
use crate::CoreError;
use crate::model::time::now_ms;
use crate::model::{AuthResult, RefreshRequest};

/// Time zone sent as `X-Timezone` when the platform gives none (Expo `deviceTimeZone()` fallback).
pub const DEFAULT_TIME_ZONE: &str = "Asia/Tokyo";

/// Per-request timeouts of the Expo client.
pub(crate) mod timeouts {
    use std::time::Duration;

    /// Ordinary JSON requests (`DEFAULT_TIMEOUT_MS`).
    pub const DEFAULT: Duration = Duration::from_secs(30);
    /// `/health` probes.
    pub const HEALTH: Duration = Duration::from_secs(8);
    /// `/analyze/text`, `/analyze/url`, `/sync`, `/words/mark-known`, binary downloads.
    pub const LONG: Duration = Duration::from_secs(120);
    /// `/grammar/mark-known`.
    pub const GRAMMAR_MARK_KNOWN: Duration = Duration::from_secs(60);
    /// `/analyze/image` upload.
    pub const UPLOAD: Duration = Duration::from_secs(180);
}

const ACCEPT_VALUE: &str = "application/json, application/problem+json";

// ---------------------------------------------------------------------------------------------
// Request description
// ---------------------------------------------------------------------------------------------

/// One `multipart/form-data` file part plus text fields. Kept as plain data so the form can be
/// rebuilt for the retry after a token refresh (a reqwest `Form` is single-use).
#[derive(Debug, Clone)]
pub(crate) struct MultipartSpec {
    pub file_field: &'static str,
    pub file_name: String,
    pub mime_type: String,
    pub bytes: Vec<u8>,
    pub fields: Vec<(&'static str, String)>,
}

impl MultipartSpec {
    fn to_form(&self) -> Result<reqwest::multipart::Form, CoreError> {
        let part = reqwest::multipart::Part::bytes(self.bytes.clone())
            .file_name(self.file_name.clone())
            .mime_str(&self.mime_type)
            .map_err(|e| CoreError::InvalidInput { reason: format!("bad MIME type {}: {e}", self.mime_type) })?;
        let mut form = reqwest::multipart::Form::new().part(self.file_field, part);
        for (name, value) in &self.fields {
            form = form.text(*name, value.clone());
        }
        Ok(form)
    }
}

#[derive(Debug, Clone)]
pub(crate) enum CallBody {
    Empty,
    Json(Vec<u8>),
    Multipart(MultipartSpec),
}

/// A request against `<base>/api<path>`.
#[derive(Debug, Clone)]
pub(crate) struct Call {
    pub method: Method,
    /// API path starting with `/`, without the `/api` prefix (e.g. `/sources/3`).
    pub path: String,
    /// Unencoded query pairs (reqwest encodes them).
    pub query: Vec<(String, String)>,
    pub body: CallBody,
    /// Send `Authorization: Bearer` (and refresh as needed). False for auth endpoints and health.
    pub auth: bool,
    pub timeout: Duration,
}

impl Call {
    pub fn new(method: Method, path: impl Into<String>) -> Self {
        Call {
            method,
            path: path.into(),
            query: Vec::new(),
            body: CallBody::Empty,
            auth: true,
            timeout: timeouts::DEFAULT,
        }
    }

    pub fn get(path: impl Into<String>) -> Self {
        Self::new(Method::GET, path)
    }

    pub fn post(path: impl Into<String>) -> Self {
        Self::new(Method::POST, path)
    }

    pub fn patch(path: impl Into<String>) -> Self {
        Self::new(Method::PATCH, path)
    }

    pub fn delete(path: impl Into<String>) -> Self {
        Self::new(Method::DELETE, path)
    }

    pub fn query(mut self, pairs: Vec<(String, String)>) -> Self {
        self.query = pairs;
        self
    }

    pub fn json<T: Serialize + ?Sized>(mut self, body: &T) -> Result<Self, CoreError> {
        let bytes = serde_json::to_vec(body)
            .map_err(|e| CoreError::Internal { reason: format!("could not encode request body: {e}") })?;
        self.body = CallBody::Json(bytes);
        Ok(self)
    }

    pub fn multipart(mut self, spec: MultipartSpec) -> Self {
        self.body = CallBody::Multipart(spec);
        self
    }

    pub fn no_auth(mut self) -> Self {
        self.auth = false;
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

/// Body and content type of a binary endpoint (images, wav audio, exports).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binary {
    pub bytes: Vec<u8>,
    /// `Content-Type` header without parameters, e.g. `image/png`, `audio/wav`.
    pub content_type: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Client
// ---------------------------------------------------------------------------------------------

/// Typed async client for the Kotoba API (docs/api.md). Cheap to clone (shared state).
///
/// - Base URL: normalized like the Expo client (`http://` added, trailing `/` and `/api` dropped).
///   Requests go to `<base>/api<path>`.
/// - Every request sends `Accept: application/json, application/problem+json` and
///   `X-Timezone: <IANA zone>` (the server counts the user's day for daily limits in it).
/// - Authenticated requests send `Authorization: Bearer <access token>`. The token is refreshed
///   up front when it is missing or expires within 30 s, and on a 401 (`token_expired` or no
///   code) the request is retried once after a refresh. Refreshes are single-flight: concurrent
///   callers share one `/auth/refresh` call, which matters because the refresh token rotates.
///   The refresh runs as its own tokio task, so cancelling the request that started it cannot
///   lose a rotated refresh token.
/// - When the server rejects the refresh token (401/403/`refresh_invalid`) the tokens are
///   cleared, [`AuthEvents::on_auth_lost`] fires and the call fails with
///   `CoreError::Unauthorized`. Without any stored session the call fails with `Unauthorized`.
///   A refresh that fails for network / 5xx reasons keeps the session and returns that error.
#[derive(Clone)]
pub struct ApiClient {
    pub(crate) inner: Arc<Inner>,
}

type RefreshFlight = Shared<BoxFuture<'static, Result<String, SharedError>>>;

/// A refresh failure shared between all callers waiting on the same flight.
#[derive(Clone)]
struct SharedError(Arc<CoreError>);

pub(crate) struct Inner {
    http: reqwest::Client,
    base_url: RwLock<Option<String>>,
    time_zone: RwLock<HeaderValue>,
    tokens: Arc<dyn TokenStore>,
    events: RwLock<Option<Arc<dyn AuthEvents>>>,
    refresh: Mutex<Option<RefreshFlight>>,
    /// Session generation, bumped whenever the session itself changes (login / register store
    /// new tokens, logout or a rejected refresh clear them). Its lock also serializes those token
    /// writes with the commit of a refresh result, so a refresh that was started for an older
    /// session never writes its tokens back (e.g. after a logout while it was in flight).
    session_gen: Mutex<u64>,
}

/// Clears the single-flight slot when the refresh work ends, however it ends (normal return,
/// panic in a foreign callback, or the future being dropped). Only the running flight can be in
/// the slot while its work is alive, so clearing unconditionally is safe.
struct ClearSlot(Arc<Inner>);

impl Drop for ClearSlot {
    fn drop(&mut self) {
        *lock(&self.0.refresh) = None;
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn read<T: Clone>(m: &RwLock<T>) -> T {
    m.read().unwrap_or_else(PoisonError::into_inner).clone()
}

fn write<T>(m: &RwLock<T>, value: T) {
    *m.write().unwrap_or_else(PoisonError::into_inner) = value;
}

/// Trimmed IANA zone as a header value; empty or non-ASCII input falls back to
/// [`DEFAULT_TIME_ZONE`].
fn time_zone_header(tz: &str) -> HeaderValue {
    let tz = tz.trim();
    if !tz.is_empty()
        && tz.bytes().all(|b| b.is_ascii_graphic())
        && let Ok(v) = HeaderValue::from_str(tz)
    {
        return v;
    }
    HeaderValue::from_static(DEFAULT_TIME_ZONE)
}

/// Normalizes a server URL like the Expo client's `normalizeServerUrl`.
pub fn normalize_server_url(input: &str) -> Result<String, CoreError> {
    crate::http::normalize_base_url(input)
}

impl ApiClient {
    /// Creates a client with its own reqwest client (rustls + Mozilla roots).
    ///
    /// `base_url` may be `None` until the user enters a server; requests then fail with
    /// `CoreError::InvalidInput`. `time_zone` is the platform's IANA zone.
    pub fn new(base_url: Option<&str>, time_zone: &str, tokens: Arc<dyn TokenStore>) -> Result<Self, CoreError> {
        Self::with_http_client(crate::http::build_client()?, base_url, time_zone, tokens)
    }

    /// Like [`ApiClient::new`] but sharing an existing reqwest client.
    pub fn with_http_client(
        http: reqwest::Client,
        base_url: Option<&str>,
        time_zone: &str,
        tokens: Arc<dyn TokenStore>,
    ) -> Result<Self, CoreError> {
        let base_url = base_url.map(normalize_server_url).transpose()?;
        Ok(ApiClient {
            inner: Arc::new(Inner {
                http,
                base_url: RwLock::new(base_url),
                time_zone: RwLock::new(time_zone_header(time_zone)),
                tokens,
                events: RwLock::new(None),
                refresh: Mutex::new(None),
                session_gen: Mutex::new(0),
            }),
        })
    }

    /// Registers (or removes) the session event hook.
    pub fn set_auth_events(&self, events: Option<Arc<dyn AuthEvents>>) {
        write(&self.inner.events, events);
    }

    /// The normalized base URL (without `/api`), if set.
    pub fn base_url(&self) -> Option<String> {
        read(&self.inner.base_url)
    }

    /// Normalizes and sets the server URL; returns the normalized form.
    pub fn set_base_url(&self, input: &str) -> Result<String, CoreError> {
        let url = normalize_server_url(input)?;
        write(&self.inner.base_url, Some(url.clone()));
        Ok(url)
    }

    /// Forgets the server URL.
    pub fn clear_base_url(&self) {
        write(&self.inner.base_url, None);
    }

    /// The zone sent as `X-Timezone`.
    pub fn time_zone(&self) -> String {
        read(&self.inner.time_zone).to_str().unwrap_or(DEFAULT_TIME_ZONE).to_owned()
    }

    /// Changes the zone sent as `X-Timezone` (empty = [`DEFAULT_TIME_ZONE`]).
    pub fn set_time_zone(&self, time_zone: &str) {
        write(&self.inner.time_zone, time_zone_header(time_zone));
    }

    /// The token store this client reads and writes.
    pub fn token_store(&self) -> Arc<dyn TokenStore> {
        Arc::clone(&self.inner.tokens)
    }

    /// True when a refresh token is stored (Expo `hasSession`).
    pub fn has_session(&self) -> Result<bool, CoreError> {
        Ok(self.inner.tokens.load()?.is_some_and(|t| !t.refresh_token.is_empty()))
    }

    /// Persists the tokens of a login / register / refresh result and reports the user
    /// (Expo `saveAuthResult`).
    pub fn save_auth_result(&self, result: &AuthResult) -> Result<(), CoreError> {
        self.inner.save_auth_result(result)
    }

    /// Deletes the stored tokens (no server call; see `logout` for revoking). A refresh still in
    /// flight will not bring them back.
    pub fn clear_tokens(&self) -> Result<(), CoreError> {
        self.inner.take_tokens().map(drop)
    }

    /// Ends the local session at once and returns the tokens it had (for revoking).
    pub(crate) fn take_tokens(&self) -> Result<Option<Tokens>, CoreError> {
        self.inner.take_tokens()
    }

    /// `POST /auth/logout` of a refresh token; errors are ignored (offline, already revoked).
    pub(crate) async fn revoke(&self, refresh_token: &str) {
        self.inner.revoke(refresh_token).await;
    }

    /// A usable access token, refreshing first when it is missing or about to expire. For
    /// requests made outside this client (e.g. a platform media player that needs headers).
    pub async fn access_token(&self) -> Result<String, CoreError> {
        self.inner.valid_access_token().await
    }

    /// Forces a token refresh (single-flight with any refresh already running).
    pub async fn refresh_access_token(&self) -> Result<String, CoreError> {
        let rejected = self.inner.tokens.load()?.and_then(|t| t.access_token);
        self.inner.refresh_access_token(rejected).await
    }

    /// Absolute URL of an API path (`/sources/3` -> `<base>/api/sources/3`).
    pub fn api_url(&self, path: &str) -> Result<String, CoreError> {
        self.inner.api_url(path)
    }

    // -- typed helpers used by the endpoint methods -------------------------------------------

    /// The underlying reqwest client (shared connection pool).
    pub(crate) fn inner_http(&self) -> reqwest::Client {
        self.inner.http.clone()
    }

    pub(crate) async fn json<T: DeserializeOwned + Send + 'static>(&self, call: Call) -> Result<T, CoreError> {
        let res = self.inner.execute(&call).await?;
        read_json(res, &call.path).await
    }

    pub(crate) async fn unit(&self, call: Call) -> Result<(), CoreError> {
        // The body (normally empty for 204) is irrelevant; drop it without reading.
        self.inner.execute(&call).await.map(drop)
    }

    pub(crate) async fn binary(&self, call: Call) -> Result<Binary, CoreError> {
        let res = self.inner.execute(&call).await?;
        let content_type = res
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.split(';').next().unwrap_or(v).trim().to_owned())
            .filter(|v| !v.is_empty());
        let bytes = res.bytes().await.map_err(|e| network_error(&e))?.to_vec();
        Ok(Binary { bytes, content_type })
    }
}

/// Bodies at least this large are decoded on Tokio's blocking pool (an analysis of a long text
/// or a full `/sync` can take a while to decode, and the caller may be the UI thread).
const BLOCKING_DECODE_BYTES: usize = 32 * 1024;

/// Reads a JSON body; a body that does not match `T` is `CoreError::Internal`.
pub(crate) async fn read_json<T: DeserializeOwned + Send + 'static>(res: reqwest::Response, path: &str) -> Result<T, CoreError> {
    let bytes = res.bytes().await.map_err(|e| network_error(&e))?;
    let decode = |bytes: &[u8], path: &str| {
        serde_json::from_slice(bytes)
            .map_err(|e| CoreError::Internal { reason: format!("unexpected response from {path}: {e}") })
    };
    if bytes.len() < BLOCKING_DECODE_BYTES || tokio::runtime::Handle::try_current().is_err() {
        return decode(&bytes, path);
    }
    let path = path.to_owned();
    tokio::task::spawn_blocking(move || decode(&bytes, &path))
        .await
        .map_err(|e| CoreError::Internal { reason: format!("decode task failed: {e}") })?
}

impl Inner {
    fn api_url(&self, path: &str) -> Result<String, CoreError> {
        let base = read(&self.base_url).ok_or_else(|| CoreError::InvalidInput { reason: crate::http::SERVER_URL_MISSING.into() })?;
        let sep = if path.starts_with('/') { "" } else { "/" };
        Ok(format!("{base}/api{sep}{path}"))
    }

    /// One HTTP exchange; non-2xx responses become `CoreError::Server`.
    async fn send_once(&self, call: &Call, token: Option<&str>) -> Result<reqwest::Response, CoreError> {
        let url = self.api_url(&call.path)?;
        let mut rb = self
            .http
            .request(call.method.clone(), &url)
            .header(ACCEPT, ACCEPT_VALUE)
            .header("X-Timezone", read(&self.time_zone))
            .timeout(call.timeout);
        if !call.query.is_empty() {
            rb = rb.query(&call.query);
        }
        if let Some(token) = token {
            rb = rb.bearer_auth(token);
        }
        rb = match &call.body {
            CallBody::Empty => rb,
            CallBody::Json(bytes) => rb.header(CONTENT_TYPE, "application/json").body(bytes.clone()),
            CallBody::Multipart(spec) => rb.multipart(spec.to_form()?),
        };
        log::debug!("{} {}", call.method, call.path);
        let res = rb.send().await.map_err(|e| network_error(&e))?;
        let status = res.status();
        if status.is_success() {
            return Ok(res);
        }
        let body = res.bytes().await.unwrap_or_default();
        let err = error_from_response(status.as_u16(), &body);
        log::debug!("{} {} -> {err}", call.method, call.path);
        Err(err)
    }

    /// Expo `request()`: bearer token, proactive refresh, one retry after a reactive refresh.
    async fn execute(self: &Arc<Self>, call: &Call) -> Result<reqwest::Response, CoreError> {
        if !call.auth {
            return self.send_once(call, None).await;
        }
        let token = self.valid_access_token().await?;
        match self.send_once(call, Some(&token)).await {
            Err(e) if is_refreshable_401(&e) => {
                let fresh = self.refresh_access_token(Some(token)).await?;
                self.send_once(call, Some(&fresh)).await
            }
            other => other,
        }
    }

    /// Expo `getValidAccessToken()`.
    async fn valid_access_token(self: &Arc<Self>) -> Result<String, CoreError> {
        let tokens = self.tokens.load()?.ok_or(CoreError::Unauthorized)?;
        if let Some(token) = tokens.usable_access_token(now_ms()) {
            return Ok(token.to_owned());
        }
        self.refresh_access_token(tokens.access_token).await
    }

    /// Expo `refreshAccessToken(rejectedToken)`: joins the running refresh, or returns a usable
    /// token that already replaced `rejected`, or starts a new refresh.
    async fn refresh_access_token(self: &Arc<Self>, rejected: Option<String>) -> Result<String, CoreError> {
        let flight = {
            let mut slot = lock(&self.refresh);
            match slot.as_ref() {
                Some(flight) => flight.clone(),
                None => {
                    if let Some(tokens) = self.tokens.load()?
                        && let Some(current) = tokens.usable_access_token(now_ms())
                        && rejected.as_deref() != Some(current)
                    {
                        return Ok(current.to_owned());
                    }
                    let flight = self.start_refresh();
                    *slot = Some(flight.clone());
                    flight
                }
            }
        };
        flight.await.map_err(|e| duplicate(&e.0))
    }

    /// Starts the refresh as a detached tokio task (when a runtime is available) so it finishes
    /// and persists the rotated token even if every waiting request is cancelled.
    fn start_refresh(self: &Arc<Self>) -> RefreshFlight {
        let inner = Arc::clone(self);
        let work = async move {
            let guard = ClearSlot(Arc::clone(&inner));
            let outcome = inner.do_refresh().await;
            drop(guard);
            outcome.map_err(|e| SharedError(Arc::new(e)))
        };
        let fut: BoxFuture<'static, Result<String, SharedError>> = match tokio::runtime::Handle::try_current() {
            Ok(handle) => {
                let task = handle.spawn(work);
                async move {
                    task.await.unwrap_or_else(|e| {
                        Err(SharedError(Arc::new(CoreError::Internal { reason: format!("token refresh task failed: {e}") })))
                    })
                }
                .boxed()
            }
            Err(_) => work.boxed(),
        };
        fut.shared()
    }

    /// Expo `doRefresh()`. The result is stored only if the session this refresh started for is
    /// still the current one; otherwise (logout or another login meanwhile) the rotated token is
    /// revoked best-effort and the call fails with `Unauthorized`.
    async fn do_refresh(&self) -> Result<String, CoreError> {
        let (generation, refresh_token) = {
            let generation = lock(&self.session_gen);
            match self.tokens.load()? {
                Some(t) if !t.refresh_token.is_empty() => (*generation, t.refresh_token),
                _ => return Err(CoreError::Unauthorized),
            }
        };
        let call = Call::post("/auth/refresh")
            .no_auth()
            .json(&RefreshRequest { refresh_token: refresh_token.clone() })?;
        let outcome = match self.send_once(&call, None).await {
            Ok(res) => read_json::<AuthResult>(res, &call.path).await,
            Err(e) => Err(e),
        };
        match outcome {
            Ok(result) => {
                let committed = {
                    let generation_now = lock(&self.session_gen);
                    let current = matches!(self.tokens.load(), Ok(Some(t)) if t.refresh_token == refresh_token);
                    if *generation_now == generation && current {
                        self.tokens.save(&Tokens::from_auth_result(&result))?;
                        true
                    } else {
                        false
                    }
                };
                if !committed {
                    log::info!("the session changed during a token refresh; revoking the rotated token");
                    self.revoke(&result.refresh_token).await;
                    return Err(CoreError::Unauthorized);
                }
                self.user_updated(&result.user);
                Ok(result.access_token)
            }
            Err(e) if is_refresh_rejection(&e) => {
                log::info!("refresh token rejected: {e}");
                // The rotated token may have been consumed elsewhere or revoked. Only end the
                // session if nobody stored a different one in the meantime (e.g. a new login).
                let ended = {
                    let mut generation_now = lock(&self.session_gen);
                    let unchanged = *generation_now == generation
                        && matches!(self.tokens.load(), Ok(Some(t)) if t.refresh_token == refresh_token);
                    if unchanged {
                        if let Err(clear_err) = self.tokens.clear() {
                            log::warn!("could not clear tokens: {clear_err}");
                        }
                        *generation_now += 1;
                    }
                    unchanged
                };
                if ended && let Some(events) = read(&self.events) {
                    events.on_auth_lost();
                }
                Err(CoreError::Unauthorized)
            }
            Err(e) => Err(e),
        }
    }

    /// `POST /auth/logout` of a refresh token; errors are ignored (offline, already revoked).
    async fn revoke(&self, refresh_token: &str) {
        let call = match Call::post("/auth/logout")
            .no_auth()
            .json(&RefreshRequest { refresh_token: refresh_token.to_owned() })
        {
            Ok(call) => call,
            Err(_) => return,
        };
        if let Err(e) = self.send_once(&call, None).await {
            log::info!("logout request failed (session cleared anyway): {e}");
        }
    }

    /// Stores the tokens of a new session (login / register) and reports the user.
    fn save_auth_result(&self, result: &AuthResult) -> Result<(), CoreError> {
        {
            let mut generation = lock(&self.session_gen);
            self.tokens.save(&Tokens::from_auth_result(result))?;
            *generation += 1;
        }
        self.user_updated(&result.user);
        Ok(())
    }

    /// Ends the session: clears the tokens and returns what was stored.
    fn take_tokens(&self) -> Result<Option<Tokens>, CoreError> {
        let mut generation = lock(&self.session_gen);
        let tokens = self.tokens.load().ok().flatten();
        self.tokens.clear()?;
        *generation += 1;
        Ok(tokens)
    }

    fn user_updated(&self, user: &crate::model::User) {
        if let Some(events) = read(&self.events) {
            events.on_user_updated(user);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_zone_fallback() {
        assert_eq!(time_zone_header("Europe/Berlin"), "Europe/Berlin");
        assert_eq!(time_zone_header("  Asia/Shanghai "), "Asia/Shanghai");
        assert_eq!(time_zone_header(""), DEFAULT_TIME_ZONE);
        assert_eq!(time_zone_header("Zeit zone"), DEFAULT_TIME_ZONE);
        assert_eq!(time_zone_header("東京"), DEFAULT_TIME_ZONE);
    }

    #[test]
    fn api_url_joins() {
        let store = Arc::new(super::super::tokens::MemoryTokenStore::default());
        let c = ApiClient::new(Some("nas:8080/api/"), "UTC", store).unwrap();
        assert_eq!(c.base_url().as_deref(), Some("http://nas:8080"));
        assert_eq!(c.api_url("/sources/3").unwrap(), "http://nas:8080/api/sources/3");
        assert_eq!(c.api_url("me").unwrap(), "http://nas:8080/api/me");
        c.clear_base_url();
        assert!(matches!(c.api_url("/me"), Err(CoreError::InvalidInput { reason }) if reason == crate::http::SERVER_URL_MISSING));
        assert!(c.set_base_url("ftp://x").is_err());
    }
}
