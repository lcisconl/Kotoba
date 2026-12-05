//! [`KotobaCore`]: the one object the Compose and SwiftUI apps talk to (see docs/ffi.md).
//!
//! It owns the API client, the SQLite store, the session, the sync engine, the media caches and
//! the event hub. Methods are grouped by screen in the submodules; every method that does I/O
//! is `async` (a suspend function in Kotlin, `async` in Swift). Network and database I/O run on
//! Tokio / its blocking pool. Note that UniFFI polls an async export on the caller's thread (the
//! Android main dispatcher), so the CPU-heavy paths (large JSON bodies, building a reader, login
//! and sync bookkeeping) are moved off it explicitly: JSON bodies are decoded on the blocking pool
//! and those methods run their body on the core's own runtime via [`offload`].
//!
//! Conventions:
//! - Errors are [`CoreError`]; `CoreError::Unauthorized` means "show the login screen".
//! - Screens that work offline in the Expo app (library, word detail, stats) fall back to the
//!   local database on a network error and say so with an `offline` flag.
//! - Writes that change the library emit [`CoreEvent::LibraryChanged`] and start a background
//!   sync like the Expo app's `syncNow()` calls.

mod admin;
mod library;
mod media;
mod reading;
mod review;
mod works;

use std::sync::{Arc, RwLock};

use chrono_tz::Tz;

use crate::api::ApiClient;
use crate::error::CoreError;
use crate::events::{CoreEvent, CoreListener, EventHub};
use crate::media::{AudioCache, ImageCache};
use crate::model::time::now_ms;
use crate::model::{DeviceSession, Health, User, UserSettings, UserSettingsPatch};
use crate::session::{SecureStore, SecureTokenStore, Session, SessionState};
use crate::store::{Store, parse_time_zone};
use crate::sync::{SyncEngine, SyncOutcome, SyncStatus};

pub use library::{PosInfo, StatsView, WordDetailView, WordListPage, pos_from_entry, pos_from_jmdict, review_streak};
pub use media::{AudioFile, CacheUsage};
pub use reading::PollIntervals;

/// Static configuration the platform passes when it creates the core.
#[derive(Debug, Clone, uniffi::Record)]
pub struct CoreConfig {
    /// App-private directory for the SQLite database and caches (audio, images, exports).
    pub data_dir: String,
    /// Human readable device name sent at login, e.g. "Pixel 7 (Android 16)".
    pub device_name: String,
    /// "android" | "ios".
    pub platform: String,
    /// The device's IANA time zone, e.g. "Asia/Tokyo" (daily limits, stats days, `X-Timezone`).
    pub time_zone: String,
}

/// The single entry point the UI talks to. One instance per process.
#[derive(uniffi::Object)]
pub struct KotobaCore {
    pub(crate) config: CoreConfig,
    pub(crate) tz: RwLock<Tz>,
    pub(crate) api: ApiClient,
    pub(crate) store: Store,
    pub(crate) hub: Arc<EventHub>,
    pub(crate) session: Session,
    pub(crate) sync: SyncEngine,
    pub(crate) audio: AudioCache,
    pub(crate) images: ImageCache,
    pub(crate) voices: media::VoiceCatalog,
}

impl std::fmt::Debug for KotobaCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KotobaCore").field("config", &self.config).finish_non_exhaustive()
    }
}

/// Process-wide runtime for background work started from synchronous code (event callbacks).
fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("kotoba-bg")
            .enable_all()
            .build()
            .expect("tokio runtime")
    })
}

/// Spawns `fut` on the current runtime, or on the core's own one outside a runtime.
pub(crate) fn spawn<F>(fut: F)
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    match tokio::runtime::Handle::try_current() {
        Ok(handle) => {
            handle.spawn(fut);
        }
        Err(_) => {
            runtime().spawn(fut);
        }
    }
}

/// Runs `fut` on the core's own runtime and waits for it, so its CPU work never runs on the
/// thread that polls the FFI future. Dropping the returned future (a cancelled coroutine) leaves
/// the task running to completion, like the Expo client's un-cancellable promises.
pub(crate) async fn offload<F, T>(fut: F) -> Result<T, CoreError>
where
    F: std::future::Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    runtime().spawn(fut).await.map_err(|e| CoreError::Internal { reason: format!("core task failed: {e}") })
}

fn parse_tz(name: &str) -> Tz {
    parse_time_zone(name).unwrap_or(chrono_tz::UTC)
}

impl KotobaCore {
    /// Builds the core with an explicit store (tests use an in-memory one).
    pub fn with_store(config: CoreConfig, secure_store: Arc<dyn SecureStore>, store: Store) -> Result<Arc<Self>, CoreError> {
        crate::ensure_crypto_provider();
        let tz = parse_tz(&config.time_zone);
        let tokens = Arc::new(SecureTokenStore::new(secure_store));
        let api = ApiClient::new(None, tz.name(), tokens)?;
        let hub = EventHub::new();
        let session = Session::new(api.clone(), store.clone(), hub.clone(), config.device_name.clone());
        let sync = SyncEngine::new(api.clone(), store.clone(), session.clone(), hub.clone());
        let voices = media::VoiceCatalog::new(api.clone(), store.clone());
        Ok(Arc::new(KotobaCore {
            audio: AudioCache::new(&config.data_dir),
            images: ImageCache::new(&config.data_dir),
            tz: RwLock::new(tz),
            config,
            api,
            store,
            hub,
            session,
            sync,
            voices,
        }))
    }

    pub(crate) fn tz(&self) -> Tz {
        *self.tz.read().unwrap_or_else(|p| p.into_inner())
    }

    pub(crate) fn now(&self) -> i64 {
        now_ms()
    }

    /// Starts a background sync (after library changes, login), like the Expo `void syncNow()`.
    pub(crate) fn sync_in_background(&self) {
        let sync = self.sync.clone();
        spawn(async move {
            sync.sync_now(false).await;
        });
    }

    /// Library rows changed through this device.
    pub(crate) fn library_changed(&self, sync: bool) {
        self.hub.emit(CoreEvent::LibraryChanged);
        self.hub.emit(CoreEvent::ReviewDataChanged);
        if sync {
            self.sync_in_background();
        }
    }

    pub(crate) fn data_dir(&self) -> &str {
        &self.config.data_dir
    }
}

// =============================================================================================
// App start, session, settings, sync (login.tsx, _layout.tsx, me.tsx, settings.tsx, sessions.tsx)
// =============================================================================================

#[uniffi::export(async_runtime = "tokio")]
impl KotobaCore {
    /// Creates the core: opens (or creates) `<data_dir>/kotoba.db`. `secure_store` keeps the
    /// tokens (Android Keystore-backed prefs / iOS Keychain). Call [`KotobaCore::bootstrap`] next.
    #[uniffi::constructor]
    pub fn new(config: CoreConfig, secure_store: Arc<dyn SecureStore>) -> Result<Arc<Self>, CoreError> {
        std::fs::create_dir_all(&config.data_dir)
            .map_err(|e| CoreError::Storage { reason: format!("cannot create data dir: {e}") })?;
        let store = Store::open_in_dir(&config.data_dir)?;
        Self::with_store(config, secure_store, store)
    }

    pub fn config(&self) -> CoreConfig {
        self.config.clone()
    }

    /// Registers the event listener (replaces the previous one; `None` removes it). Events
    /// arrive on a background thread.
    pub fn set_listener(&self, listener: Option<Arc<dyn CoreListener>>) {
        self.hub.set_listener(listener);
    }

    /// The device's time zone changed.
    pub fn set_time_zone(&self, time_zone: String) {
        let tz = parse_tz(&time_zone);
        *self.tz.write().unwrap_or_else(|p| p.into_inner()) = tz;
        self.api.set_time_zone(tz.name());
    }

    /// Loads the saved session (server URL, tokens, cached user) and the sync status. When
    /// signed in, refreshes the user and starts a sync in the background.
    pub async fn bootstrap(&self) -> Result<SessionState, CoreError> {
        let (session, sync) = (self.session.clone(), self.sync.clone());
        let state = offload(async move {
            let state = session.bootstrap().await;
            let _ = sync.load_status().await;
            state
        })
        .await??;
        if state.status == crate::session::SessionStatus::SignedIn {
            let session = self.session.clone();
            let sync = self.sync.clone();
            spawn(async move {
                session.refresh_user().await;
                sync.sync_now(false).await;
            });
        }
        Ok(state)
    }

    pub fn session_state(&self) -> SessionState {
        self.session.state()
    }

    /// `GET /health` of a server URL typed on the login screen.
    pub async fn check_server(&self, server_url: String) -> Result<Health, CoreError> {
        self.api.check_server(&server_url).await
    }

    /// `GET /health` of the configured server (about screen).
    pub async fn health(&self) -> Result<Health, CoreError> {
        self.api.health().await
    }

    /// Signs in; a different account than the last one on this device wipes the local data.
    /// Starts the first sync in the background.
    pub async fn login(&self, server_url: String, username: String, password: String) -> Result<SessionState, CoreError> {
        let session = self.session.clone();
        offload(async move { session.login(&server_url, &username, &password).await }).await??;
        self.sync_in_background();
        Ok(self.session.state())
    }

    /// Creates an account with an invite code and signs in.
    pub async fn register(
        &self,
        server_url: String,
        invite_code: String,
        username: String,
        password: String,
    ) -> Result<SessionState, CoreError> {
        let session = self.session.clone();
        offload(async move { session.register(&server_url, &invite_code, &username, &password).await }).await??;
        self.sync_in_background();
        Ok(self.session.state())
    }

    /// Pushes queued reviews (best effort), revokes the refresh token and signs out. Local data
    /// stays for the next login of the same account.
    pub async fn logout(&self) -> Result<SessionState, CoreError> {
        let (session, sync) = (self.session.clone(), self.sync.clone());
        offload(async move {
            if sync.status().pending_count > 0 {
                let _ = sync.sync_now(false).await;
            }
            session.logout().await
        })
        .await?
    }

    /// `GET /me` (keeps the cached user offline).
    pub async fn refresh_user(&self) -> Option<User> {
        self.session.refresh_user().await
    }

    /// Current settings (defaults when signed out).
    pub fn settings(&self) -> UserSettings {
        self.session.settings()
    }

    /// Changes settings (applied locally at once, reverted if the server refuses).
    pub async fn update_settings(&self, patch: UserSettingsPatch) -> Result<UserSettings, CoreError> {
        self.session.update_settings(patch).await
    }

    pub async fn change_password(&self, old_password: String, new_password: String) -> Result<(), CoreError> {
        self.api.change_password(&old_password, &new_password).await
    }

    /// Signed-in devices (sessions.tsx).
    pub async fn list_sessions(&self) -> Result<Vec<DeviceSession>, CoreError> {
        self.api.list_sessions().await
    }

    pub async fn revoke_session(&self, id: i64) -> Result<(), CoreError> {
        self.api.revoke_session(id).await
    }

    // ---- sync ----------------------------------------------------------------------------------

    pub fn sync_status(&self) -> SyncStatus {
        self.sync.status()
    }

    /// Pull to refresh / "sync now". `full` downloads everything again.
    pub async fn sync_now(&self, full: bool) -> SyncOutcome {
        let sync = self.sync.clone();
        offload(async move { sync.sync_now(full).await })
            .await
            .unwrap_or_else(|e| SyncOutcome::Error { reason: e.user_message(), offline: false })
    }

    /// Automatic sync (app foreground, connectivity back, every 10 minutes while open): runs
    /// unless one was attempted in the last 30 s. `None` when skipped.
    pub async fn maybe_auto_sync(&self) -> Option<SyncOutcome> {
        let sync = self.sync.clone();
        offload(async move { sync.maybe_auto_sync().await }).await.unwrap_or(None)
    }

    // ---- UI preferences ------------------------------------------------------------------------

    /// A per-device UI preference (e.g. "review.autoplay", "library.pos"); `None` when unset.
    pub async fn get_pref(&self, key: String) -> Result<Option<String>, CoreError> {
        self.store.get_pref(format!("ui.{key}")).await
    }

    /// Stores (or with `None` removes) a per-device UI preference.
    pub async fn set_pref(&self, key: String, value: Option<String>) -> Result<(), CoreError> {
        self.store.set_pref(format!("ui.{key}"), value).await
    }
}

#[cfg(test)]
mod tests;
