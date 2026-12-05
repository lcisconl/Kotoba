use std::time::Duration;

use crate::CoreError;

/// reqwest client with rustls (ring) and Mozilla roots. Plain http:// LAN servers work as-is.
pub(crate) fn build_client() -> Result<reqwest::Client, CoreError> {
    crate::ensure_crypto_provider();
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let tls = rustls::ClientConfig::builder().with_root_certificates(roots).with_no_client_auth();
    reqwest::Client::builder()
        .tls_backend_preconfigured(tls)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .user_agent(concat!("KotobaNative/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| CoreError::Internal { reason: format!("http client: {e}") })
}

/// `CoreError::InvalidInput` reason of a malformed server URL (Expo `Error("invalid_server_url")`,
/// shown as "服务器地址格式不正确").
pub const INVALID_SERVER_URL: &str = "invalid_server_url";
/// `CoreError::InvalidInput` reason of a request made before a server URL was set (Expo
/// `server_url_missing`, "请先设置服务器地址").
pub const SERVER_URL_MISSING: &str = "server_url_missing";

fn invalid_url() -> CoreError {
    CoreError::InvalidInput { reason: INVALID_SERVER_URL.into() }
}

/// Same rules as the Expo client: add http:// when no scheme, drop trailing "/" and "/api".
/// Every rejection is `InvalidInput { reason: INVALID_SERVER_URL }`.
pub(crate) fn normalize_base_url(input: &str) -> Result<String, CoreError> {
    let mut s = input.trim().to_string();
    if s.is_empty() {
        return Err(invalid_url());
    }
    if !s.contains("://") {
        s = format!("http://{s}");
    }
    while s.ends_with('/') {
        s.pop();
    }
    if s.ends_with("/api") {
        s.truncate(s.len() - 4);
    }
    while s.ends_with('/') {
        s.pop();
    }
    let parsed = url::Url::parse(&s).map_err(|e| {
        log::debug!("bad server URL {s:?}: {e}");
        invalid_url()
    })?;
    if (parsed.scheme() != "http" && parsed.scheme() != "https") || parsed.host_str().is_none_or(str::is_empty) {
        return Err(invalid_url());
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::{INVALID_SERVER_URL, normalize_base_url as n};
    use crate::CoreError;

    #[test]
    fn normalizes_like_the_expo_client() {
        assert_eq!(n("192.168.1.10:8080").unwrap(), "http://192.168.1.10:8080");
        assert_eq!(n("http://nas:8080/").unwrap(), "http://nas:8080");
        assert_eq!(n("https://kotoba.example.com/api/").unwrap(), "https://kotoba.example.com");
        assert!(n("  ").is_err());
        assert!(n("ftp://x").is_err());
    }

    #[test]
    fn rejections_carry_the_stable_code() {
        for bad in ["", "  ", "ftp://x", "http://", "http://exa mple.com", "http://[::1"] {
            match n(bad) {
                Err(CoreError::InvalidInput { reason }) => assert_eq!(reason, INVALID_SERVER_URL, "{bad:?}"),
                other => panic!("{bad:?}: {other:?}"),
            }
        }
    }
}
