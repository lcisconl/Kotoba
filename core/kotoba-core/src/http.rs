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

/// Same rules as the Expo client: add http:// when no scheme, drop trailing "/" and "/api".
pub(crate) fn normalize_base_url(input: &str) -> Result<String, CoreError> {
    let mut s = input.trim().to_string();
    if s.is_empty() {
        return Err(CoreError::InvalidInput { reason: "empty server URL".into() });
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
    let parsed = url::Url::parse(&s)
        .map_err(|e| CoreError::InvalidInput { reason: format!("bad server URL: {e}") })?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(CoreError::InvalidInput { reason: "server URL must be http:// or https://".into() });
    }
    Ok(s)
}

#[derive(serde::Deserialize)]
struct Problem {
    title: Option<String>,
    detail: Option<String>,
    code: Option<String>,
}

/// Maps non-2xx responses to `CoreError::Server` using the problem+json body when present.
pub(crate) async fn check(res: reqwest::Response) -> Result<reqwest::Response, CoreError> {
    let status = res.status();
    if status.is_success() {
        return Ok(res);
    }
    let body = res.text().await.unwrap_or_default();
    let p: Option<Problem> = serde_json::from_str(&body).ok();
    Err(CoreError::Server {
        status: status.as_u16(),
        code: p.as_ref().and_then(|p| p.code.clone()),
        title: p.as_ref().and_then(|p| p.title.clone()).unwrap_or_else(|| status.to_string()),
        detail: p.and_then(|p| p.detail),
    })
}

#[cfg(test)]
mod tests {
    use super::normalize_base_url as n;

    #[test]
    fn normalizes_like_the_expo_client() {
        assert_eq!(n("192.168.1.10:8080").unwrap(), "http://192.168.1.10:8080");
        assert_eq!(n("http://nas:8080/").unwrap(), "http://nas:8080");
        assert_eq!(n("https://kotoba.example.com/api/").unwrap(), "https://kotoba.example.com");
        assert!(n("  ").is_err());
        assert!(n("ftp://x").is_err());
    }
}
