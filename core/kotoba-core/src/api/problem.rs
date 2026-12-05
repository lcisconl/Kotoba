//! Error mapping: HTTP failures -> [`CoreError`] (port of the Expo client's `src/api/errors.ts`).
//!
//! - A non-2xx response becomes `CoreError::Server`. When the body is a problem+json object (has
//!   `title` and `status`), its `code`, `title` and `detail` are used. Otherwise `title` is
//!   `HTTP <status>`.
//! - A missing `code` gets the Expo client's default for the status: 404 `not_found`,
//!   400/422 `validation`, 5xx `server`; other statuses keep `None` (Expo's `unknown`).
//! - No response at all (offline, DNS, refused, TLS, timeout) becomes `CoreError::Network`, with
//!   `reason = "timeout"` for timeouts like the Expo client's `timeout` code.

use crate::CoreError;
use crate::model::{Problem, problem_code};

/// Expo `defaultCodeForStatus` (`unknown` is represented as `None`).
pub(crate) fn default_code_for_status(status: u16) -> Option<&'static str> {
    match status {
        404 => Some(problem_code::NOT_FOUND),
        400 | 422 => Some(problem_code::VALIDATION),
        s if s >= 500 => Some("server"),
        _ => None,
    }
}

/// Builds the error for a non-2xx response from its status and raw body.
pub(crate) fn error_from_response(status: u16, body: &[u8]) -> CoreError {
    let problem = serde_json::from_slice::<serde_json::Value>(body)
        .ok()
        .filter(|v| v.get("title").is_some() && v.get("status").is_some())
        .and_then(|v| serde_json::from_value::<Problem>(v).ok());
    match problem {
        Some(p) => CoreError::Server {
            status,
            code: p.code.filter(|c| !c.is_empty()).or_else(|| default_code_for_status(status).map(str::to_owned)),
            title: if p.title.is_empty() { format!("HTTP {status}") } else { p.title },
            detail: p.detail,
        },
        None => CoreError::Server {
            status,
            code: default_code_for_status(status).map(str::to_owned),
            title: format!("HTTP {status}"),
            detail: None,
        },
    }
}

/// Maps a transport-level reqwest error (no usable response) to `CoreError::Network`.
pub(crate) fn network_error(e: &reqwest::Error) -> CoreError {
    if e.is_timeout() {
        CoreError::Network { reason: "timeout".into() }
    } else {
        // Include the source chain: reqwest's top-level message alone is often just
        // "error sending request".
        let mut reason = e.to_string();
        let mut source = std::error::Error::source(e);
        while let Some(s) = source {
            reason.push_str(": ");
            reason.push_str(&s.to_string());
            source = s.source();
        }
        CoreError::Network { reason }
    }
}

/// True for a 401 a token refresh can fix: an expired / unknown access token, not e.g. a wrong
/// password (Expo `isRefreshable401`: code `token_expired` or no code).
pub(crate) fn is_refreshable_401(e: &CoreError) -> bool {
    matches!(
        e,
        CoreError::Server { status: 401, code, .. }
            if matches!(code.as_deref(), None | Some(problem_code::TOKEN_EXPIRED) | Some("unknown"))
    )
}

/// True when a failed `/auth/refresh` means the refresh token itself is dead (Expo: 401, 403 or
/// code `refresh_invalid`). Network and 5xx failures keep the session.
pub(crate) fn is_refresh_rejection(e: &CoreError) -> bool {
    match e {
        CoreError::Server { status, code, .. } => {
            *status == 401 || *status == 403 || code.as_deref() == Some(problem_code::REFRESH_INVALID)
        }
        _ => false,
    }
}

/// `CoreError` is not `Clone` (it derives `uniffi::Error`); the single-flight refresh hands one
/// outcome to every waiter, so it needs a copy.
pub(crate) fn duplicate(e: &CoreError) -> CoreError {
    match e {
        CoreError::Network { reason } => CoreError::Network { reason: reason.clone() },
        CoreError::Server { status, code, title, detail } => {
            CoreError::Server { status: *status, code: code.clone(), title: title.clone(), detail: detail.clone() }
        }
        CoreError::Unauthorized => CoreError::Unauthorized,
        CoreError::InvalidInput { reason } => CoreError::InvalidInput { reason: reason.clone() },
        CoreError::Storage { reason } => CoreError::Storage { reason: reason.clone() },
        CoreError::Internal { reason } => CoreError::Internal { reason: reason.clone() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(e: CoreError) -> (u16, Option<String>, String, Option<String>) {
        match e {
            CoreError::Server { status, code, title, detail } => (status, code, title, detail),
            other => panic!("expected Server, got {other:?}"),
        }
    }

    #[test]
    fn maps_problem_json() {
        let body = r#"{"title":"单词不存在","status":404,"code":"not_found","detail":"x"}"#;
        assert_eq!(
            server(error_from_response(404, body.as_bytes())),
            (404, Some("not_found".into()), "单词不存在".into(), Some("x".into()))
        );
    }

    #[test]
    fn problem_without_code_gets_default() {
        let body = br#"{"title":"Bad","status":422}"#;
        assert_eq!(server(error_from_response(422, body)).1.as_deref(), Some("validation"));
        let body = br#"{"title":"Nope","status":401}"#;
        assert_eq!(server(error_from_response(401, body)).1, None);
    }

    #[test]
    fn non_problem_bodies() {
        assert_eq!(server(error_from_response(502, b"<html>bad gateway</html>")), (502, Some("server".into()), "HTTP 502".into(), None));
        assert_eq!(server(error_from_response(404, b"")).1.as_deref(), Some("not_found"));
        assert_eq!(server(error_from_response(409, br#"{"error":"x"}"#)), (409, None, "HTTP 409".into(), None));
    }

    #[test]
    fn refreshable_401() {
        let mk = |status, code: Option<&str>| CoreError::Server {
            status,
            code: code.map(Into::into),
            title: "t".into(),
            detail: None,
        };
        assert!(is_refreshable_401(&mk(401, Some("token_expired"))));
        assert!(is_refreshable_401(&mk(401, None)));
        assert!(!is_refreshable_401(&mk(401, Some("invalid_credentials"))));
        assert!(!is_refreshable_401(&mk(403, Some("token_expired"))));
        assert!(!is_refreshable_401(&CoreError::Unauthorized));

        assert!(is_refresh_rejection(&mk(401, Some("refresh_invalid"))));
        assert!(is_refresh_rejection(&mk(403, None)));
        assert!(is_refresh_rejection(&mk(400, Some("refresh_invalid"))));
        assert!(!is_refresh_rejection(&mk(500, Some("server"))));
        assert!(!is_refresh_rejection(&CoreError::Network { reason: "x".into() }));
    }
}
