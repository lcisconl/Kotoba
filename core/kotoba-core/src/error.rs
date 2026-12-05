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

/// Simplified-Chinese texts of the Expo client's `zh.errors` (by error code).
pub(crate) fn known_error_message(code: &str) -> Option<&'static str> {
    Some(match code {
        "invalid_credentials" => "用户名或密码错误",
        "invite_invalid" => "邀请码无效或已过期",
        "username_taken" => "用户名已被占用",
        "token_expired" => "登录已过期",
        "refresh_invalid" => "登录已失效，请重新登录",
        "quota_exceeded" => "已超出今日配额",
        "not_found" => "内容不存在或已被删除",
        "validation" => "输入内容不符合要求",
        "ocr_failed" => "文字识别失败",
        "network" => "网络连接失败，请检查服务器地址和网络",
        "server_url_missing" => "请先设置服务器地址",
        "timeout" => "请求超时",
        "server" => "服务器出错了",
        "empty_text" => "文本不能为空",
        "work_file_too_large" => "文件不能超过 12 MB",
        "work_text_too_long" => "作品最多 2,000,000 字",
        "unknown" => UNKNOWN_ERROR,
        _ => return None,
    })
}

/// Expo `zh.errors.unknown`.
pub(crate) const UNKNOWN_ERROR: &str = "出现未知错误";
/// Expo `zh.auth.serverUrlInvalid`.
pub(crate) const SERVER_URL_INVALID_TEXT: &str = "服务器地址格式不正确";
/// Expo `zh.auth.sessionExpired`.
pub(crate) const SESSION_EXPIRED_TEXT: &str = "登录已过期，请重新登录";

impl CoreError {
    /// User-facing Simplified-Chinese message, same rules as the Expo client's `errorMessage`:
    /// a validation error shows its detail; a known code shows its `zh.errors` text (5xx without
    /// a problem code is `server` → "服务器出错了", no code at all is `unknown`); otherwise the
    /// problem detail, then the title. Network failures are "网络连接失败…" or "请求超时".
    pub fn user_message(&self) -> String {
        match self {
            CoreError::Server { code, title, detail, .. } => {
                let code = code.as_deref().unwrap_or("unknown");
                let detail = detail.as_deref().filter(|d| !d.is_empty());
                if code == "validation"
                    && let Some(d) = detail
                {
                    return d.to_owned();
                }
                if let Some(known) = known_error_message(code) {
                    return known.to_owned();
                }
                match detail {
                    Some(d) => d.to_owned(),
                    None if !title.is_empty() => title.clone(),
                    None => UNKNOWN_ERROR.to_owned(),
                }
            }
            CoreError::Network { reason } if reason == "timeout" => known_error_message("timeout").unwrap_or_default().to_owned(),
            CoreError::Network { .. } => known_error_message("network").unwrap_or_default().to_owned(),
            CoreError::Unauthorized => SESSION_EXPIRED_TEXT.to_owned(),
            CoreError::InvalidInput { reason } if reason == crate::http::INVALID_SERVER_URL => SERVER_URL_INVALID_TEXT.to_owned(),
            CoreError::InvalidInput { reason } => known_error_message(reason).unwrap_or(UNKNOWN_ERROR).to_owned(),
            CoreError::Storage { .. } | CoreError::Internal { .. } => UNKNOWN_ERROR.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CoreError;

    fn server(status: u16, code: Option<&str>, title: &str, detail: Option<&str>) -> CoreError {
        CoreError::Server { status, code: code.map(str::to_owned), title: title.into(), detail: detail.map(str::to_owned) }
    }

    #[test]
    fn user_message_follows_the_expo_rules() {
        // Validation shows only the detail; without one, the generic text.
        assert_eq!(server(400, Some("validation"), "Validation failed", Some("用户名太短")).user_message(), "用户名太短");
        assert_eq!(server(422, Some("validation"), "Validation failed", None).user_message(), "输入内容不符合要求");
        // Known codes win over detail / title.
        assert_eq!(server(401, Some("invalid_credentials"), "Unauthorized", Some("bad")).user_message(), "用户名或密码错误");
        // A proxy error page (no problem body): code "server" from the status.
        assert_eq!(server(502, Some("server"), "HTTP 502", None).user_message(), "服务器出错了");
        // Unknown problem code: detail, then title.
        assert_eq!(server(503, Some("tts_unavailable"), "TTS down", Some("VOICEVOX 不可用")).user_message(), "VOICEVOX 不可用");
        assert_eq!(server(503, Some("tts_unavailable"), "TTS down", None).user_message(), "TTS down");
        // No code at all is Expo's "unknown".
        assert_eq!(server(403, None, "Forbidden", Some("nope")).user_message(), "出现未知错误");
        assert_eq!(CoreError::Network { reason: "timeout".into() }.user_message(), "请求超时");
        assert_eq!(CoreError::Network { reason: "connection refused".into() }.user_message(), "网络连接失败，请检查服务器地址和网络");
        assert_eq!(CoreError::Unauthorized.user_message(), "登录已过期，请重新登录");
        assert_eq!(CoreError::InvalidInput { reason: crate::http::INVALID_SERVER_URL.into() }.user_message(), "服务器地址格式不正确");
        assert_eq!(CoreError::InvalidInput { reason: crate::http::SERVER_URL_MISSING.into() }.user_message(), "请先设置服务器地址");
        assert_eq!(CoreError::Storage { reason: "disk full".into() }.user_message(), "出现未知错误");
    }
}
