//! Audio cache, authenticated image bytes, image preprocessing for OCR upload, export downloads.
//!
//! Everything here is local: network fetching is done by the `api` module, which hands the bytes
//! in through a fetch closure (`FnOnce() -> impl Future<Output = Result<Vec<u8>, CoreError>>`).
//! This module owns the on-disk layout under the platform's data directory:
//!
//! | What | Location | Reference in the Expo app |
//! |---|---|---|
//! | TTS wav files | `<data_dir>/cache/audio/<safe key>.wav` | `src/features/audio/audioCache.ts`, `useAudio.ts` |
//! | Source images | `<data_dir>/cache/images/<sourceId>` | `src/api/useAuthedImageSource.ts` |
//! | CSV / Anki exports | `<data_dir>/cache/exports/<file name>` | `src/api/files.ts`, `client.ts` |
//!
//! Writes are atomic (temporary file + rename), so a crash or a concurrent download never leaves
//! a truncated file under a final name.
//!
//! [`upload`] ports the OCR upload preprocessing of `app/import/image.tsx` (EXIF orientation,
//! max side 3000 px, JPEG quality 0.9). [`voices`] holds the VOICEVOX credit helpers.

pub mod audio;
pub mod export;
mod fsutil;
pub mod images;
pub mod upload;
pub mod voices;

pub use audio::{AudioCache, AudioRequest, AudioTarget, audio_key, audio_request, hash_key, speech_text};
pub use export::{ExportFile, ExportKind, exports_dir};
pub use images::{ImageCache, source_image_path};
pub use upload::{PreparedImage, needs_reencode, prepare_for_upload, rotate_for_upload};
pub use voices::{find_voice, voice_credit, voice_credit_for};

/// Name of the cache directory below the data directory.
pub const CACHE_DIR: &str = "cache";
