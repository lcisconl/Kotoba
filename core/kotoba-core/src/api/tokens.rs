//! Session tokens and the hooks the API client uses to persist them and report session changes.
//!
//! Port of the Expo client's `src/auth/tokens.ts` state: an access token (JWT, 15 min) with its
//! expiry, and an opaque refresh token that the server rotates on every refresh. The client never
//! keeps its own copy: it reads and writes through a [`TokenStore`], which the `session` module
//! backs with the platform `SecureStore` (with an in-memory cache in front of it).

use std::fmt;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::CoreError;
use crate::model::{AuthResult, User};

/// Refresh this long before the access token expires, so a token never expires in flight
/// (Expo `EXPIRY_MARGIN_MS`).
pub const EXPIRY_MARGIN_MS: i64 = 30_000;

/// The persisted token triple. `Debug` redacts the secrets.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tokens {
    /// Current access token (JWT). `None` when only the refresh token survived.
    #[serde(default)]
    pub access_token: Option<String>,
    /// Expiry of `access_token`, Unix ms. `None` = unknown; the token is then used until the
    /// server rejects it (same as the Expo client with a missing / unparsable expiry).
    #[serde(default)]
    pub access_token_expires_at: Option<i64>,
    /// Opaque refresh token (60 days, rotated on every refresh, one per device).
    pub refresh_token: String,
}

impl Tokens {
    /// Tokens of a login / register / refresh result.
    pub fn from_auth_result(result: &AuthResult) -> Self {
        Tokens {
            access_token: Some(result.access_token.clone()),
            access_token_expires_at: Some(result.access_token_expires_at),
            refresh_token: result.refresh_token.clone(),
        }
    }

    /// The access token when it can still be sent at `now_ms`: present, non-empty, and not
    /// within [`EXPIRY_MARGIN_MS`] of its expiry (an unknown expiry counts as usable).
    pub fn usable_access_token(&self, now_ms: i64) -> Option<&str> {
        let token = self.access_token.as_deref().filter(|t| !t.is_empty())?;
        match self.access_token_expires_at {
            None => Some(token),
            Some(exp) if exp.saturating_sub(EXPIRY_MARGIN_MS) > now_ms => Some(token),
            Some(_) => None,
        }
    }
}

impl fmt::Debug for Tokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tokens")
            .field("access_token", &self.access_token.as_ref().map(|_| "<redacted>"))
            .field("access_token_expires_at", &self.access_token_expires_at)
            .field("refresh_token", &"<redacted>")
            .finish()
    }
}

/// Persistence of the session tokens. Called on every authenticated request, so implementations
/// must be cheap (keep an in-memory copy in front of slow secure storage).
pub trait TokenStore: Send + Sync {
    /// The stored tokens, or `None` when signed out.
    fn load(&self) -> Result<Option<Tokens>, CoreError>;
    /// Replaces the stored tokens.
    fn save(&self, tokens: &Tokens) -> Result<(), CoreError>;
    /// Deletes the stored tokens (signed out).
    fn clear(&self) -> Result<(), CoreError>;
}

/// A [`TokenStore`] that only lives in memory (tests, or as the cache layer of a real store).
#[derive(Debug, Default)]
pub struct MemoryTokenStore {
    tokens: Mutex<Option<Tokens>>,
}

impl MemoryTokenStore {
    pub fn new(tokens: Option<Tokens>) -> Self {
        MemoryTokenStore { tokens: Mutex::new(tokens) }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Tokens>> {
        // A poisoned lock only means another thread panicked mid-assignment of a plain value.
        self.tokens.lock().unwrap_or_else(|p| p.into_inner())
    }
}

impl TokenStore for MemoryTokenStore {
    fn load(&self) -> Result<Option<Tokens>, CoreError> {
        Ok(self.lock().clone())
    }

    fn save(&self, tokens: &Tokens) -> Result<(), CoreError> {
        *self.lock() = Some(tokens.clone());
        Ok(())
    }

    fn clear(&self) -> Result<(), CoreError> {
        *self.lock() = None;
        Ok(())
    }
}

/// Session notifications from the API client (Expo `onAuthLost` / `onUserUpdated`).
///
/// Called synchronously from whichever task performed the request; implementations should only
/// record the event / forward it to the UI listener and return quickly.
pub trait AuthEvents: Send + Sync {
    /// The server rejected the refresh token (revoked, expired, or consumed elsewhere). The
    /// stored tokens have already been cleared; the UI must show the login screen.
    fn on_auth_lost(&self);

    /// A login, registration or token refresh brought an up-to-date [`User`].
    fn on_user_updated(&self, user: &User) {
        let _ = user;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(exp: Option<i64>) -> Tokens {
        Tokens { access_token: Some("a".into()), access_token_expires_at: exp, refresh_token: "r".into() }
    }

    #[test]
    fn usable_respects_margin() {
        let now = 1_000_000;
        assert_eq!(tokens(None).usable_access_token(now), Some("a"));
        assert_eq!(tokens(Some(now + EXPIRY_MARGIN_MS + 1)).usable_access_token(now), Some("a"));
        assert_eq!(tokens(Some(now + EXPIRY_MARGIN_MS)).usable_access_token(now), None);
        assert_eq!(tokens(Some(now - 5)).usable_access_token(now), None);
        let mut t = tokens(None);
        t.access_token = Some(String::new());
        assert_eq!(t.usable_access_token(now), None);
        t.access_token = None;
        assert_eq!(t.usable_access_token(now), None);
    }

    #[test]
    fn debug_redacts_secrets() {
        let s = format!("{:?}", tokens(Some(5)));
        assert!(!s.contains("\"a\"") && !s.contains("\"r\""), "{s}");
        assert!(s.contains("redacted"));
    }

    #[test]
    fn json_shape() {
        let t = tokens(Some(5));
        let v = serde_json::to_value(&t).unwrap();
        assert_eq!(v, serde_json::json!({"accessToken": "a", "accessTokenExpiresAt": 5, "refreshToken": "r"}));
        let back: Tokens = serde_json::from_value(serde_json::json!({"refreshToken": "r"})).unwrap();
        assert_eq!(back.access_token, None);
    }
}
