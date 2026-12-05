//! Shared core of the native Kotoba client.
//!
//! Exposed to Kotlin (Android) and Swift (iOS) through UniFFI proc-macros. See docs/ffi.md for
//! the FFI surface the UIs use and docs/architecture.md for the module layout.

use std::sync::{Arc, OnceLock};

uniffi::setup_scaffolding!();

mod error;
mod http;

pub mod api;
pub mod media;
pub mod model;
pub mod reader;
pub mod review;
pub mod session;
pub mod srs;
pub mod store;
pub mod sync;
pub mod text;

pub use error::CoreError;

/// Version of the core library (Cargo package version).
#[uniffi::export]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// `GET /api/health` result (docs/api.md, Health).
#[derive(Debug, Clone, PartialEq, uniffi::Record, serde::Deserialize)]
pub struct Health {
    pub status: String,
    pub db: bool,
    pub voicevox: bool,
    pub llm: bool,
    pub ocr: bool,
}

/// Static configuration the platform passes when it creates the core.
#[derive(Debug, Clone, uniffi::Record)]
pub struct CoreConfig {
    /// App-private directory for the SQLite database and caches (audio, images).
    pub data_dir: String,
    /// Human readable device name sent at login, e.g. "Pixel 7 (Android 16)".
    pub device_name: String,
    /// "android" | "ios".
    pub platform: String,
}

/// The single entry point the UI talks to. One instance per process.
#[derive(uniffi::Object)]
pub struct KotobaCore {
    config: CoreConfig,
    http: reqwest::Client,
}

#[uniffi::export(async_runtime = "tokio")]
impl KotobaCore {
    #[uniffi::constructor]
    pub fn new(config: CoreConfig) -> Result<Arc<Self>, CoreError> {
        Ok(Arc::new(Self { http: http::build_client()?, config }))
    }

    pub fn config(&self) -> CoreConfig {
        self.config.clone()
    }

    /// Unauthenticated health probe of a server base URL (used by the login screen).
    pub async fn health(&self, server_url: String) -> Result<Health, CoreError> {
        let base = http::normalize_base_url(&server_url)?;
        let res = self.http.get(format!("{base}/api/health")).send().await?;
        let res = http::check(res).await?;
        Ok(res.json::<Health>().await?)
    }
}

/// Process-wide rustls crypto provider (ring); installed once before the first client is built.
pub(crate) fn ensure_crypto_provider() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        // ring builds everywhere without CMake/NASM (aws-lc-rs would need both for Android/iOS).
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}
