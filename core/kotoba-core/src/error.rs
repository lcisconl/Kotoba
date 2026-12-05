/// Errors surfaced to the UI. `code` mirrors the server's problem+json `code` when present
/// (docs/api.md: invalid_credentials, invite_invalid, username_taken, token_expired,
/// refresh_invalid, quota_exceeded, not_found, validation, ocr_failed).
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum CoreError {
    /// The server could not be reached (offline, DNS, refused, timeout, TLS).
    #[error("network error: {reason}")]
    Network { reason: String },
    /// The server answered with an error status.
    #[error("server error {status}: {title}")]
    Server { status: u16, code: Option<String>, title: String, detail: Option<String> },
    /// No valid session; the UI must show the login screen.
    #[error("not signed in")]
    Unauthorized,
    /// Bad input from the caller (e.g. malformed server URL).
    #[error("invalid input: {reason}")]
    InvalidInput { reason: String },
    /// Local storage failure.
    #[error("storage error: {reason}")]
    Storage { reason: String },
    /// Anything else (bug, unexpected payload).
    #[error("internal error: {reason}")]
    Internal { reason: String },
}

impl From<reqwest::Error> for CoreError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_decode() {
            CoreError::Internal { reason: format!("unexpected response: {e}") }
        } else {
            CoreError::Network { reason: e.to_string() }
        }
    }
}
