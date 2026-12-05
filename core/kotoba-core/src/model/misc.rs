//! Audio voices, health and the problem+json error body.

use serde::{Deserialize, Serialize};

use super::query::QueryPairs;

/// A VOICEVOX voice style (`GET /tts/voices`). Credit `VOICEVOX:<speaker>` wherever played.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TtsVoice {
    pub id: i32,
    pub speaker: String,
    pub style: String,
}

/// `GET /tts/text` query (text ≤ 200 UTF-16 units).
#[derive(Debug, Clone, PartialEq, Eq, Default, uniffi::Record)]
pub struct TtsTextQuery {
    pub text: String,
    #[uniffi(default)]
    pub reading: Option<String>,
    /// Overrides the user's voice (previews).
    #[uniffi(default)]
    pub voice: Option<i32>,
}

impl TtsTextQuery {
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        let mut q = QueryPairs::default();
        q.req("text", &self.text);
        q.opt("reading", self.reading.as_deref());
        q.opt_num("voice", self.voice);
        q.into_vec()
    }
}

/// `GET /health` result (no auth).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Health {
    /// `"ok"`.
    pub status: String,
    #[serde(default)]
    pub db: bool,
    #[serde(default)]
    pub voicevox: bool,
    #[serde(default)]
    pub llm: bool,
    #[serde(default)]
    pub ocr: bool,
}

/// `application/problem+json` error body. Converted to `CoreError::Server` by the API layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    #[serde(rename = "type", default)]
    pub problem_type: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub status: u16,
    #[serde(default)]
    pub detail: Option<String>,
    /// e.g. `invalid_credentials`, `token_expired`, `not_found` (see [`problem_code`]).
    #[serde(default)]
    pub code: Option<String>,
}

/// `Problem.code` values the client reacts to (docs/api.md).
pub mod problem_code {
    pub const INVALID_CREDENTIALS: &str = "invalid_credentials";
    pub const INVITE_INVALID: &str = "invite_invalid";
    pub const USERNAME_TAKEN: &str = "username_taken";
    pub const TOKEN_EXPIRED: &str = "token_expired";
    pub const REFRESH_INVALID: &str = "refresh_invalid";
    pub const QUOTA_EXCEEDED: &str = "quota_exceeded";
    pub const NOT_FOUND: &str = "not_found";
    pub const VALIDATION: &str = "validation";
    pub const OCR_FAILED: &str = "ocr_failed";
}
