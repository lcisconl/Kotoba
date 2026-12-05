//! Shared core of the native Kotoba client.
//!
//! Exposed to Kotlin (Android) and Swift (iOS) through UniFFI proc-macros. The UIs talk to one
//! object, [`KotobaCore`] (see docs/ffi.md for the FFI surface by screen and
//! docs/architecture.md for the module layout).

use std::sync::OnceLock;

uniffi::setup_scaffolding!();

mod error;
mod facade;
mod http;

pub mod api;
pub mod events;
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
pub use facade::{
    AudioFile, CacheUsage, CoreConfig, KotobaCore, PollIntervals, PosInfo, StatsView, WordDetailView, WordListPage,
    pos_from_entry, pos_from_jmdict, review_streak,
};
pub use http::{INVALID_SERVER_URL, SERVER_URL_MISSING};
pub use model::Health;

/// Version of the core library (Cargo package version).
#[uniffi::export]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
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
