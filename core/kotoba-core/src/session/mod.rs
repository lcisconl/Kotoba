//! Server URL, tokens via the platform [`SecureStore`], current user + settings, login /
//! register / logout, device id, and the account-switch rule.
//!
//! Port of the Expo client's `src/state/session.ts`, `src/auth/*` and `src/api/config.ts`:
//!
//! - Tokens live in the platform secure storage (Android Keystore, iOS Keychain) behind the
//!   [`SecureStore`] foreign trait, as one JSON value, with an in-memory copy in front
//!   ([`SecureTokenStore`]).
//! - Server URL, cached user, device id and the owner of the local data are device prefs in the
//!   SQLite store (prefs survive `Store::reset`).
//! - Logout pushes nothing itself (the facade syncs first, like the Expo before-logout hook),
//!   revokes the refresh token best-effort and clears the tokens. Local data is kept; it is wiped
//!   when a *different* account or server signs in (Expo `claimLocalData`).
//! - Settings updates are optimistic and revert on failure (Expo `updateSettings`).

use std::sync::{Arc, Mutex, Weak};

use serde::{Deserialize, Serialize};

use crate::api::{ApiClient, AuthEvents, TokenStore, Tokens};
use crate::error::CoreError;
use crate::events::{CoreEvent, EventHub};
use crate::model::{User, UserSettings, UserSettingsPatch};
use crate::store::Store;

/// Platform secure key-value storage (Android Keystore-wrapped file, iOS Keychain).
/// Implemented in Kotlin / Swift. Methods must not throw: return `None` / do nothing on failure.
#[uniffi::export(with_foreign)]
pub trait SecureStore: Send + Sync {
    fn get(&self, key: String) -> Option<String>;
    fn set(&self, key: String, value: String);
    fn delete(&self, key: String);
}

/// Secure-store key of the token triple (JSON of [`Tokens`]).
pub const TOKENS_KEY: &str = "kotoba.tokens";

/// Device pref keys owned by the session.
pub mod pref_keys {
    pub const SERVER_URL: &str = "session.serverUrl";
    pub const USER: &str = "session.user";
    pub const DEVICE_ID: &str = "session.deviceId";
    /// `"<serverUrl>|<userId>"` of the account whose data is in the local database.
    pub const LOCAL_DATA_OWNER: &str = "session.localDataOwner";
}

/// [`TokenStore`] backed by the platform [`SecureStore`] with an in-memory copy (the API client
/// reads tokens on every request).
pub struct SecureTokenStore {
    secure: Arc<dyn SecureStore>,
    cache: Mutex<Option<Option<Tokens>>>,
}

impl SecureTokenStore {
    pub fn new(secure: Arc<dyn SecureStore>) -> Self {
        Self { secure, cache: Mutex::new(None) }
    }

    fn cache(&self) -> std::sync::MutexGuard<'_, Option<Option<Tokens>>> {
        self.cache.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// Runs a call into the platform's [`SecureStore`]. A Kotlin / Swift exception arrives as a
/// panic (UniFFI callback failure); it is caught here so it cannot unwind through the token
/// refresh or the session code.
fn guarded<T>(what: &str, f: impl FnOnce() -> T) -> Option<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(v) => Some(v),
        Err(_) => {
            log::error!("secure storage {what} failed");
            None
        }
    }
}

impl TokenStore for SecureTokenStore {
    fn load(&self) -> Result<Option<Tokens>, CoreError> {
        let mut cache = self.cache();
        if let Some(cached) = cache.as_ref() {
            return Ok(cached.clone());
        }
        let raw = guarded("read", || self.secure.get(TOKENS_KEY.into()))
            .ok_or_else(|| CoreError::Storage { reason: "secure storage read failed".into() })?;
        let tokens = raw.and_then(|raw| serde_json::from_str::<Tokens>(&raw).ok());
        *cache = Some(tokens.clone());
        Ok(tokens)
    }

    /// The in-memory copy is updated even when the platform write fails, so the session keeps
    /// working in this process (a rotated refresh token must not be lost).
    fn save(&self, tokens: &Tokens) -> Result<(), CoreError> {
        let raw = serde_json::to_string(tokens).map_err(|e| CoreError::Internal { reason: e.to_string() })?;
        *self.cache() = Some(Some(tokens.clone()));
        guarded("write", || self.secure.set(TOKENS_KEY.into(), raw));
        Ok(())
    }

    fn clear(&self) -> Result<(), CoreError> {
        *self.cache() = Some(None);
        guarded("delete", || self.secure.delete(TOKENS_KEY.into()));
        Ok(())
    }
}

/// Whether someone is signed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum SessionStatus {
    SignedOut,
    SignedIn,
}

/// What the UI needs to decide between the login screen and the tabs.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SessionState {
    pub status: SessionStatus,
    /// The signed-in user (cached copy while offline). `None` when signed out.
    pub user: Option<User>,
    /// Normalized server base URL (kept after logout to prefill the login screen).
    pub server_url: Option<String>,
    /// The session ended because the server rejected the refresh token.
    pub session_expired: bool,
}

impl SessionState {
    fn signed_out(server_url: Option<String>, expired: bool) -> Self {
        SessionState { status: SessionStatus::SignedOut, user: None, server_url, session_expired: expired }
    }

    /// Current settings merged over the defaults (defaults while no user is loaded; Expo
    /// `useSettings`).
    pub fn settings(&self) -> UserSettings {
        self.user.as_ref().map(|u| u.settings.clone()).unwrap_or_default()
    }
}

struct Inner {
    api: ApiClient,
    store: Store,
    hub: Arc<EventHub>,
    device_name: String,
    state: Mutex<SessionState>,
}

/// Session controller. Cheap to clone.
#[derive(Clone)]
pub struct Session {
    inner: Arc<Inner>,
}

/// Bridges the API client's auth notifications back to the session without a reference cycle.
struct AuthHook(Weak<Inner>);

impl AuthEvents for AuthHook {
    fn on_auth_lost(&self) {
        let Some(inner) = self.0.upgrade() else { return };
        let state = {
            let mut s = inner.lock_state();
            *s = SessionState::signed_out(s.server_url.clone(), true);
            s.clone()
        };
        inner.hub.emit(CoreEvent::SessionChanged { state });
    }

    fn on_user_updated(&self, user: &User) {
        let Some(inner) = self.0.upgrade() else { return };
        inner.persist_user_blocking(Some(user));
        inner.set_user_if_signed_in(user.clone());
    }
}

impl Inner {
    fn lock_state(&self) -> std::sync::MutexGuard<'_, SessionState> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn persist_user_blocking(&self, user: Option<&User>) {
        let raw = user.and_then(|u| serde_json::to_string(u).ok());
        if let Err(e) = self.store.call_blocking(|c| c.set_pref(pref_keys::USER, raw.as_deref())) {
            log::warn!("could not cache the user: {e}");
        }
    }

    fn set_user_if_signed_in(&self, user: User) {
        let (state, settings_changed) = {
            let mut s = self.lock_state();
            if s.status != SessionStatus::SignedIn {
                return;
            }
            let changed = s.user.as_ref().map(|u| &u.settings) != Some(&user.settings);
            s.user = Some(user);
            (s.clone(), changed)
        };
        if settings_changed {
            self.hub.emit(CoreEvent::SettingsChanged { settings: state.settings() });
        }
        self.hub.emit(CoreEvent::SessionChanged { state });
    }
}

impl Session {
    /// Creates the controller and hooks it into the API client. Call [`Session::bootstrap`] next.
    pub fn new(api: ApiClient, store: Store, hub: Arc<EventHub>, device_name: String) -> Self {
        let inner = Arc::new(Inner {
            api,
            store,
            hub,
            device_name,
            state: Mutex::new(SessionState::signed_out(None, false)),
        });
        inner.api.set_auth_events(Some(Arc::new(AuthHook(Arc::downgrade(&inner)))));
        Session { inner }
    }

    pub fn api(&self) -> &ApiClient {
        &self.inner.api
    }

    /// The current session state.
    pub fn state(&self) -> SessionState {
        self.inner.lock_state().clone()
    }

    /// Current settings (defaults when signed out).
    pub fn settings(&self) -> UserSettings {
        self.state().settings()
    }

    pub fn user(&self) -> Option<User> {
        self.state().user
    }

    /// Loads the persisted session (server URL, tokens, cached user). Signed in when a server URL
    /// and tokens exist; the cached user is shown until `/me` answers (Expo `bootstrap`).
    pub async fn bootstrap(&self) -> Result<SessionState, CoreError> {
        let url = self.inner.store.get_pref(pref_keys::SERVER_URL.into()).await?;
        let url = match url {
            Some(u) => self.inner.api.set_base_url(&u).ok(),
            None => None,
        };
        let has_tokens = self.inner.api.has_session().unwrap_or(false);
        let state = if has_tokens && url.is_some() {
            let cached = self
                .inner
                .store
                .get_pref(pref_keys::USER.into())
                .await?
                .and_then(|raw| serde_json::from_str::<User>(&raw).ok());
            SessionState { status: SessionStatus::SignedIn, user: cached, server_url: url, session_expired: false }
        } else {
            SessionState::signed_out(url, false)
        };
        *self.inner.lock_state() = state.clone();
        self.inner.hub.emit(CoreEvent::SessionChanged { state: state.clone() });
        Ok(state)
    }

    /// Normalizes and stores the server URL (e.g. "192.168.1.10:8080" -> "http://192.168.1.10:8080").
    pub async fn set_server_url(&self, input: &str) -> Result<String, CoreError> {
        let url = self.inner.api.set_base_url(input)?;
        self.inner.store.set_pref(pref_keys::SERVER_URL.into(), Some(url.clone())).await?;
        self.inner.lock_state().server_url = Some(url.clone());
        Ok(url)
    }

    /// Stable id of this installation (sent with every /sync).
    pub async fn device_id(&self) -> Result<String, CoreError> {
        if let Some(id) = self.inner.store.get_pref(pref_keys::DEVICE_ID.into()).await? {
            return Ok(id);
        }
        let id = uuid::Uuid::new_v4().to_string();
        self.inner.store.set_pref(pref_keys::DEVICE_ID.into(), Some(id.clone())).await?;
        Ok(id)
    }

    pub async fn login(&self, server_url: &str, username: &str, password: &str) -> Result<User, CoreError> {
        self.set_server_url(server_url).await?;
        let result = self.inner.api.login(username.trim(), password, &self.inner.device_name).await?;
        self.on_authenticated(result.user).await
    }

    pub async fn register(
        &self,
        server_url: &str,
        invite_code: &str,
        username: &str,
        password: &str,
    ) -> Result<User, CoreError> {
        self.set_server_url(server_url).await?;
        let result = self
            .inner
            .api
            .register(invite_code.trim(), username.trim(), password, &self.inner.device_name)
            .await?;
        self.on_authenticated(result.user).await
    }

    async fn on_authenticated(&self, user: User) -> Result<User, CoreError> {
        self.claim_local_data(&user).await?;
        let raw = serde_json::to_string(&user).ok();
        self.inner.store.set_pref(pref_keys::USER.into(), raw).await?;
        let state = {
            let mut s = self.inner.lock_state();
            s.status = SessionStatus::SignedIn;
            s.user = Some(user.clone());
            s.session_expired = false;
            s.clone()
        };
        self.inner.hub.emit(CoreEvent::SettingsChanged { settings: state.settings() });
        self.inner.hub.emit(CoreEvent::SessionChanged { state });
        Ok(user)
    }

    /// Wipes the local database when a different account (or server) signs in on this device.
    async fn claim_local_data(&self, user: &User) -> Result<(), CoreError> {
        let url = self.inner.api.base_url().unwrap_or_default();
        let owner = format!("{url}|{}", user.id);
        let previous = self.inner.store.get_pref(pref_keys::LOCAL_DATA_OWNER.into()).await?;
        if previous.as_deref() == Some(owner.as_str()) {
            return Ok(());
        }
        if let Err(e) = self.inner.store.reset().await {
            log::warn!("could not reset local data: {e}");
        }
        self.inner.store.set_pref(pref_keys::LOCAL_DATA_OWNER.into(), Some(owner)).await
    }

    /// Revokes the refresh token (best effort) and clears the tokens. The caller pushes queued
    /// reviews first. Local data stays for the next login of the same account.
    pub async fn logout(&self) -> Result<SessionState, CoreError> {
        self.inner.api.logout().await?;
        let state = {
            let mut s = self.inner.lock_state();
            *s = SessionState::signed_out(s.server_url.clone(), false);
            s.clone()
        };
        self.inner.hub.emit(CoreEvent::SessionChanged { state: state.clone() });
        Ok(state)
    }

    /// `GET /me`; keeps the cached user when it fails (offline).
    pub async fn refresh_user(&self) -> Option<User> {
        match self.inner.api.me().await {
            Ok(user) => {
                let raw = serde_json::to_string(&user).ok();
                let _ = self.inner.store.set_pref(pref_keys::USER.into(), raw).await;
                self.inner.set_user_if_signed_in(user.clone());
                Some(user)
            }
            Err(e) => {
                if !matches!(e, CoreError::Network { .. }) {
                    log::warn!("GET /me failed: {e}");
                }
                self.user()
            }
        }
    }

    /// Optimistic `PATCH /me/settings`: the change is visible at once and reverted on failure.
    pub async fn update_settings(&self, patch: UserSettingsPatch) -> Result<UserSettings, CoreError> {
        let before = self.user();
        if let Some(mut user) = before.clone() {
            apply_patch(&mut user.settings, &patch);
            self.inner.set_user_if_signed_in(user);
        }
        match self.inner.api.update_settings(&patch).await {
            Ok(settings) => {
                self.apply_server_settings(settings.clone()).await;
                Ok(settings)
            }
            Err(e) => {
                if let Some(user) = before {
                    self.inner.set_user_if_signed_in(user);
                }
                Err(e)
            }
        }
    }

    /// Replaces the settings with the server's copy (after PATCH or /sync).
    pub async fn apply_server_settings(&self, settings: UserSettings) {
        let Some(mut user) = self.user() else { return };
        user.settings = settings;
        let raw = serde_json::to_string(&user).ok();
        let _ = self.inner.store.set_pref(pref_keys::USER.into(), raw).await;
        self.inner.set_user_if_signed_in(user);
    }
}

/// Applies the present fields of `patch` to `settings`.
pub fn apply_patch(settings: &mut UserSettings, patch: &UserSettingsPatch) {
    if let Some(level) = patch.my_level {
        settings.my_level = level.value;
    }
    if let Some(v) = patch.voice_id {
        settings.voice_id = v;
    }
    if let Some(v) = patch.daily_new_limit {
        settings.daily_new_limit = v;
    }
    if let Some(v) = patch.furigana_default {
        settings.furigana_default = v;
    }
    if let Some(v) = &patch.default_card_types {
        settings.default_card_types = v.clone();
    }
    if let Some(v) = patch.daily_new_grammar_limit {
        settings.daily_new_grammar_limit = v;
    }
    if let Some(v) = patch.grammar_underline {
        settings.grammar_underline = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MapSecure(Mutex<HashMap<String, String>>);

    impl SecureStore for MapSecure {
        fn get(&self, key: String) -> Option<String> {
            self.0.lock().unwrap().get(&key).cloned()
        }
        fn set(&self, key: String, value: String) {
            self.0.lock().unwrap().insert(key, value);
        }
        fn delete(&self, key: String) {
            self.0.lock().unwrap().remove(&key);
        }
    }

    #[test]
    fn secure_token_store_round_trips_and_caches() {
        let secure = Arc::new(MapSecure::default());
        let store = SecureTokenStore::new(secure.clone());
        assert_eq!(store.load().unwrap(), None);
        let t = Tokens { access_token: Some("a".into()), access_token_expires_at: Some(5), refresh_token: "r".into() };
        store.save(&t).unwrap();
        assert!(secure.get(TOKENS_KEY.into()).unwrap().contains("refreshToken"));
        // A fresh store reads the persisted copy.
        assert_eq!(SecureTokenStore::new(secure.clone()).load().unwrap(), Some(t));
        store.clear().unwrap();
        assert_eq!(store.load().unwrap(), None);
        assert_eq!(secure.get(TOKENS_KEY.into()), None);
    }

    /// Every call throws, like a Kotlin exception crossing a UniFFI callback.
    struct ThrowingSecure;

    impl SecureStore for ThrowingSecure {
        fn get(&self, _key: String) -> Option<String> {
            panic!("Callback interface failure: get")
        }
        fn set(&self, _key: String, _value: String) {
            panic!("Callback interface failure: set")
        }
        fn delete(&self, _key: String) {
            panic!("Callback interface failure: delete")
        }
    }

    #[test]
    fn a_throwing_secure_store_does_not_unwind_through_the_core() {
        let store = SecureTokenStore::new(Arc::new(ThrowingSecure));
        assert!(matches!(store.load(), Err(CoreError::Storage { .. })));
        let t = Tokens { access_token: Some("a".into()), access_token_expires_at: None, refresh_token: "r".into() };
        // The session keeps working in memory (a rotated refresh token is not lost).
        store.save(&t).unwrap();
        assert_eq!(store.load().unwrap(), Some(t));
        store.clear().unwrap();
        assert_eq!(store.load().unwrap(), None);
    }

    #[test]
    fn a_throwing_listener_does_not_unwind_through_the_core() {
        struct Throwing;
        impl crate::events::CoreListener for Throwing {
            fn on_event(&self, _event: CoreEvent) {
                panic!("Callback interface failure: onEvent")
            }
        }
        let hub = EventHub::new();
        hub.set_listener(Some(Arc::new(Throwing)));
        hub.emit(CoreEvent::LibraryChanged);
    }

    #[test]
    fn patch_applies_present_fields_only() {
        let mut s = UserSettings::default();
        let patch = UserSettingsPatch {
            my_level: Some(crate::model::NullableJlptLevel { value: Some(crate::model::JlptLevel::N4) }),
            daily_new_grammar_limit: Some(3),
            ..Default::default()
        };
        apply_patch(&mut s, &patch);
        assert_eq!(s.my_level, Some(crate::model::JlptLevel::N4));
        assert_eq!(s.daily_new_grammar_limit, 3);
        assert_eq!(s.daily_new_limit, UserSettings::default().daily_new_limit);
        apply_patch(&mut s, &UserSettingsPatch { my_level: Some(Default::default()), ..Default::default() });
        assert_eq!(s.my_level, None);
    }
}
