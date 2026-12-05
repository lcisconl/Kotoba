//! Users, settings, auth and device sessions.

use serde::{Deserialize, Serialize};

use super::common::{NullableJlptLevel, present};
use super::enums::{CardType, JlptLevel, UserRole};
use super::time::ms;

/// Per-user settings. Missing keys read as the Expo client's `DEFAULT_SETTINGS`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct UserSettings {
    /// The reader only highlights unknown words at/above this level.
    #[serde(default)]
    pub my_level: Option<JlptLevel>,
    /// VOICEVOX style id.
    #[serde(default = "UserSettings::default_voice_id")]
    pub voice_id: i32,
    #[serde(default = "UserSettings::default_daily_new_limit")]
    pub daily_new_limit: i32,
    #[serde(default = "default_true")]
    pub furigana_default: bool,
    /// Word card types only.
    #[serde(default = "UserSettings::default_card_types")]
    pub default_card_types: Vec<CardType>,
    /// New grammar cards per day, separate from `daily_new_limit`.
    #[serde(default = "UserSettings::default_daily_new_grammar_limit")]
    pub daily_new_grammar_limit: i32,
    /// Reader: grammar underlines on by default.
    #[serde(default)]
    pub grammar_underline: bool,
}

fn default_true() -> bool {
    true
}

impl UserSettings {
    fn default_voice_id() -> i32 {
        3
    }
    fn default_daily_new_limit() -> i32 {
        20
    }
    fn default_card_types() -> Vec<CardType> {
        vec![CardType::Recognition, CardType::Recall]
    }
    fn default_daily_new_grammar_limit() -> i32 {
        5
    }

    /// Applies a patch locally (optimistic update), mirroring the server's semantics.
    pub fn apply(&mut self, patch: &UserSettingsPatch) {
        if let Some(v) = patch.my_level {
            self.my_level = v.value;
        }
        if let Some(v) = patch.voice_id {
            self.voice_id = v;
        }
        if let Some(v) = patch.daily_new_limit {
            self.daily_new_limit = v;
        }
        if let Some(v) = patch.furigana_default {
            self.furigana_default = v;
        }
        if let Some(v) = &patch.default_card_types {
            self.default_card_types = v.clone();
        }
        if let Some(v) = patch.daily_new_grammar_limit {
            self.daily_new_grammar_limit = v;
        }
        if let Some(v) = patch.grammar_underline {
            self.grammar_underline = v;
        }
    }
}

impl Default for UserSettings {
    /// The Expo client's `DEFAULT_SETTINGS`.
    fn default() -> Self {
        UserSettings {
            my_level: None,
            voice_id: Self::default_voice_id(),
            daily_new_limit: Self::default_daily_new_limit(),
            furigana_default: true,
            default_card_types: Self::default_card_types(),
            daily_new_grammar_limit: Self::default_daily_new_grammar_limit(),
            grammar_underline: false,
        }
    }
}

/// `PATCH /me/settings` body (`Partial<UserSettings>`): `None` = unchanged; `my_level` can be
/// cleared by sending `Some(NullableJlptLevel { value: None })`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct UserSettingsPatch {
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub my_level: Option<NullableJlptLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub voice_id: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub daily_new_limit: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub furigana_default: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub default_card_types: Option<Vec<CardType>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub daily_new_grammar_limit: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub grammar_underline: Option<bool>,
}

/// The signed-in user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub role: UserRole,
    #[serde(default)]
    pub settings: UserSettings,
}

/// Login / register / refresh result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct AuthResult {
    pub access_token: String,
    /// Unix ms.
    #[serde(with = "ms")]
    pub access_token_expires_at: i64,
    pub refresh_token: String,
    pub user: User,
}

/// A signed-in device (`GET /me/sessions`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct DeviceSession {
    pub id: i64,
    pub device_name: String,
    #[serde(with = "ms")]
    pub created_at: i64,
    #[serde(with = "ms")]
    pub last_seen_at: i64,
    /// This device.
    #[serde(default)]
    pub current: bool,
}

// ---------------------------------------------------------------------------------------------
// Requests (sent by the core only; not exported over FFI because they carry passwords/tokens
// the UI passes as plain arguments)
// ---------------------------------------------------------------------------------------------

/// `POST /auth/register` body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterRequest {
    pub invite_code: String,
    pub username: String,
    pub password: String,
    pub device_name: String,
}

/// `POST /auth/login` body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    pub device_name: String,
}

/// `POST /auth/refresh` and `POST /auth/logout` body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshRequest {
    pub refresh_token: String,
}

/// `POST /me/password` body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangePasswordRequest {
    pub old_password: String,
    pub new_password: String,
}
